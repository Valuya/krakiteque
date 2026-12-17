//! The stock journal: every scan, whether it changed the stock or not, and
//! every adjustment made afterwards. Kept in a file next to the settings, so
//! it outlives the window; one JSON object per line, oldest first.

use std::path::PathBuf;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::config;
use crate::i18n::tr;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// When, in seconds since 1970 (UTC).
    pub time: i64,
    pub product_id: i64,
    /// Its template, to open its form in Odoo.
    #[serde(default)]
    pub template_id: i64,
    pub name: String,
    /// The code that was scanned.
    pub code: String,
    /// How many items the line is about: the labels per scan.
    pub count: f64,
    /// The stock before; none when Odoo does not track the product's stock.
    pub before: Option<f64>,
    /// What was added to the stock: 0 when it was left as it was, negative
    /// when an addition was undone.
    pub added: f64,
    /// The line this one corrects, when it was made from its button.
    #[serde(default)]
    pub corrects: Option<usize>,
    /// A later line corrects this one: its button is gone.
    #[serde(default)]
    pub settled: bool,
    /// Why the stock could not be changed, when it was asked.
    #[serde(default)]
    pub error: Option<String>,
    /// Odoo did not answer the change: whether it was made is checked
    /// again until it is known. No button meanwhile, so that it is never
    /// made twice.
    #[serde(default)]
    pub pending: Option<Pending>,
    /// For a correction: the lines it settled, to give them their button
    /// back if it turns out not to have been made.
    #[serde(default)]
    pub settles: Vec<usize>,
    /// The Odoo database the line belongs to (`Client::identity`): the same
    /// product id is another product elsewhere.
    #[serde(default)]
    pub odoo: String,
}

/// An adjustment Odoo did not answer: its count, and the reference its
/// stock move would have.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pending {
    pub quant: i64,
    pub reference: String,
    /// When it was asked, in seconds since 1970 (UTC).
    pub since: i64,
}

/// What the one button of a line does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fix {
    /// Take back what this line added.
    Undo(f64),
    /// Add the line's items to the stock.
    Add(f64),
}

impl Entry {
    pub fn now() -> i64 {
        chrono::Utc::now().timestamp()
    }

    /// When, in local time: "14:32" today, "16/12 14:32" before.
    pub fn when(&self) -> String {
        use chrono::TimeZone;
        let Some(time) = chrono::Local.timestamp_opt(self.time, 0).single() else {
            return String::new();
        };
        if time.date_naive() == chrono::Local::now().date_naive() {
            time.format("%H:%M").to_string()
        } else {
            time.format("%d/%m %H:%M").to_string()
        }
    }

    pub fn after(&self) -> Option<f64> {
        self.before.map(|before| before + self.added)
    }

    /// The button this line offers, if any: the latest line of a chain only,
    /// and only for products whose stock is tracked.
    pub fn fix(&self) -> Option<Fix> {
        if self.settled || self.pending.is_some() || self.before.is_none() {
            return None;
        }
        Some(if self.added > 0.0 { Fix::Undo(self.added) } else { Fix::Add(self.count) })
    }

    /// The stock, as a sum that says what happened: "3 + 2 = 5", "5 − 2 = 3",
    /// "3, unchanged".
    pub fn stock_text(&self) -> String {
        sum_text(self.before, self.added)
    }

    /// What the button says it will do, with the stock it should lead to.
    pub fn fix_text(&self) -> Option<String> {
        fix_text(self.fix()?, self.after()?, self.added < 0.0)
    }
}

fn sum_text(before: Option<f64>, added: f64) -> String {
    let Some(before) = before else {
        return tr("stock not tracked").to_string();
    };
    let after = before + added;
    if added > 0.0 && before < 0.0 && after >= 0.0 {
        // Added from 0: the negative stock was put right first.
        format!("0 + {} = {} ({} {})", qty(after), qty(after), tr("was"), qty(before))
    } else if added > 0.0 {
        format!("{} + {} = {}", qty(before), qty(added), qty(after))
    } else if added < 0.0 {
        format!("{} − {} = {}", qty(before), qty(-added), qty(after))
    } else {
        format!("{}, {}", qty(before), tr("unchanged"))
    }
}

