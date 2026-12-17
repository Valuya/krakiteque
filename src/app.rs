//! The window. Made for a shop counter: a scan field that always has the
//! keyboard, the label that was just printed in plain sight, colours that say
//! at a glance whether it worked, and the settings out of the way.

mod new_barcode;
mod search;
mod thumbnails;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Key, Label, Layout,
    Margin, Rect, RichText, Sense, Shadow, Stroke, StrokeKind, TextEdit, TextStyle, Vec2,
};

use crate::config::{self, Config, LabelConfig, OdooConfig};
use crate::fun;
use crate::i18n::{labels, tr};
use crate::journal::{self, Fix};
use crate::label::{self, Artwork, Bitmap, FunLabel, LabelData};
use crate::odoo::{self, AdjustError, Client, Product};
use crate::printer::{self, Paper};
use crate::station::{self, Item, Lookup};

// Le petit Napo's colours (navy, teal, olive), kept calm.
const NAVY: Color32 = Color32::from_rgb(0x00, 0x28, 0x50);
const NAVY_SOFT: Color32 = Color32::from_rgb(0x1c, 0x44, 0x6e);
const TEAL: Color32 = Color32::from_rgb(0x4a, 0x8a, 0x9f);
const OLIVE: Color32 = Color32::from_rgb(0x4f, 0x7a, 0x12);
const OLIVE_BG: Color32 = Color32::from_rgb(0xf0, 0xf6, 0xe4);
const RED: Color32 = Color32::from_rgb(0xb3, 0x2d, 0x22);
const RED_BG: Color32 = Color32::from_rgb(0xfc, 0xeb, 0xe8);
const AMBER: Color32 = Color32::from_rgb(0x8f, 0x5a, 0x00);
const AMBER_BG: Color32 = Color32::from_rgb(0xfd, 0xf2, 0xd8);
const PAGE: Color32 = Color32::from_rgb(0xf2, 0xf4, 0xf7);
const CARD: Color32 = Color32::WHITE;
const LINE: Color32 = Color32::from_rgb(0xd9, 0xdf, 0xe6);
const INK: Color32 = Color32::from_rgb(0x1b, 0x27, 0x33);
const MUTED: Color32 = Color32::from_rgb(0x62, 0x6e, 0x7c);

const BOLD: &str = "bold";
/// Size of the settings' text fields.
const FIELD: [f32; 2] = [320.0, 32.0];
const HISTORY: usize = 30;
/// The journal's periods: hours back (none: everything), and their button.
const JOURNAL_SPANS: &[(Option<i64>, &str)] = &[
    (Some(1), "1 h"),
    (Some(8), "8 h"),
    (Some(24), "24 h"),
    (Some(24 * 7), "7 days"),
    (Some(24 * 30), "30 days"),
    (None, "All"),
];
/// Products per page of the journal.
const JOURNAL_PAGE: usize = 10;
/// Resolution of the on-screen preview, in pixels per millimetre.
const PREVIEW_PX_PER_MM: f32 = 12.0;
/// Width of the label shown after a scan: fixed, whatever the window's.
const PREVIEW_WIDTH: f32 = 400.0;

enum Job {
    /// `add`: add the labels' count to the stock.
    Scan {
        code: String,
        print: bool,
        add: bool,
    },
    /// Adds `delta` to the stock of the product of journal lines `sources`;
    /// `entry` is the line to write, once the stock and time are filled in.
    Adjust {
        sources: Vec<usize>,
        entry: journal::Entry,
        delta: f64,
    },
    /// A product picked from a list: as if `code` had found it.
    Pick {
        product: Product,
        code: String,
        print: bool,
        add: bool,
    },
    Search(odoo::Criteria),
    /// The categories and the brands.
    Categories,
    NewBarcode {
        product_id: i64,
        kind: odoo::NewBarcode,
    },
    /// Tells whether the adjustment of journal line `line`, which Odoo did
    /// not answer, was made.
    Settle {
        line: usize,
        pending: journal::Pending,
    },
    Print(LabelData),
    TestPrint,
    Check,
    PrintFun(FunLabel),
}

enum Event {
    /// A scan's line for the stock journal; comes before the label's event.
    Stock(journal::Entry),
    /// The journal's lines `sources` were corrected by `entry`.
    Adjusted {
        sources: Vec<usize>,
        entry: journal::Entry,
    },
    AdjustFailed(String),
    Settled {
        line: usize,
        pending: journal::Pending,
        outcome: odoo::Settled,
    },
    Found(LabelData),
    /// No product has the code: none either by name.
    Unknown(String),
    /// Products to choose from: those of the scanned `code` (`ambiguous`),
    /// or those with it in their name, `total` in all.
    Choose {
        code: String,
        products: Vec<Product>,
        total: u64,
        ambiguous: bool,
    },
    Searched(Result<odoo::Found, String>),
    Categories(Result<search::Lists, String>),
    BarcodeMade(Result<String, String>),
    Printed(LabelData, u32),
    PrintFailed(LabelData, String),
    /// The printer, and what was asked of its driver.
    TestPrinted(String, String),
    Checked(Result<u64, String>),
    Problem(String),
    FunPrinted,
    FunFailed(String),
}

/// What the result card shows.
#[derive(PartialEq)]
enum Outcome {
    Idle,
    /// Found, waiting for Print (automatic printing is off).
    Ready,
    Printed(u32),
    PrintFailed(String),
    TestPrinted(String, String),
    Failed(String),
}

enum Check {
    NotRun,
    Running,
    Passed(u64),
    Failed(String),
}

/// The settings dialog, while it is open.
struct Settings {
    odoo: OdooConfig,
    width_mm: f32,
    height_mm: f32,
    rotate: bool,
    /// The driver's paper ("" = automatic), and the label-sized ones it has.
    paper: String,
    papers: Vec<(String, (f32, f32))>,
    /// What is typed to find a paper in the list.
    paper_search: String,
    logo: bool,
    check: Check,
}

struct Entry {
    data: LabelData,
    copies: u32,
}

/// A drawing children can pick, ready to show and to print.
struct Choice {
    name: &'static str,
    image: Arc<Bitmap>,
    thumbnail: egui::TextureHandle,
}

/// The fun-label dialog, while it is open.
struct FunDialog {
    selected: Option<usize>,
    name: String,
    /// The label as it will print, and what it was drawn from.
    preview: Option<(usize, String, egui::TextureHandle)>,
    state: FunState,
}

enum FunState {
    Choosing,
    Printing,
    Printed,
    Failed(String),
}

/// Something clicked inside a drawing closure, done once it is over.
enum Action {
    OpenSettings,
    PrintShown,
    Reprint(usize),
    /// The button of journal lines: of one scan, or of a product's period.
    Fix(Vec<usize>, Fix),
    /// Opens the journal on this product.
    ShowInJournal(i64),
    /// Opens the search dialog on these words.
    Search(String),
    /// Opens the new-barcode dialog for this product.
    NewBarcode(i64, LabelData),
}

struct App {
    cfg: Config,
    saved: Config,
    scan: String,
    busy: Option<String>,
    /// Labels asked for and not printed yet: each click is one more job in
    /// the worker's queue, printed in turn.
    queued: u32,
    outcome: Outcome,
    shown: Option<(LabelData, egui::TextureHandle)>,
    printers: Vec<String>,
    paper: Paper,
    paper_key: (String, i32, i32),
    history: Vec<Entry>,
    settings: Option<Settings>,
    drawings: Vec<Choice>,
    fun: Option<FunDialog>,
    /// Each scan adds its labels' count to the stock. Off at each start:
    /// it is for new goods only.
    add_stock: bool,
    journal: Vec<journal::Entry>,
    /// The journal line of the label on show.
    current: Option<usize>,
    /// The journal lines whose button was clicked, until Odoo answers.
    adjusting: Option<Vec<usize>>,
    /// What went wrong with a line's button, or with the journal's file.
    stock_problem: Option<String>,
    journal_open: bool,
    /// How far back the journal shows, in hours; none: all of it.
    journal_hours: Option<i64>,
    /// The journal's page, from 0.
    journal_page: usize,
    /// The product the journal was opened for: shown, unfolded, marked.
    journal_focus: Option<i64>,
    /// Also list the products whose scans changed nothing.
    journal_scans: bool,
    /// Go to the focused product's page, once.
    journal_jump: bool,
    /// The search dialog, while it is open.
    search: Option<search::Search>,
    /// The product categories and the brands, once known.
    categories: Option<search::Lists>,
    /// The code last scanned, when no product has it.
    unknown: Option<String>,
    /// The new-barcode dialog, while it is open.
    new_barcode: Option<new_barcode::NewBarcodeDialog>,
    thumbnails: thumbnails::Thumbnails,
    /// A `Job::Settle` is on its way, asked at `settle_asked` (seconds).
    settling: bool,
    settle_asked: f64,
    jobs: Sender<(Job, Config)>,
    events: Receiver<Event>,
    /// Debug aid: KRAKITEQUE_SNAPSHOT=file.png saves a picture of the
    /// window after a few seconds, then quits.
    snapshot: Option<PathBuf>,
}

