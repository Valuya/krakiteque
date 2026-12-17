//! Printing: CUPS on Linux (and macOS), the Windows spooler through GDI.
//! Either way the label goes out on the media the printer is set up for.

#[cfg(not(windows))]
mod cups;
mod media;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use cups as system;
#[cfg(windows)]
use windows as system;

use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::Artwork;

/// KRAKITEQUE_DRY_RUN: to try the application without a label printer at
/// hand, or take its pictures. One pretend printer, which prints nothing.
fn dry_run() -> bool {
    std::env::var_os("KRAKITEQUE_DRY_RUN").is_some()
}

const DRY_PRINTER: &str = "DYMO LabelWriter 550";

/// Names of the installed printers.
pub fn list() -> Vec<String> {
    if dry_run() {
        return vec![DRY_PRINTER.to_string()];
    }
    let mut printers = system::list();
    printers.sort_by_key(|p| p.to_lowercase());
    printers
}

pub fn default_printer() -> Option<String> {
    system::default_printer()
}

/// The printer most likely to be the label printer: a guess for the first run.
pub fn guess(printers: &[String]) -> Option<String> {
    printers.iter().find(|p| is_label_printer(p)).cloned().or_else(default_printer)
}

/// What the printer's driver offers for the label.
#[derive(Debug, Clone, PartialEq)]
pub enum Paper {
    /// A paper size of the label's size, by its name in the driver: used.
    Label(String),
    /// No such paper, but the driver takes any size: the label's is asked.
    /// Only CUPS says so; on Windows a driver's sizes are a fixed list.
    #[cfg_attr(windows, allow(dead_code))]
    Custom,
    /// Neither: the printer's default paper, the label scaled to fit it.
    Default,
}

/// The label-sized papers the driver of `printer` offers: name and size in
/// mm, to pick the one of the roll.
pub fn papers(printer: &str) -> Vec<(String, (f32, f32))> {
    if printer.trim().is_empty() {
        return Vec::new();
    }
    if dry_run() {
        return vec![("w162h90".to_string(), (57.0, 32.0))];
    }
    system::papers(printer)
}

/// Labels are small; office paper is not. Address labels are 89 mm long,
/// shipping labels 159.
fn is_label(size: (f32, f32)) -> bool {
    size.0 > 0.0 && size.1 > 0.0 && size.0.max(size.1) <= 160.0
}

/// The paper the label will be printed on, by `printer`.
pub fn paper(printer: &str, label: &LabelConfig) -> Paper {
    if printer.trim().is_empty() {
        return Paper::Default;
    }
    if dry_run() {
        return Paper::Label("w162h90".to_string());
    }
    system::paper(printer, label)
}

/// Whether the name looks like a label printer's.
pub fn is_label_printer(name: &str) -> bool {
    let name = name.to_lowercase();
    ["dymo", "labelwriter", "label", "zebra", "brother ql", "ql-", "étiquette", "etiquette"]
        .iter()
        .any(|hint| name.contains(hint))
}

static REPORT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// What the last print asked of the driver: paper, page, orientation.
pub fn last_report() -> String {
    REPORT.lock().map(|r| r.clone()).unwrap_or_default()
}

fn report(text: String) {
    if let Ok(mut r) = REPORT.lock() {
        *r = text;
    }
}

/// Prints `copies` labels of `data` on `printer`.
pub fn print(printer: &str, art: &dyn Artwork, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    anyhow::ensure!(!printer.trim().is_empty(), "{}", tr("no printer selected"));
    if dry_run() {
        return Ok(());
    }
    system::print(printer, art, label, copies.max(1))
}

/// An audible "that did not work": whoever scans is not looking at the screen.
pub fn alert() {
    system::alert();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_printer_is_preferred() {
        let printers = vec!["Brother HL-L2375DW".to_string(), "DYMO LabelWriter 450".to_string()];
        assert_eq!(guess(&printers).as_deref(), Some("DYMO LabelWriter 450"));
    }
}