/// `redo`: the addition was undone; adding is doing it again, not a new one.
fn fix_text(fix: Fix, after: f64, redo: bool) -> Option<String> {
    Some(match fix {
        // Undoing an addition made from 0 puts the negative stock back.
        Fix::Undo(n) if after - n < 0.0 => format!("↩  {} {}", tr("Undo: back to"), qty(after - n)),
        Fix::Undo(n) => format!("↩  {} {} ({} → {})", tr("Undo: take off"), qty(n), qty(after), qty(after - n)),
        Fix::Add(n) if redo => {
            format!("↻  {} +{} ({} → {})", tr("Redo the addition:"), qty(n), qty(after), qty(after.max(0.0) + n))
        }
        Fix::Add(n) => {
            let to = qty(after.max(0.0) + n);
            format!("+  {} {} {} ({} → {to})", tr("Add"), qty(n), tr("to the stock"), qty(after))
        }
    })
}

/// One product's lines over a period: scanning A, B, then A again gives A
/// with both of its scans added up.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub product_id: i64,
    pub template_id: i64,
    pub name: String,
    /// Its journal lines, oldest first.
    pub lines: Vec<usize>,
    /// What the period added to its stock, undoings included.
    pub added: f64,
    /// How many items its scans were about.
    pub scanned: f64,
    /// The stock before the period's first line.
    pub before: Option<f64>,
    /// When the last line was written.
    pub time: i64,
    /// Something it added was undone.
    pub undone: bool,
    /// One of its changes may or may not have been made: no button.
    pub uncertain: bool,
    /// One of its lines changed the stock, or may have.
    pub changed: bool,
}

impl Group {
    pub fn stock_text(&self) -> String {
        sum_text(self.before, self.added)
    }

    /// Undo what the period added, or add what it scanned when it added
    /// nothing.
    pub fn fix(&self) -> Option<Fix> {
        self.before?;
        if self.uncertain {
            return None;
        }
        if self.added > 0.0 {
            Some(Fix::Undo(self.added))
        } else if self.added == 0.0 && self.scanned > 0.0 {
            Some(Fix::Add(self.scanned))
        } else {
            None
        }
    }

    pub fn fix_text(&self) -> Option<String> {
        fix_text(self.fix()?, self.before? + self.added, self.undone)
    }

    pub fn scans(&self, entries: &[Entry]) -> usize {
        self.lines.iter().filter(|&&i| entries[i].corrects.is_none()).count()
    }
}

/// The lines of the Odoo database `odoo` written since `since`, by
/// product, the latest activity first.
pub fn groups(entries: &[Entry], since: i64, odoo: &str) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (i, entry) in entries.iter().enumerate().filter(|(_, e)| e.time >= since && e.odoo == odoo) {
        let group = match groups.iter_mut().position(|g| g.product_id == entry.product_id) {
            Some(g) => &mut groups[g],
            None => {
                groups.push(Group {
                    product_id: entry.product_id,
                    template_id: entry.template_id,
                    name: entry.name.clone(),
                    lines: Vec::new(),
                    added: 0.0,
                    scanned: 0.0,
                    before: entry.before,
                    time: entry.time,
                    undone: false,
                    uncertain: false,
                    changed: false,
                });
                groups.last_mut().expect("just pushed")
            }
        };
        group.lines.push(i);
        group.added += entry.added;
        if entry.corrects.is_none() {
            group.scanned += entry.count;
        }
        group.time = entry.time;
        group.undone |= entry.added < 0.0;
        group.uncertain |= entry.pending.is_some();
        group.changed |= entry.added != 0.0 || entry.pending.is_some();
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.time));
    groups
}

/// A quantity as people write it: "3", "2.5" with the decimal comma.
pub fn qty(value: f64) -> String {
    let text = if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value}").replace('.', ",") };
    text.replace('-', "−")
}

pub fn path() -> PathBuf {
    config::path().with_file_name("stock-journal.jsonl")
}

pub fn load() -> anyhow::Result<Vec<Entry>> {
    let path = path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| path.display().to_string()),
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).with_context(|| path.display().to_string()))
        .collect()
}