/// Runs the jobs one after the other, off the interface thread.
fn worker(jobs: Receiver<(Job, Config)>, events: Sender<Event>, ctx: egui::Context) {
    let mut client: Option<Client> = None;
    for (job, cfg) in jobs {
        if client.as_ref().is_none_or(|c| c.config() != &cfg.odoo) {
            client = Some(Client::new(cfg.odoo.clone()));
        }
        for event in handle(job, &cfg, client.as_mut().expect("just set")) {
            if events.send(event).is_err() {
                return;
            }
        }
        ctx.request_repaint();
    }
}

fn handle(job: Job, cfg: &Config, client: &mut Client) -> Vec<Event> {
    let event = match job {
        Job::Scan { code, print, add } => match station::lookup(client, cfg, &code) {
            Ok(Lookup::Found(data, item)) => return found(client, cfg, data, item, &code, print, add),
            Ok(Lookup::NotFound) => Event::Unknown(code),
            Ok(Lookup::Ambiguous(products)) => {
                Event::Choose { code, total: products.len() as u64, products, ambiguous: true }
            }
            Ok(Lookup::Candidates(products, total)) => Event::Choose { code, products, total, ambiguous: false },
            Err(e) => Event::Problem(format!("{e:#}")),
        },
        Job::Pick { product, code, print, add } => {
            let (data, item) = station::chosen(client, cfg, &product);
            return found(client, cfg, data, item, &code, print, add);
        }
        Job::Search(criteria) => {
            Event::Searched(client.search(&criteria, search::RESULTS).map_err(|e| format!("{e:#}")))
        }
        Job::Categories => Event::Categories(search::lists(client)),
        Job::NewBarcode { product_id, kind } => return new_barcode::make(client, cfg, product_id, kind),
        Job::Adjust { sources, mut entry, delta } => {
            entry.time = journal::Entry::now();
            entry.corrects = sources.last().copied();
            entry.settled = false;
            entry.error = None;
            entry.pending = None;
            entry.settles = sources.clone();
            // Adding is adding goods: from 0 when the stock is negative.
            match client.adjust(entry.product_id, delta, delta > 0.0) {
                Ok((before, added)) => {
                    entry.before = Some(before);
                    entry.added = added;
                    Event::Adjusted { sources, entry }
                }
                // Maybe made: written down without a button, so that the
                // lines it corrects lose theirs too, until it is known.
                Err(AdjustError::Unknown(e, pending)) => {
                    entry.added = 0.0;
                    entry.error = Some(format!("{e:#}"));
                    entry.pending = Some(pending);
                    Event::Adjusted { sources, entry }
                }
                Err(e) => Event::AdjustFailed(e.message()),
            }
        }
        Job::Settle { line, pending } => {
            let outcome = client.settle(&pending);
            Event::Settled { line, pending, outcome }
        }
        Job::Print(data) => print_label(data, cfg),
        Job::TestPrint => match printer::print(&cfg.printer, &LabelData::sample(), &cfg.label, 1) {
            Ok(()) => Event::TestPrinted(cfg.printer.clone(), printer::last_report()),
            Err(e) => Event::Problem(format!("{e:#}")),
        },
        Job::Check => Event::Checked(client.check().map_err(|e| format!("{e:#}"))),
        Job::PrintFun(art) => match printer::print(&cfg.printer, &art, &cfg.label, 1) {
            Ok(()) => Event::FunPrinted,
            Err(e) => Event::FunFailed(format!("{e:#}")),
        },
    };
    vec![event]
}

/// A scan that found its product: the journal's line, then the label.
fn found(
    client: &mut Client,
    cfg: &Config,
    data: LabelData,
    item: Item,
    code: &str,
    print: bool,
    add: bool,
) -> Vec<Event> {
    let stock = Event::Stock(scanned(client, &data, &item, code, f64::from(cfg.copies), add));
    let label = if print { print_label(data, cfg) } else { Event::Found(data) };
    vec![stock, label]
}

/// The journal line of a scan, after adding to the stock when asked.
fn scanned(client: &mut Client, data: &LabelData, item: &Item, code: &str, count: f64, add: bool) -> journal::Entry {
    let mut entry = journal::Entry {
        time: journal::Entry::now(),
        product_id: item.product_id,
        template_id: item.template_id,
        name: data.name.clone(),
        code: code.to_string(),
        count,
        before: item.on_hand,
        added: 0.0,
        corrects: None,
        settled: false,
        error: None,
        pending: None,
        settles: Vec::new(),
        odoo: Client::identity(client.config()),
    };
    if add && item.on_hand.is_some() {
        match client.adjust(item.product_id, count, true) {
            Ok((before, added)) => {
                entry.before = Some(before);
                entry.added = added;
            }
            Err(AdjustError::Unknown(e, pending)) => {
                entry.error = Some(format!("{e:#}"));
                entry.pending = Some(pending);
            }
            Err(e) => entry.error = Some(e.message()),
        }
    }
    entry
}