/// Writes the whole journal: a small file, rewritten through a temporary one
/// so a crash never leaves half of it.
pub fn save(entries: &[Entry]) -> anyhow::Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    }
    let mut text = String::new();
    for entry in entries {
        text.push_str(&serde_json::to_string(entry)?);
        text.push('\n');
    }
    let temporary = path.with_extension("jsonl.new");
    std::fs::write(&temporary, text).with_context(|| temporary.display().to_string())?;
    std::fs::rename(&temporary, &path).with_context(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(before: Option<f64>, added: f64) -> Entry {
        Entry {
            time: 1_797_000_000,
            product_id: 1,
            template_id: 1,
            name: "Cagoule".into(),
            code: "3701607321525".into(),
            count: 2.0,
            before,
            added,
            corrects: None,
            settled: false,
            error: None,
            pending: None,
            settles: Vec::new(),
            odoo: "https://shop|db".into(),
        }
    }

    #[test]
    fn sums() {
        assert_eq!(entry(Some(3.0), 2.0).stock_text(), "3 + 2 = 5");
        assert_eq!(entry(Some(0.0), 5.0).stock_text(), "0 + 5 = 5");
        assert_eq!(entry(Some(5.0), -2.0).stock_text(), "5 − 2 = 3");
        assert!(entry(Some(3.0), 0.0).stock_text().starts_with("3, "));
        assert_eq!(entry(Some(-1.5), 0.0).after(), Some(-1.5));
    }

    #[test]
    fn one_button_per_line() {
        assert_eq!(entry(Some(3.0), 2.0).fix(), Some(Fix::Undo(2.0)));
        assert_eq!(entry(Some(3.0), 0.0).fix(), Some(Fix::Add(2.0)));
        // An undone addition can be added again.
        assert_eq!(entry(Some(5.0), -2.0).fix(), Some(Fix::Add(2.0)));
        assert_eq!(entry(None, 0.0).fix(), None);
        let mut settled = entry(Some(3.0), 2.0);
        settled.settled = true;
        assert_eq!(settled.fix(), None);
    }

    #[test]
    fn buttons_say_what_they_do() {
        assert!(entry(Some(3.0), 2.0).fix_text().unwrap().ends_with("2 (5 → 3)"));
        assert!(entry(Some(3.0), 0.0).fix_text().unwrap().ends_with("(3 → 5)"));
    }

    #[test]
    fn a_product_scanned_twice_adds_up() {
        let mut a1 = entry(Some(3.0), 1.0);
        a1.count = 1.0;
        let mut b = entry(Some(0.0), 1.0);
        b.product_id = 2;
        b.time += 10;
        let mut a2 = entry(Some(4.0), 1.0);
        a2.count = 1.0;
        a2.time += 20;
        let old = Entry { time: 1, ..entry(Some(9.0), 5.0) };
        let groups = groups(&[old, a1, b, a2], 1_000_000_000, "https://shop|db");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].product_id, 1, "A, scanned last, comes first");
        assert_eq!(groups[0].lines, vec![1, 3]);
        assert_eq!(groups[0].stock_text(), "3 + 2 = 5");
        assert_eq!(groups[0].fix(), Some(Fix::Undo(2.0)));
        assert!(groups[0].fix_text().unwrap().ends_with("2 (5 → 3)"));
    }

    #[test]
    fn undone_groups_offer_to_add_again() {
        let scan = entry(Some(3.0), 2.0);
        let undo = Entry { added: -2.0, before: Some(5.0), corrects: Some(0), ..entry(Some(5.0), 0.0) };
        let groups = groups(&[scan.clone(), undo], 0, "https://shop|db");
        assert_eq!(groups[0].added, 0.0);
        assert_eq!(groups[0].fix(), Some(Fix::Add(2.0)));
        assert!(groups[0].fix_text().unwrap().starts_with("↻"), "redo, not a new addition");
    }

    #[test]
    fn adding_to_a_negative_stock_starts_from_zero() {
        // −3, then 2 added: Odoo's move was +5.
        let line = entry(Some(-3.0), 5.0);
        assert!(line.stock_text().starts_with("0 + 2 = 2"));
        let unchanged = entry(Some(-3.0), 0.0);
        assert!(unchanged.fix_text().unwrap().ends_with("(−3 → 2)"));
        assert_eq!(line.fix_text().unwrap(), "↩  Undo: back to −3");
    }

    #[test]
    fn maybe_applied_changes_have_no_button() {
        let pending = Pending { quant: 1, reference: "Krakiteque ABC123".into(), since: 0 };
        let unsure = Entry { pending: Some(pending), error: Some("timeout".into()), ..entry(Some(3.0), 0.0) };
        assert_eq!(unsure.fix(), None, "never offer to make it twice");
        let groups = groups(&[entry(Some(3.0), 2.0), unsure], 0, "https://shop|db");
        assert_eq!(groups[0].fix(), None);
    }

    #[test]
    fn another_database_is_another_journal() {
        let elsewhere = Entry { odoo: "http://localhost:8069|krak".into(), ..entry(Some(3.0), 2.0) };
        assert!(groups(&[elsewhere], 0, "https://shop|db").is_empty());
    }

    #[test]
    fn lines_round_trip() {
        let line = serde_json::to_string(&entry(Some(3.0), 2.0)).unwrap();
        assert_eq!(serde_json::from_str::<Entry>(&line).unwrap(), entry(Some(3.0), 2.0));
    }
}