fn print_label(data: LabelData, cfg: &Config) -> Event {
    match printer::print(&cfg.printer, &data, &cfg.label, cfg.copies) {
        Ok(()) => Event::Printed(data, cfg.copies),
        Err(e) => Event::PrintFailed(data, format!("{e:#}")),
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, mut cfg: Config, problem: Option<String>) -> App {
        style(&cc.egui_ctx);
        let printers = printer::list();
        if cfg.printer.is_empty() {
            cfg.printer = printer::guess(&printers).unwrap_or_default();
        }
        let (jobs, job_queue) = channel();
        let (event_queue, events) = channel();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || worker(job_queue, event_queue, ctx));
        let (journal, stock_problem) = match journal::load() {
            Ok(journal) => (journal, None),
            Err(e) => (Vec::new(), Some(format!("{e:#}"))),
        };
        let mut app = App {
            settings: (!cfg.odoo.is_complete()).then(|| Settings::of(&cfg)),
            saved: cfg.clone(),
            cfg,
            scan: String::new(),
            busy: None,
            queued: 0,
            outcome: problem.map_or(Outcome::Idle, Outcome::Failed),
            shown: None,
            printers,
            paper: Paper::Default,
            paper_key: (String::new(), -1, -1),
            history: Vec::new(),
            drawings: Vec::new(),
            fun: None,
            add_stock: std::env::var_os("KRAKITEQUE_ADD_STOCK").is_some(),
            journal,
            current: None,
            adjusting: None,
            stock_problem,
            // Debug aid: open the journal at once.
            journal_open: std::env::var_os("KRAKITEQUE_JOURNAL").is_some(),
            journal_hours: Some(8),
            journal_page: 0,
            journal_focus: None,
            journal_jump: false,
            journal_scans: false,
            search: None,
            categories: None,
            unknown: None,
            new_barcode: None,
            thumbnails: thumbnails::Thumbnails::new(&cc.egui_ctx),
            settling: false,
            settle_asked: f64::NEG_INFINITY,
            jobs,
            events,
            snapshot: std::env::var_os("KRAKITEQUE_SNAPSHOT").map(Into::into),
        };
        app.refresh_paper(false);
        // Debug aid: a code to scan as soon as the window opens.
        if let Ok(code) = std::env::var("KRAKITEQUE_SCAN") {
            app.scan = code;
            app.submit_scan();
        }
        // Debug aid: open the search dialog on these words.
        if let Ok(words) = std::env::var("KRAKITEQUE_SEARCH") {
            app.open_search(words, None);
            // And this typed in the brand field.
            if let Ok(brand) = std::env::var("KRAKITEQUE_BRAND") {
                app.type_brand(brand);
            }
            // And these criteria set (see `debug_criteria`).
            if let Ok(criteria) = std::env::var("KRAKITEQUE_CRITERIA") {
                app.debug_criteria(&criteria);
            }
        }
        // Debug aid: open the fun-label dialog, with this drawing picked
        // (a number, from 1) and this name.
        if let Ok(pick) = std::env::var("KRAKITEQUE_FUN") {
            app.open_fun(&cc.egui_ctx);
            if let Some(dialog) = &mut app.fun {
                let mut parts = pick.splitn(2, ':');
                dialog.selected = parts
                    .next()
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .filter(|&i| i < app.drawings.len());
                dialog.name = parts.next().unwrap_or_default().to_string();
            }
        }
        app
    }

    fn send(&mut self, job: Job, cfg: Config, busy: Option<String>) {
        if busy.is_some() {
            self.busy = busy;
        }
        let _ = self.jobs.send((job, cfg));
    }

    /// Asks the driver again for its paper, when the printer or size changed.
    fn refresh_paper(&mut self, force: bool) {
        let key = (
            self.cfg.printer.clone(),
            (self.cfg.label.width_mm * 10.0) as i32,
            (self.cfg.label.height_mm * 10.0) as i32,
        );
        if force || key != self.paper_key {
            self.paper = printer::paper(&self.cfg.printer, &self.cfg.label);
            self.paper_key = key;
        }
    }

    fn submit_scan(&mut self) {
        let code = std::mem::take(&mut self.scan).trim().to_string();
        if code.is_empty() {
            // Enter on an empty field prints the label on show.
            if matches!(self.outcome, Outcome::Ready | Outcome::PrintFailed(_)) {
                self.print_shown();
            }
            return;
        }
        if !self.cfg.odoo.is_complete() {
            self.open_settings();
            return;
        }
        let busy = format!("{} {code}…", tr("Looking up"));
        if self.cfg.auto_print {
            self.queued += 1;
        }
        self.send(Job::Scan { code, print: self.cfg.auto_print, add: self.add_stock }, self.cfg.clone(), Some(busy));
    }

    fn print_shown(&mut self) {
        if let Some((data, _)) = &self.shown {
            let data = data.clone();
            self.queue_print(data);
        }
    }

    /// One more print job: clicking five times prints five times.
    fn queue_print(&mut self, data: LabelData) {
        self.queued += 1;
        let busy = self.printing_text();
        self.send(Job::Print(data), self.cfg.clone(), Some(busy));
    }

    fn printing_text(&self) -> String {
        if self.queued > 1 {
            format!("{} ({} {})", tr("Printing…"), self.queued, tr("in the queue"))
        } else {
            tr("Printing…").to_string()
        }
    }

    /// A button of the journal: undo what lines added, or add what they
    /// scanned.
    fn fix(&mut self, lines: Vec<usize>, fix: Fix) {
        let Some(mut entry) = lines.last().and_then(|&i| self.journal.get(i)).cloned() else {
            return;
        };
        // A line of another database names another product there.
        if entry.odoo != Client::identity(&self.cfg.odoo) {
            self.stock_problem = Some(tr("This line belongs to another Odoo database: nothing was changed.").into());
            return;
        }
        if self.adjusting.is_some() {
            return;
        }
        let delta = match fix {
            Fix::Undo(n) => -n,
            Fix::Add(n) => n,
        };
        entry.count = delta.abs();
        self.adjusting = Some(lines.clone());
        self.stock_problem = None;
        let job = Job::Adjust { sources: lines, entry, delta };
        self.send(job, self.cfg.clone(), Some(tr("Updating the stock…").into()));
    }

    /// Every few seconds, asks Odoo again about the oldest adjustment it did
    /// not answer.
    fn settle_pending(&mut self, ctx: &egui::Context) {
        let odoo = Client::identity(&self.cfg.odoo);
        let next = self
            .journal
            .iter()
            .enumerate()
            .find_map(|(i, e)| e.pending.as_ref().filter(|_| e.odoo == odoo).map(|p| (i, p.clone())));
        let Some((line, pending)) = next else { return };
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
        let now = ctx.input(|i| i.time);
        if self.settling || now - self.settle_asked < 10.0 {
            return;
        }
        self.settling = true;
        self.settle_asked = now;
        self.send(Job::Settle { line, pending }, self.cfg.clone(), None);
    }

    fn settled(&mut self, line: usize, pending: &journal::Pending, outcome: odoo::Settled) {
        let Some(entry) = self.journal.get_mut(line).filter(|e| e.pending.as_ref() == Some(pending)) else {
            return;
        };
        let settles = match outcome {
            odoo::Settled::Unknown => return,
            odoo::Settled::Applied(added) => {
                entry.added = added;
                entry.error = None;
                entry.pending = None;
                Vec::new()
            }
            odoo::Settled::NotApplied => {
                entry.pending = None;
                entry.error = Some(tr("Odoo did not apply the adjustment").into());
                // A correction that was not made: the lines it corrected
                // get their button back, it has none.
                if entry.corrects.is_some() {
                    entry.settled = true;
                    std::mem::take(&mut entry.settles)
                } else {
                    Vec::new()
                }
            }
        };
        for i in settles {
            if let Some(line) = self.journal.get_mut(i) {
                line.settled = false;
            }
        }
        if let Err(e) = journal::save(&self.journal) {
            self.stock_problem = Some(format!("{} {e:#}", tr("Could not save the journal:")));
        }
    }

    fn record(&mut self, entry: journal::Entry) -> usize {
        self.journal.push(entry);
        if let Err(e) = journal::save(&self.journal) {
            self.stock_problem = Some(format!("{} {e:#}", tr("Could not save the journal:")));
        }
        self.journal.len() - 1
    }

    fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.settings = Some(Settings::of(&self.cfg));
        }
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Checked(result) => {
                    if let Some(settings) = &mut self.settings {
                        settings.check = match result {
                            Ok(count) => Check::Passed(count),
                            Err(e) => Check::Failed(e),
                        };
                    }
                }
                Event::Searched(_) | Event::Categories(_) | Event::BarcodeMade(_) => self.dialog_event(event),
                Event::FunPrinted | Event::FunFailed(_) => {
                    let failed = matches!(event, Event::FunFailed(_));
                    if failed {
                        printer::alert();
                    }
                    if let Some(dialog) = &mut self.fun {
                        dialog.state = match event {
                            Event::FunFailed(message) => FunState::Failed(message),
                            _ => FunState::Printed,
                        };
                    }
                }
                other => {
                    let ended = matches!(other, Event::Problem(_) | Event::Unknown(_) | Event::Choose { .. });
                    if ended || matches!(other, Event::Printed(..) | Event::PrintFailed(..)) {
                        self.queued = self.queued.saturating_sub(1);
                    }
                    self.busy = if self.queued > 0 { Some(self.printing_text()) } else { None };
                    let adjusting = matches!(other, Event::Adjusted { .. } | Event::AdjustFailed(_));
                    if self.busy.is_none() && self.adjusting.is_some() && !adjusting {
                        self.busy = Some(tr("Updating the stock…").into());
                    }
                    self.apply(ctx, other);
                }
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, event: Event) {
        match event {
            Event::Stock(entry) => {
                if entry.error.is_some() {
                    printer::alert();
                }
                let product = entry.product_id;
                self.current = Some(self.record(entry));
                // Debug aid: with a scan, KRAKITEQUE_JOURNAL opens the journal on it.
                if self.journal_open && std::env::var_os("KRAKITEQUE_JOURNAL").is_some() {
                    self.act(Some(Action::ShowInJournal(product)));
                }
                // Debug aid: click the line's button once, as soon as it shows.
                if std::env::var_os("KRAKITEQUE_FIX").is_some_and(|_| self.journal.iter().all(|e| e.corrects.is_none()))
                    && let Some(i) = self.current
                    && let Some(fix) = self.journal[i].fix()
                {
                    self.fix(vec![i], fix);
                }
            }
            Event::Adjusted { sources, entry } => {
                self.adjusting = None;
                for &i in &sources {
                    if let Some(line) = self.journal.get_mut(i) {
                        line.settled = true;
                    }
                }
                let new = self.record(entry);
                if self.current.is_some_and(|i| sources.contains(&i)) {
                    self.current = Some(new);
                }
            }
            Event::Settled { line, pending, outcome } => {
                self.settling = false;
                self.settled(line, &pending, outcome);
            }
            Event::AdjustFailed(error) => {
                printer::alert();
                self.adjusting = None;
                self.stock_problem = Some(error);
            }
            Event::Found(data) => {
                self.show(ctx, data);
                self.outcome = Outcome::Ready;
            }
            Event::Printed(data, copies) => {
                self.history.insert(0, Entry { data: data.clone(), copies });
                self.history.truncate(HISTORY);
                self.show(ctx, data);
                self.outcome = Outcome::Printed(copies);
            }
            Event::PrintFailed(data, message) => {
                printer::alert();
                self.show(ctx, data);
                self.outcome = Outcome::PrintFailed(message);
            }
            Event::TestPrinted(printer, report) => {
                self.show(ctx, LabelData::sample());
                self.outcome = Outcome::TestPrinted(printer, report);
            }
            Event::Problem(message) => {
                printer::alert();
                self.shown = None;
                self.current = None;
                self.unknown = None;
                self.outcome = Outcome::Failed(message);
            }
            Event::Unknown(code) => {
                printer::alert();
                self.shown = None;
                self.current = None;
                self.outcome = Outcome::Failed(format!("{} — {code}", tr("Unknown product")));
                self.unknown = Some(code);
            }
            Event::Choose { code, products, total, ambiguous } => self.choose(code, products, total, ambiguous),
            Event::Checked(_)
            | Event::FunPrinted
            | Event::FunFailed(_)
            | Event::Searched(_)
            | Event::Categories(_)
            | Event::BarcodeMade(_) => {}
        }
    }

    /// Shows the label as it is sent to the printer.
    fn show(&mut self, ctx: &egui::Context, data: LabelData) {
        let bitmap = label::render(
            &data,
            self.cfg.label.width_mm,
            self.cfg.label.height_mm,
            PREVIEW_PX_PER_MM,
            self.cfg.label.style(),
        );
        let image = egui::ColorImage::from_gray([bitmap.width as usize, bitmap.height as usize], &bitmap.pixels);
        let texture = ctx.load_texture("label", image, egui::TextureOptions::LINEAR);
        self.shown = Some((data, texture));
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let mut open = false;
        let mut fun = false;
        let mut journal = false;
        egui::Panel::top("header")
            .frame(Frame::new().fill(NAVY).inner_margin(Margin::symmetric(18, 12)))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold("Krakiteque", 22.0).color(Color32::WHITE));
                    // The subtitle only where the buttons leave it room.
                    if ui.available_width() > 640.0 {
                        ui.label(
                            RichText::new(tr("Product labels")).size(15.0).color(Color32::from_rgb(0xb8, 0xcb, 0xdc)),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = RichText::new(format!("⚙  {}", tr("Settings"))).color(Color32::WHITE);
                        open = ui.add(Button::new(text).fill(NAVY_SOFT).stroke(Stroke::NONE)).clicked();
                        let text = RichText::new(format!("☰  {}", tr("Stock journal"))).color(Color32::WHITE);
                        journal = ui.add(Button::new(text).fill(NAVY_SOFT).stroke(Stroke::NONE)).clicked();
                        if !fun::DRAWINGS.is_empty() {
                            let text = bold(&format!("★  {}", tr("Fun label")), 15.0).color(Color32::WHITE);
                            fun = ui.add(Button::new(text).fill(OLIVE).stroke(Stroke::NONE)).clicked();
                        }
                    });
                });
            });
        if open {
            self.open_settings();
        }
        if fun {
            self.open_fun(ui.ctx());
        }
        if journal {
            self.journal_open = true;
            self.journal_focus = None;
        }
    }

    fn open_fun(&mut self, ctx: &egui::Context) {
        // Decoded once, the first time.
        if self.drawings.is_empty() {
            for drawing in fun::DRAWINGS {
                let Ok(image) = drawing.decode() else {
                    continue;
                };
                let size = [image.width as usize, image.height as usize];
                let thumbnail = ctx.load_texture(
                    drawing.name_en,
                    egui::ColorImage::from_gray(size, &image.pixels),
                    egui::TextureOptions::LINEAR,
                );
                self.drawings.push(Choice { name: drawing.name(), image: Arc::new(image), thumbnail });
            }
        }
        self.fun = Some(FunDialog { selected: None, name: String::new(), preview: None, state: FunState::Choosing });
    }

    /// For children: pick a drawing, add a first name, print. Big targets,
    /// few words, the label shown as it will come out.
    fn fun_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.fun else { return };
        if let Some(i) = dialog.selected {
            let stale = dialog.preview.as_ref().is_none_or(|(drawn, name, _)| *drawn != i || *name != dialog.name);
            if stale {
                let art = FunLabel { drawing: self.drawings[i].image.clone(), text: dialog.name.clone() };
                let bitmap = art.render(
                    self.cfg.label.width_mm,
                    self.cfg.label.height_mm,
                    PREVIEW_PX_PER_MM,
                    self.cfg.label.style(),
                );
                let image =
                    egui::ColorImage::from_gray([bitmap.width as usize, bitmap.height as usize], &bitmap.pixels);
                let texture = ctx.load_texture("fun-label", image, egui::TextureOptions::LINEAR);
                dialog.preview = Some((i, dialog.name.clone(), texture));
            }
        }
        let (mut print, mut close) = (false, false);
        let drawings = &self.drawings;
        let has_printer = !self.cfg.printer.is_empty();
        // As wide as the window allows, up to 640.
        let width = (ctx.content_rect().width() - 2.0 * 24.0 - 40.0).clamp(300.0, 640.0);
        egui::Modal::new(egui::Id::new("fun")).frame(card(CARD, LINE).inner_margin(Margin::same(24))).show(ctx, |ui| {
            ui.set_width(width);
            ui.vertical_centered(|ui| ui.label(bold(tr("Pick your drawing!"), 30.0).color(NAVY)));
            ui.add_space(12.0);
            // Whole rows of tiles at least 130 wide, filling the width.
            const GAP: f32 = 12.0;
            let per_row = (((width + GAP) / (130.0 + GAP)).floor() as usize).max(1);
            let tile_width = (width - GAP * (per_row - 1) as f32) / per_row as f32;
            for row in drawings.chunks(per_row).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                    for (j, choice) in row.1.iter().enumerate() {
                        let i = row.0 * per_row + j;
                        if tile(ui, choice, tile_width, dialog.selected == Some(i)).clicked() {
                            dialog.selected = Some(i);
                            dialog.state = FunState::Choosing;
                        }
                    }
                });
                ui.add_space(GAP - ui.spacing().item_spacing.y);
            }
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(Vec2::new(width, 44.0), Layout::left_to_right(Align::Center), |ui| {
                ui.label(bold(tr("Your name (if you like)"), 20.0).color(NAVY));
                let field = TextEdit::singleline(&mut dialog.name)
                    .char_limit(20)
                    .font(FontId::proportional(24.0))
                    .margin(Margin::symmetric(10, 6));
                if ui.add_sized([ui.available_width().min(280.0), 44.0], field).changed() {
                    dialog.state = FunState::Choosing;
                }
            });
            if let Some((_, _, texture)) = &dialog.preview {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    let size = texture.size_vec2() * (340.0 / texture.size_vec2().x);
                    Frame::new()
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(1.0, LINE))
                        .corner_radius(8)
                        .shadow(Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(28) })
                        .show(ui, |ui| {
                            ui.add(egui::Image::from_texture(texture).fit_to_exact_size(size).corner_radius(8));
                        });
                });
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                match &dialog.state {
                    FunState::Choosing => {}
                    FunState::Printing => {
                        ui.add(egui::Spinner::new().size(22.0).color(TEAL));
                        ui.label(bold(tr("Printing…"), 20.0).color(MUTED));
                    }
                    FunState::Printed => {
                        ui.label(bold(&format!("✔  {}", tr("Printed, here it comes!")), 22.0).color(OLIVE));
                    }
                    FunState::Failed(message) => {
                        ui.add(Label::new(RichText::new(format!("✖  {message}")).color(RED)).wrap());
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let ready = dialog.selected.is_some() && has_printer && !matches!(dialog.state, FunState::Printing);
                    let button =
                        Button::new(bold(&format!("★  {}", tr("Print my label!")), 22.0).color(Color32::WHITE))
                            .fill(OLIVE)
                            .min_size(Vec2::new(0.0, 56.0));
                    print = ui.add_enabled(ready, button).clicked();
                    close = ui.add(Button::new(bold(tr("Close"), 17.0)).min_size(Vec2::new(0.0, 56.0))).clicked()
                        || ui.input(|i| i.key_pressed(Key::Escape));
                });
            });
        });
        if print && let Some(i) = dialog.selected {
            let art = FunLabel { drawing: self.drawings[i].image.clone(), text: dialog.name.trim().to_string() };
            dialog.state = FunState::Printing;
            let _ = self.jobs.send((Job::PrintFun(art), self.cfg.clone()));
        }
        if close {
            self.fun = None;
        }
    }

    /// Scanners type like a keyboard: when the window is not in front, scans
    /// go to another window. Say so where it cannot be missed.
    fn focus_warning(&self, ui: &mut egui::Ui) {
        // A snapshot's window never has the keyboard: no point saying so.
        if ui.input(|i| i.viewport().focused) != Some(false) || self.snapshot.is_some() {
            return;
        }
        Frame::new()
            .fill(AMBER_BG)
            .stroke(Stroke::new(1.0, AMBER))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let text = format!("⚠  {}", tr("This window does not have the keyboard: click in it before scanning."));
                ui.label(bold(&text, 15.0).color(AMBER));
            });
        ui.add_space(12.0);
    }

    fn scan_card(&mut self, ui: &mut egui::Ui) {
        card(CARD, LINE).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(tr("Scan a product"), 18.0).color(NAVY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if search::button(ui) {
                        self.open_search(String::new(), None);
                    }
                    if let Some(text) = &self.busy {
                        ui.label(RichText::new(text).color(MUTED));
                        ui.add(egui::Spinner::new().size(16.0).color(TEAL));
                    }
                });
            });
            ui.add_space(4.0);
            let edit = ui.add(
                TextEdit::singleline(&mut self.scan)
                    .hint_text(tr("Barcode or reference, then Enter"))
                    .font(FontId::proportional(26.0))
                    .margin(Margin::symmetric(12, 10))
                    .desired_width(f32::INFINITY),
            );
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.submit_scan();
            }
            // Keep the field ready for the scanner whatever was clicked last.
            if self.settings.is_none() && self.fun.is_none() && self.search.is_none() && self.new_barcode.is_none() {
                edit.request_focus();
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| self.printer_choice(ui));
            ui.horizontal(|ui| {
                self.copies(ui);
                ui.add_space(24.0);
                ui.checkbox(&mut self.cfg.auto_print, tr("Print automatically")).on_hover_text(tr(
                    "Print as soon as a product is scanned. Off: the label is shown first, print it with Enter.",
                ));
            });
            let text = format!("{} (+{} {})", tr("Add to the stock at each scan"), self.cfg.copies, tr("per scan"));
            let text = if self.add_stock { bold(&text, 15.0).color(OLIVE) } else { RichText::new(text) };
            ui.checkbox(&mut self.add_stock, text).on_hover_text(tr(
                "For new goods: each scan adds as many items to the stock in Odoo as labels per scan. Off at each start.",
            ));
            self.paper_line(ui);
        });
    }

    fn printer_choice(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Printer")).color(MUTED));
        let selected = if self.cfg.printer.is_empty() { "—".to_string() } else { display(&self.cfg.printer) };
        // The list takes the width the refresh button leaves.
        let width = (ui.available_width() - 56.0).max(160.0);
        egui::ComboBox::from_id_salt("printer").selected_text(selected).width(width).show_ui(ui, |ui| {
            for name in &self.printers {
                let text = if printer::is_label_printer(name) {
                    format!("{}  ·  {}", display(name), tr("label printer"))
                } else {
                    display(name)
                };
                ui.selectable_value(&mut self.cfg.printer, name.clone(), text);
            }
        });
        if ui.button("⟳").on_hover_text(tr("Refresh the list of printers")).clicked() {
            self.printers = printer::list();
            self.refresh_paper(true);
        }
    }

    fn copies(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Labels per scan")).color(MUTED));
        if ui.add(Button::new(bold("−", 18.0)).min_size(Vec2::splat(32.0))).clicked() {
            self.cfg.copies = self.cfg.copies.saturating_sub(1).max(1);
        }
        ui.add_sized([34.0, 32.0], Label::new(bold(&self.cfg.copies.to_string(), 20.0).color(INK)));
        if ui.add(Button::new(bold("+", 18.0)).min_size(Vec2::splat(32.0))).clicked() {
            self.cfg.copies = (self.cfg.copies + 1).min(99);
        }
    }

    /// What paper the label goes on: the first thing to check when a label
    /// comes out wrong.
    fn paper_line(&self, ui: &mut egui::Ui) {
        let size = format!("{} × {} mm", mm(self.cfg.label.width_mm), mm(self.cfg.label.height_mm));
        let (text, colour) = if self.cfg.printer.is_empty() {
            (format!("⚠  {}", tr("No printer selected.")), AMBER)
        } else if !self.printers.contains(&self.cfg.printer) {
            let missing = tr("Printer not found: is it plugged in and switched on?");
            (format!("⚠  {} — {missing}", display(&self.cfg.printer)), AMBER)
        } else {
            match &self.paper {
                Paper::Label(name) => (format!("✔  {} {name} ({size})", tr("Paper from the driver:")), OLIVE),
                Paper::Custom => (format!("✔  {} ({size})", tr("Custom paper size")), OLIVE),
                Paper::Default => {
                    let scaled =
                        tr("The driver has no paper of this size: the label is scaled to the printer's default paper.");
                    (format!("⚠  {scaled}"), AMBER)
                }
            }
        };
        ui.add_space(2.0);
        ui.label(RichText::new(text).color(colour).size(13.5));
        let dymo_without_paper = self.paper == Paper::Default && self.cfg.printer.to_lowercase().contains("dymo");
        if cfg!(not(windows)) && dymo_without_paper {
            let hint = format!("{} sudo apt install printer-driver-dymo", tr("For a Dymo, install its driver:"));
            ui.label(RichText::new(hint).color(MUTED).size(13.0));
        }
    }

    fn result_card(&mut self, ui: &mut egui::Ui) {
        let mut action = None;
        let (fill, stroke) = match self.outcome {
            Outcome::Printed(_) | Outcome::TestPrinted(..) => (OLIVE_BG, OLIVE),
            Outcome::Ready => (CARD, NAVY),
            Outcome::PrintFailed(_) | Outcome::Failed(_) => (RED_BG, RED),
            Outcome::Idle => (CARD, LINE),
        };
        card(fill, stroke).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &self.outcome {
                Outcome::Idle => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        ui.label(bold(tr("Ready to scan"), 20.0).color(NAVY));
                        let how = if self.cfg.auto_print {
                            tr("Scan a barcode: the label prints at once.")
                        } else {
                            tr("Scan a barcode: the label shows here, Enter prints it.")
                        };
                        ui.label(RichText::new(how).color(MUTED));
                        if !self.cfg.odoo.is_complete() {
                            ui.add_space(8.0);
                            ui.label(RichText::new(tr("Odoo is not set up yet.")).color(AMBER));
                            if primary(ui, tr("Open the settings")).clicked() {
                                action = Some(Action::OpenSettings);
                            }
                        }
                        ui.add_space(6.0);
                    });
                }
                Outcome::Failed(message) => {
                    ui.label(bold(&format!("✖  {message}"), 18.0).color(RED));
                    if let Some(code) = &self.unknown
                        && primary(ui, &format!("🔍  {}", tr("Search for the product by name"))).clicked()
                    {
                        action = Some(Action::Search(code.clone()));
                    }
                }
                Outcome::Printed(copies) => {
                    ui.horizontal(|ui| {
                        ui.label(bold(&format!("✔  {} — {}", tr("Printed"), labels(*copies)), 18.0).color(OLIVE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(format!("{} {}", tr("Print again:"), labels(self.cfg.copies))).clicked() {
                                action = Some(Action::PrintShown);
                            }
                        });
                    });
                }
                Outcome::TestPrinted(printer, report) => {
                    let text = format!("✔  {} {}", tr("Test label printed on"), display(printer));
                    ui.label(bold(&text, 18.0).color(OLIVE));
                    // What the driver was asked: what to look at when the
                    // label comes out wrong.
                    ui.add(Label::new(RichText::new(report).size(12.0).color(MUTED)).wrap());
                }
                Outcome::Ready => {
                    ui.horizontal(|ui| {
                        ui.label(bold(tr("Ready to print"), 18.0).color(NAVY));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(tr("or press Enter")).color(MUTED));
                            if primary(ui, &format!("{} {}", tr("Print"), labels(self.cfg.copies))).clicked() {
                                action = Some(Action::PrintShown);
                            }
                        });
                    });
                }
                Outcome::PrintFailed(message) => {
                    ui.horizontal(|ui| {
                        ui.label(bold(&format!("✖  {}", tr("Printing failed")), 18.0).color(RED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary(ui, tr("Try again")).clicked() {
                                action = Some(Action::PrintShown);
                            }
                        });
                    });
                    ui.label(RichText::new(message).color(RED));
                }
            }
            if let Some((data, _)) = &self.shown {
                self.stock_banner(ui, &data.name.clone(), &mut action);
            }
            self.barcode_warning(ui, &mut action);
            if let Some((data, texture)) = &self.shown {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    let size = texture.size_vec2() * (PREVIEW_WIDTH / texture.size_vec2().x);
                    // The white card is the label itself: it keeps its size
                    // when the window is resized.
                    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                        Frame::new()
                            .fill(Color32::WHITE)
                            .stroke(Stroke::new(1.0, LINE))
                            .corner_radius(6)
                            .shadow(Shadow {
                                offset: [0, 3],
                                blur: 12,
                                spread: 0,
                                color: Color32::from_black_alpha(28),
                            })
                            .show(ui, |ui| {
                                ui.add(egui::Image::from_texture(texture).fit_to_exact_size(size).corner_radius(6));
                            });
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new(describe(data)).color(INK));
                    let line = self.current.and_then(|i| self.journal.get(i)).filter(|e| e.name == data.name);
                    if let Some(line) = line {
                        // Two buttons, centred under the label.
                        let width = 2.0 * 190.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, 34.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if line.template_id > 0 {
                                    open_in_odoo(ui, &self.cfg.odoo, line.template_id);
                                }
                                if ui.button(format!("☰  {}", tr("See in the journal"))).clicked() {
                                    action = Some(Action::ShowInJournal(line.product_id));
                                }
                            },
                        );
                        new_barcode::button(ui, data, line.product_id, &mut action);
                    }
                });
            }
        });
        self.act(action);
    }

    /// What the scan did to the stock, said plainly, with the one button
    /// that does the opposite.
    fn stock_banner(&self, ui: &mut egui::Ui, name: &str, action: &mut Option<Action>) {
        let Some(i) = self.current else { return };
        let Some(entry) = self.journal.get(i).filter(|e| e.name == name) else {
            return;
        };
        let (text, colour, fill) = if entry.before.is_none() {
            (tr("Stock not tracked in Odoo for this product.").to_string(), MUTED, PAGE)
        } else if entry.pending.is_some() {
            let text = tr("Odoo did not answer: checking whether the stock changed…");
            (format!("⏳  {text}"), AMBER, AMBER_BG)
        } else if let Some(error) = &entry.error {
            (format!("✖  {} {error}", tr("Stock not changed:")), RED, RED_BG)
        } else if entry.added > 0.0 {
            (format!("✔  {} {}", tr("Stock added:"), entry.stock_text()), OLIVE, OLIVE_BG)
        } else if entry.added < 0.0 {
            (format!("↩  {} {}", tr("Addition undone, stock:"), entry.stock_text()), NAVY, PAGE)
        } else {
            (format!("{} {}", tr("Stock:"), entry.stock_text()), NAVY, PAGE)
        };
        ui.add_space(8.0);
        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, colour))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let fix = entry.fix().zip(entry.fix_text());
                        self.fix_button(ui, &[i], fix, action);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(Label::new(bold(&text, 17.0).color(colour)).wrap());
                        });
                    });
                });
                // Scanned more than once over the journal's period: the total.
                let groups = journal::groups(&self.journal, self.since(), &Client::identity(&self.cfg.odoo));
                if let Some(group) =
                    groups.iter().find(|g| g.product_id == entry.product_id && g.scans(&self.journal) > 1)
                {
                    let period =
                        JOURNAL_SPANS.iter().find(|(h, _)| *h == self.journal_hours).map_or("", |(_, text)| tr(text));
                    let total = format!(
                        "{} {period} : {} ({})",
                        tr("For this product, over"),
                        group.stock_text(),
                        scans(group.scans(&self.journal))
                    );
                    ui.label(RichText::new(total).color(MUTED));
                }
                if let Some(problem) = &self.stock_problem {
                    ui.label(RichText::new(format!("✖  {problem}")).color(RED));
                }
            });
    }

    /// The one button of journal lines, saying what it will do.
    fn fix_button(&self, ui: &mut egui::Ui, lines: &[usize], fix: Option<(Fix, String)>, action: &mut Option<Action>) {
        let Some((fix, text)) = fix else { return };
        if self.adjusting.as_deref() == Some(lines) {
            ui.add(egui::Spinner::new().size(16.0).color(TEAL));
            return;
        }
        let button = ui.add_enabled(self.adjusting.is_none(), Button::new(bold(&text, 14.5).color(NAVY)));
        if button.clicked() {
            *action = Some(Action::Fix(lines.to_vec(), fix));
        }
    }

    /// The start of the journal's period.
    fn since(&self) -> i64 {
        self.journal_hours.map_or(i64::MIN, |hours| journal::Entry::now() - hours * 3600)
    }

    /// Every scan and what it did to the stock, newest first, each line with
    /// its button.
    fn journal_dialog(&mut self, ctx: &egui::Context) {
        if !self.journal_open {
            return;
        }
        let (mut action, mut close) = (None, false);
        let width = (ctx.content_rect().width() - 2.0 * 24.0 - 40.0).clamp(320.0, 760.0);
        let height = (ctx.content_rect().height() - 220.0).max(200.0);
        egui::Modal::new(egui::Id::new("journal")).frame(card(CARD, LINE).inner_margin(Margin::same(22))).show(
            ctx,
            |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(bold(tr("Stock journal"), 22.0).color(NAVY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = primary(ui, tr("Close")).clicked()
                    });
                });
                ui.label(RichText::new(tr("What the scans changed in the stock in Odoo, newest first.")).color(MUTED));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Since:")).color(MUTED));
                    for (hours, text) in JOURNAL_SPANS {
                        let chosen = self.journal_hours == *hours;
                        let text = if chosen {
                            bold(tr(text), 15.0).color(Color32::WHITE)
                        } else {
                            RichText::new(tr(text)).color(NAVY)
                        };
                        let button =
                            Button::new(text).fill(if chosen { NAVY } else { Color32::from_rgb(0xe8, 0xec, 0xf1) });
                        if ui.add(button).clicked() {
                            self.journal_hours = *hours;
                            self.journal_page = 0;
                        }
                    }
                });
                let mut groups = journal::groups(&self.journal, self.since(), &Client::identity(&self.cfg.odoo));
                // By default, the stock's changes only; scans that changed
                // nothing are one click away (the product it was opened for
                // always shows).
                let quiet = groups.iter().filter(|g| !g.changed).count();
                if quiet > 0 {
                    let text = format!("{} ({quiet})", tr("Also show the scans that changed nothing"));
                    ui.checkbox(&mut self.journal_scans, RichText::new(text).color(INK));
                }
                if !self.journal_scans {
                    groups.retain(|g| g.changed || Some(g.product_id) == self.journal_focus);
                }
                if let Some(problem) = &self.stock_problem {
                    ui.label(RichText::new(format!("✖  {problem}")).color(RED));
                }
                let pages = groups.len().div_ceil(JOURNAL_PAGE).max(1);
                if std::mem::take(&mut self.journal_jump)
                    && let Some(at) = groups.iter().position(|g| Some(g.product_id) == self.journal_focus)
                {
                    self.journal_page = at / JOURNAL_PAGE;
                }
                self.journal_page = self.journal_page.min(pages - 1);
                let page = self.journal_page;
                if pages > 1 {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(page > 0, Button::new(format!("◀  {}", tr("Previous")))).clicked() {
                            self.journal_page -= 1;
                        }
                        ui.label(RichText::new(format!("{} {} / {pages}", tr("Page"), page + 1)).color(INK));
                        if ui.add_enabled(page + 1 < pages, Button::new(format!("{}  ▶", tr("Next")))).clicked() {
                            self.journal_page += 1;
                        }
                        ui.label(RichText::new(format!("·  {} {}", groups.len(), tr("products"))).color(MUTED));
                    });
                }
                ui.add_space(6.0);
                if groups.is_empty() {
                    ui.label(RichText::new(tr("Nothing in the journal for this period.")).color(MUTED));
                }
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height.min(480.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for group in groups.iter().skip(page * JOURNAL_PAGE).take(JOURNAL_PAGE) {
                            ui.add(egui::Separator::default().spacing(6.0));
                            let focused = Some(group.product_id) == self.journal_focus;
                            // The product the journal was opened for stands out.
                            let frame = if focused {
                                Frame::new()
                                    .fill(AMBER_BG)
                                    .stroke(Stroke::new(1.0, AMBER))
                                    .corner_radius(6)
                                    .inner_margin(Margin::symmetric(8, 6))
                            } else {
                                Frame::new().inner_margin(Margin::symmetric(8, 0))
                            };
                            frame.show(ui, |ui| {
                                // The name on its own line, the stock and the buttons under it.
                                ui.add(Label::new(bold(&group.name, 15.5).color(INK)).truncate());
                                ui.horizontal(|ui| {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if group.template_id > 0 {
                                            open_in_odoo(ui, &self.cfg.odoo, group.template_id);
                                        }
                                        self.fix_button(
                                            ui,
                                            &group.lines,
                                            group.fix().zip(group.fix_text()),
                                            &mut action,
                                        );
                                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                            ui.add(Label::new(group_line(group)).truncate());
                                        });
                                    });
                                });
                                // Each scan of the product, on demand.
                                let title = format!("{} {}", tr("Detail:"), scans(group.scans(&self.journal)));
                                egui::CollapsingHeader::new(RichText::new(title).color(MUTED).size(13.0))
                                    .id_salt(("journal", group.product_id))
                                    .default_open(focused)
                                    .show(ui, |ui| {
                                        for &i in group.lines.iter().rev() {
                                            let entry = &self.journal[i];
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(entry.when()).color(MUTED).size(13.0));
                                                ui.label(journal_line(entry).size(13.5));
                                            });
                                        }
                                    });
                            });
                        }
                    });
            },
        );
        if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.journal_open = false;
        }
        self.act(action);
    }

    fn history(&mut self, ui: &mut egui::Ui) {
        if self.history.is_empty() {
            return;
        }
        let mut action = None;
        card(CARD, LINE).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(tr("Last labels"), 16.0).color(NAVY));
            ui.add_space(2.0);
            for (i, entry) in self.history.iter().enumerate() {
                if i > 0 {
                    ui.add(egui::Separator::default().spacing(4.0));
                }
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr("Print again")).clicked() {
                            action = Some(Action::Reprint(i));
                        }
                        if let Some(price) = &entry.data.price {
                            ui.label(bold(&price.text(), 15.0).color(INK));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(bold(&format!("{} ×", entry.copies), 15.0).color(TEAL));
                            ui.add(Label::new(RichText::new(&entry.data.name).color(INK)).truncate());
                        });
                    });
                });
            }
        });
        self.act(action);
    }

    fn act(&mut self, action: Option<Action>) {
        match action {
            Some(Action::OpenSettings) => self.open_settings(),
            Some(Action::PrintShown) => self.print_shown(),
            Some(Action::Reprint(i)) => {
                let data = self.history[i].data.clone();
                self.queue_print(data);
            }
            Some(Action::Fix(lines, fix)) => self.fix(lines, fix),
            Some(Action::ShowInJournal(product)) => {
                self.journal_open = true;
                self.journal_focus = Some(product);
                self.journal_jump = true;
            }
            Some(Action::Search(words)) => self.open_search(words, None),
            Some(Action::NewBarcode(product_id, data)) => self.open_new_barcode(product_id, data),
            None => {}
        }
    }

    fn settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(settings) = &mut self.settings else {
            return;
        };
        let (mut save, mut cancel, mut check, mut test) = (false, false, false, false);
        let printer = self.cfg.printer.clone();
        egui::Modal::new(egui::Id::new("settings")).frame(card(CARD, LINE).inner_margin(Margin::same(22))).show(
            ctx,
            |ui| {
                ui.set_width(500.0);
                ui.label(bold(tr("Settings"), 22.0).color(NAVY));
                ui.add_space(10.0);

                section(ui, "Odoo");
                egui::Grid::new("odoo").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label(tr("Odoo address"));
                    ui.add_sized(
                        FIELD,
                        TextEdit::singleline(&mut settings.odoo.url).hint_text("https://www.example.com"),
                    );
                    ui.end_row();
                    ui.label(tr("API key"));
                    ui.add_sized(FIELD, TextEdit::singleline(&mut settings.odoo.api_key).password(true))
                        .on_hover_text(tr("In Odoo: My profile → Account security → New API key"));
                    ui.end_row();
                    ui.label(tr("Language of the names"));
                    language_choice(ui, &mut settings.odoo.lang);
                    ui.end_row();
                    ui.label(tr("Database (optional)"));
                    ui.add_sized(FIELD, TextEdit::singleline(&mut settings.odoo.database));
                    ui.end_row();
                    ui.label(tr("Barcode prefix"));
                    ui.add_sized(FIELD, TextEdit::singleline(&mut settings.odoo.barcode_prefix).char_limit(10))
                        .on_hover_text(tr(
                            "Start of the barcodes Krakiteque makes: digits for standard EAN-13 codes (040, 045 to 049), letters for the shop's own (SHOP)",
                        ));
                    ui.end_row();
                    ui.label("");
                    new_barcode::prefix_hint(ui, &settings.odoo.barcode_prefix);
                    ui.end_row();
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    check =
                        ui.add_enabled(settings.odoo.is_complete(), Button::new(tr("Test the connection"))).clicked();
                    match &settings.check {
                        Check::NotRun => {}
                        Check::Running => {
                            ui.add(egui::Spinner::new().color(TEAL));
                            ui.label(RichText::new(tr("Testing…")).color(MUTED));
                        }
                        Check::Passed(count) => {
                            let text = format!("✔  {} — {count} {}", tr("Connected"), tr("products visible"));
                            ui.label(RichText::new(text).color(OLIVE));
                        }
                        Check::Failed(message) => {
                            ui.add(Label::new(RichText::new(format!("✖  {message}")).color(RED)).wrap());
                        }
                    }
                });

                ui.add_space(16.0);
                section(ui, tr("Label"));
                ui.horizontal(|ui| {
                    ui.label(tr("Width"));
                    ui.add(
                        egui::DragValue::new(&mut settings.width_mm)
                            .range(15.0..=150.0)
                            .speed(1.0)
                            .fixed_decimals(0)
                            .suffix(" mm"),
                    );
                    ui.add_space(8.0);
                    ui.label(tr("Height"));
                    ui.add(
                        egui::DragValue::new(&mut settings.height_mm)
                            .range(10.0..=150.0)
                            .speed(1.0)
                            .fixed_decimals(0)
                            .suffix(" mm"),
                    );
                    ui.add_space(8.0);
                    if ui.button("57 × 32").on_hover_text("Dymo 11354").clicked() {
                        let standard = LabelConfig::default();
                        (settings.width_mm, settings.height_mm) = (standard.width_mm, standard.height_mm);
                    }
                });
                ui.checkbox(&mut settings.logo, tr("Shop logo on the label"));
                ui.checkbox(&mut settings.rotate, tr("Turn the label a quarter turn")).on_hover_text(tr(
                    "When the label comes out sideways and cut off: some drivers feed it the other way round.",
                ));

                ui.add_space(16.0);
                section(ui, tr("Printer"));
                ui.horizontal(|ui| {
                    let name = if printer.is_empty() { "—".to_string() } else { display(&printer) };
                    ui.label(RichText::new(name).color(INK));
                    test = ui.add_enabled(!printer.is_empty(), Button::new(tr("Print a test label"))).clicked();
                });
                // The roll's paper: picking it also sets the label's size.
                ui.horizontal(|ui| {
                    ui.label(tr("Paper (the roll's)"));
                    let shown =
                        if settings.paper.is_empty() { tr("Automatic").to_string() } else { settings.paper.clone() };
                    egui::ComboBox::from_id_salt("paper").selected_text(shown).width(300.0).height(360.0).show_ui(
                        ui,
                        |ui| {
                            // Type a number, the list keeps what matches.
                            let search = ui.add(
                                TextEdit::singleline(&mut settings.paper_search)
                                    .hint_text(tr("Type to search…"))
                                    .desired_width(f32::INFINITY),
                            );
                            if !search.has_focus() {
                                search.request_focus();
                            }
                            ui.separator();
                            let wanted = settings.paper_search.trim().to_lowercase();
                            if wanted.is_empty() {
                                ui.selectable_value(&mut settings.paper, String::new(), tr("Automatic"));
                            }
                            for (name, size) in
                                settings.papers.iter().filter(|(name, _)| name.to_lowercase().contains(&wanted))
                            {
                                let text =
                                    format!("{name}  —  {} × {} mm", mm(size.0.min(size.1)), mm(size.0.max(size.1)));
                                if ui.selectable_label(settings.paper == *name, text).clicked() {
                                    settings.paper = name.clone();
                                    // The label lies along the roll: long side first.
                                    settings.width_mm = size.0.max(size.1).round();
                                    settings.height_mm = size.0.min(size.1).round();
                                }
                            }
                        },
                    );
                });

                ui.add_space(16.0);
                let file = format!("{} {}", tr("Settings file:"), config::path().display());
                ui.label(RichText::new(file).size(12.0).color(MUTED));
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    save = primary(ui, tr("Save")).clicked();
                    cancel = ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape));
                });
            },
        );

        // What the dialog holds, as a configuration to try or to keep.
        let mut tried = self.cfg.clone();
        tried.odoo = settings.odoo.clone();
        tried.label.width_mm = settings.width_mm;
        tried.label.height_mm = settings.height_mm;
        tried.label.rotate = settings.rotate;
        tried.label.paper = settings.paper.clone();
        tried.label.logo = settings.logo;
        if check {
            settings.check = Check::Running;
        }
        if check {
            self.send(Job::Check, tried.clone(), None);
        }
        if test {
            self.send(Job::TestPrint, tried.clone(), Some(tr("Printing a test label…").into()));
        }
        if save {
            self.cfg = tried;
            self.settings = None;
            self.refresh_paper(false);
        } else if cancel {
            self.settings = None;
        }
    }

    fn snapshot_step(&mut self, ui: &egui::Ui) {
        let Some(path) = &self.snapshot else { return };
        let ctx = ui.ctx();
        let shot = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = shot {
            let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let saved = std::fs::File::create(path).map_err(anyhow::Error::from).and_then(|file| {
                let mut encoder =
                    png::Encoder::new(std::io::BufWriter::new(file), image.size[0] as u32, image.size[1] as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.write_header()?.write_image_data(&rgba)?;
                Ok(())
            });
            if let Err(e) = saved {
                eprintln!("krakiteque: snapshot: {e:#}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if ui.input(|i| i.time) >= 4.0
            && self.busy.is_none()
            && self.adjusting.is_none()
            && !self.dialog_working()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

impl Settings {
    fn of(cfg: &Config) -> Settings {
        Settings {
            odoo: cfg.odoo.clone(),
            width_mm: cfg.label.width_mm,
            height_mm: cfg.label.height_mm,
            rotate: cfg.label.rotate,
            paper: cfg.label.paper.clone(),
            papers: sorted_papers(printer::papers(&cfg.printer)),
            paper_search: String::new(),
            logo: cfg.label.logo,
            check: Check::NotRun,
        }
    }
}

/// Papers in a natural order: by their numbers as numbers ("30252" before
/// "30336", "11354" before "30252"), then by name.
fn sorted_papers(mut papers: Vec<(String, (f32, f32))>) -> Vec<(String, (f32, f32))> {
    fn key(name: &str) -> (u64, String) {
        let digits: String =
            name.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        (digits.parse().unwrap_or(u64::MAX), name.to_lowercase())
    }
    papers.sort_by_key(|(name, _)| key(name));
    papers
}

/// A drawing to pick: its picture, its name, a thick border once picked.
fn tile(ui: &mut egui::Ui, choice: &Choice, width: f32, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 118.0), Sense::click());
    let (fill, stroke) = if selected {
        (Color32::WHITE, Stroke::new(4.0, TEAL))
    } else if response.hovered() {
        (Color32::WHITE, Stroke::new(2.0, NAVY_SOFT))
    } else {
        (Color32::WHITE, Stroke::new(1.0, LINE))
    };
    ui.painter().rect(rect, CornerRadius::same(12), fill, stroke, StrokeKind::Inside);
    let room = Vec2::new(rect.width() - 24.0, 76.0);
    let size = choice.thumbnail.size_vec2();
    let fitted = size * (room.x / size.x).min(room.y / size.y);
    let image = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 10.0 + room.y / 2.0), fitted);
    egui::Image::from_texture(&choice.thumbnail).paint_at(ui, image);
    let name = FontId::new(16.0, FontFamily::Name(BOLD.into()));
    ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_BOTTOM, choice.name, name, INK);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn language_choice(ui: &mut egui::Ui, lang: &mut String) {
    let mut choices = vec![
        (String::new(), tr("Language of the Odoo user").to_string()),
        ("fr_BE".to_string(), "Français (fr_BE)".to_string()),
        ("nl_BE".to_string(), "Nederlands (nl_BE)".to_string()),
        ("en_US".to_string(), "English (en_US)".to_string()),
    ];
    if !choices.iter().any(|(code, _)| code == lang.as_str()) {
        choices.push((lang.clone(), lang.clone()));
    }
    let selected =
        choices.iter().find(|(code, _)| code == lang.as_str()).map(|(_, name)| name.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt("lang").selected_text(selected).width(FIELD[0]).show_ui(ui, |ui| {
        for (code, name) in choices {
            ui.selectable_value(lang, code, name);
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        self.settle_pending(&ctx);
        self.header(ui);
        egui::CentralPanel::default().frame(Frame::new().fill(PAGE).inner_margin(Margin::same(16))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.focus_warning(ui);
                self.scan_card(ui);
                ui.add_space(12.0);
                self.result_card(ui);
                ui.add_space(12.0);
                self.history(ui);
            });
        });
        self.settings_dialog(&ctx);
        self.fun_dialog(&ctx);
        self.journal_dialog(&ctx);
        self.search_dialog(&ctx);
        self.new_barcode_dialog(&ctx);
        self.refresh_paper(false);
        self.snapshot_step(ui);
        if self.cfg != self.saved {
            let saved = self.cfg.save();
            self.saved = self.cfg.clone();
            if let Err(e) = saved {
                self.outcome = Outcome::Failed(format!("{e:#}"));
            }
        }
    }
}

/// Lato for the interface too, a bold family for titles, a light theme.
fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("lato".into(), Arc::new(FontData::from_static(label::REGULAR)));
    fonts.font_data.insert("lato-bold".into(), Arc::new(FontData::from_static(label::BOLD)));
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "lato".into());
    let bold_family = std::iter::once("lato-bold".to_string()).chain(fallbacks).collect();
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold_family);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        let visuals = &mut style.visuals;
        visuals.panel_fill = PAGE;
        visuals.window_fill = CARD;
        visuals.extreme_bg_color = Color32::WHITE;
        visuals.selection.bg_fill = Color32::from_rgb(0xcf, 0xe3, 0xea);
        visuals.selection.stroke = Stroke::new(1.5, NAVY);
        visuals.hyperlink_color = NAVY;
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xe8, 0xec, 0xf1);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xe8, 0xec, 0xf1);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xdb, 0xe4, 0xec);
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            // Small enough for a check box to stay a box.
            widget.corner_radius = CornerRadius::same(4);
        }
    });
}

fn card(fill: Color32, stroke: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if stroke == LINE { 1.0 } else { 1.5 }, stroke))
        .corner_radius(10)
        .inner_margin(Margin::same(16))
        .shadow(Shadow { offset: [0, 1], blur: 6, spread: 0, color: Color32::from_black_alpha(14) })
}

fn bold(text: &str, size: f32) -> RichText {
    RichText::new(text).family(FontFamily::Name(BOLD.into())).size(size)
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(bold(title, 15.0).color(TEAL));
    ui.add_space(2.0);
}

fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(Button::new(bold(text, 15.0).color(Color32::WHITE)).fill(NAVY).min_size(Vec2::new(0.0, 36.0)))
}

/// CUPS names have underscores for spaces.
fn display(printer: &str) -> String {
    printer.replace('_', " ")
}

fn mm(value: f32) -> String {
    if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") }
}

/// Opens the product's form in Odoo, in the browser: Point of Sale ›
/// Products, the back office, not the till.
fn open_in_odoo(ui: &mut egui::Ui, odoo: &OdooConfig, template_id: i64) {
    let base = odoo.url.trim().trim_end_matches('/');
    let url = format!("{base}/odoo/action-point_of_sale.product_template_action_pos_product/{template_id}");
    let button = ui
        .button(format!("↗  {}", tr("Open in Odoo")))
        .on_hover_text(tr("The product's form in Odoo (Point of Sale › Products), in the browser"));
    if button.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// "1 scan", "3 scans".
fn scans(count: usize) -> String {
    format!("{count} {}", if count == 1 { tr("scan") } else { tr("scans") })
}

/// A product's total over the period, in the colour of what happened.
fn group_line(group: &journal::Group) -> RichText {
    if group.uncertain {
        let text = format!("{} {}  ⏳ {}", tr("Stock:"), group.stock_text(), tr("checking with Odoo…"));
        return bold(&text, 15.0).color(AMBER);
    }
    let colour = if group.added > 0.0 {
        OLIVE
    } else if group.added < 0.0 {
        NAVY
    } else {
        MUTED
    };
    let text = format!("{} {}", tr("Stock:"), group.stock_text());
    bold(&text, 15.0).color(colour)
}

/// A journal line's stock, in the colour of what happened.
fn journal_line(entry: &journal::Entry) -> RichText {
    let mut text = format!("{} {}", tr("Stock:"), entry.stock_text());
    let colour = if entry.pending.is_some() {
        text = format!("{text} — {}", tr("Odoo did not answer, checking…"));
        AMBER
    } else if entry.error.is_some() {
        text = format!("{text} — {} {}", tr("not changed:"), entry.error.as_deref().unwrap_or_default());
        RED
    } else if entry.added > 0.0 {
        OLIVE
    } else if entry.added < 0.0 {
        NAVY
    } else {
        MUTED
    };
    let note = match (entry.added, entry.corrects.is_some(), entry.settled) {
        (a, _, _) if a < 0.0 => Some(tr("undo")),
        (a, true, _) if a > 0.0 => Some(tr("added afterwards")),
        (a, _, true) if a > 0.0 => Some(tr("undone below")),
        (_, _, true) => Some(tr("added below")),
        _ => None,
    };
    if let Some(note) = note {
        text = format!("{text}  ({note})");
    }
    bold(&text, 15.0).color(colour)
}

fn describe(data: &LabelData) -> String {
    match &data.price {
        Some(price) => format!("{} — {}", data.name, price.text()),
        None => data.name.clone(),
    }
}

/// The window's icon: the taskbar's and the title bar's.
fn window_icon() -> egui::IconData {
    let decoder = png::Decoder::new(std::io::Cursor::new(crate::ICON));
    let mut reader = decoder.read_info().expect("the embedded icon");
    let mut rgba = vec![0; reader.output_buffer_size().expect("the icon's size")];
    let info = reader.next_frame(&mut rgba).expect("the embedded icon");
    rgba.truncate(info.buffer_size());
    egui::IconData { rgba, width: info.width, height: info.height }
}

pub fn run() -> anyhow::Result<()> {
    let (cfg, problem) = match Config::load() {
        Ok(cfg) => (cfg, None),
        Err(e) => (Config::default(), Some(format!("{e:#}"))),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Krakiteque")
            .with_app_id("krakiteque")
            .with_inner_size([660.0, 800.0])
            // Wide enough for the label's fixed width.
            .with_min_inner_size([520.0, 420.0])
            .with_icon(std::sync::Arc::new(window_icon())),
        ..Default::default()
    };
    eframe::run_native("krakiteque", options, Box::new(move |cc| Ok(Box::new(App::new(cc, cfg, problem)))))
        .map_err(|e| anyhow::anyhow!("{e}"))
}
