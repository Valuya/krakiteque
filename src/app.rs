//! The window: a scan field that always has the keyboard, the printer and the
//! number of labels, the last labels printed, and the settings.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Color32, RichText};

use crate::config::{self, Config, OdooConfig};
use crate::i18n::tr;
use crate::label::{self, LabelData};
use crate::odoo::Client;
use crate::printer;
use crate::station::{self, Lookup};

const GREEN: Color32 = Color32::from_rgb(0x2e, 0xa0, 0x5f);
const RED: Color32 = Color32::from_rgb(0xd6, 0x3a, 0x3a);
const HISTORY: usize = 30;

enum Job {
    Scan(String),
    Reprint(LabelData),
    TestPrint,
    Check,
}

enum Event {
    Printed(LabelData, u32),
    TestPrinted(String),
    Checked(u64),
    Problem(String),
}

enum Status {
    Idle,
    Working(String),
    Done(String),
    Problem(String),
}

struct Entry {
    data: LabelData,
    copies: u32,
}

struct App {
    cfg: Config,
    saved: Config,
    /// Odoo settings being typed, applied by "Save and test".
    draft: OdooConfig,
    settings_open: bool,
    scan: String,
    status: Status,
    printers: Vec<String>,
    history: Vec<Entry>,
    preview: Option<egui::TextureHandle>,
    jobs: Sender<(Job, Config)>,
    events: Receiver<Event>,
    /// Debug aid: LABEL_STATION_SNAPSHOT=file.png saves a picture of the
    /// window after a few seconds, then quits.
    snapshot: Option<std::path::PathBuf>,
}

/// Runs the jobs one after the other, off the interface thread.
fn worker(jobs: Receiver<(Job, Config)>, events: Sender<Event>, ctx: egui::Context) {
    let mut client: Option<Client> = None;
    for (job, cfg) in jobs {
        if client.as_ref().is_none_or(|c| c.config() != &cfg.odoo) {
            client = Some(Client::new(cfg.odoo.clone()));
        }
        let client = client.as_mut().expect("just set");
        let event = handle(job, &cfg, client).unwrap_or_else(|e| Event::Problem(format!("{e:#}")));
        if events.send(event).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn handle(job: Job, cfg: &Config, client: &mut Client) -> anyhow::Result<Event> {
    Ok(match job {
        Job::Scan(code) => match station::scan(client, cfg, &code)? {
            Lookup::Found(data) => Event::Printed(data, cfg.copies),
            Lookup::NotFound => Event::Problem(format!("{} : {code}", tr("Unknown product"))),
            Lookup::Ambiguous(names) => {
                Event::Problem(format!("{} {code} : {}", tr("Several products have the reference"), names.join(" · ")))
            }
        },
        Job::Reprint(data) => {
            printer::print(&cfg.printer, &data, &cfg.label, cfg.copies)?;
            Event::Printed(data, cfg.copies)
        }
        Job::TestPrint => {
            printer::print(&cfg.printer, &LabelData::sample(), &cfg.label, 1)?;
            Event::TestPrinted(cfg.printer.clone())
        }
        Job::Check => Event::Checked(client.check()?),
    })
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, mut cfg: Config, problem: Option<String>) -> App {
        let printers = printer::list();
        if cfg.printer.is_empty() || !printers.contains(&cfg.printer) {
            cfg.printer = printer::guess(&printers).unwrap_or_default();
        }
        let (jobs, job_queue) = channel();
        let (event_queue, events) = channel();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || worker(job_queue, event_queue, ctx));
        let status = match problem {
            Some(p) => Status::Problem(p),
            None if cfg.odoo.is_complete() => Status::Idle,
            None => Status::Problem(tr("Enter the Odoo address and the API key in the settings.").into()),
        };
        let mut app = App {
            settings_open: !cfg.odoo.is_complete(),
            draft: cfg.odoo.clone(),
            saved: cfg.clone(),
            cfg,
            scan: String::new(),
            status,
            printers,
            history: Vec::new(),
            preview: None,
            jobs,
            events,
            snapshot: std::env::var_os("LABEL_STATION_SNAPSHOT").map(Into::into),
        };
        // Debug aid: a code to scan as soon as the window opens.
        if let Ok(code) = std::env::var("LABEL_STATION_SCAN") {
            app.scan = code;
            app.submit_scan();
        }
        app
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
                let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.size[0] as u32, image.size[1] as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.write_header()?.write_image_data(&rgba)?;
                Ok(())
            });
            if let Err(e) = saved {
                eprintln!("label-station: snapshot: {e:#}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if ui.input(|i| i.time) >= 4.0 && !matches!(self.status, Status::Working(_)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }

    fn send(&mut self, job: Job, working: String) {
        self.status = Status::Working(working);
        let _ = self.jobs.send((job, self.cfg.clone()));
    }

    fn submit_scan(&mut self) {
        let code = std::mem::take(&mut self.scan).trim().to_string();
        if code.is_empty() {
            return;
        }
        if !self.cfg.odoo.is_complete() {
            self.settings_open = true;
            self.status = Status::Problem(tr("Enter the Odoo address and the API key in the settings.").into());
            return;
        }
        self.send(Job::Scan(code.clone()), format!("{} {code}…", tr("Looking up")));
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Printed(data, copies) => {
                    self.status = Status::Done(format!("{} : {}", tr("Printed"), describe(&data, copies)));
                    self.show(ctx, &data);
                    self.history.insert(0, Entry { data, copies });
                    self.history.truncate(HISTORY);
                }
                Event::TestPrinted(printer) => {
                    self.status = Status::Done(format!("{} {printer}", tr("Test label printed on")));
                    self.show(ctx, &LabelData::sample());
                }
                Event::Checked(count) => {
                    self.status = Status::Done(format!("{} — {count} {}", tr("Connected to Odoo"), tr("products")));
                }
                Event::Problem(message) => {
                    printer::alert();
                    self.status = Status::Problem(message);
                }
            }
        }
    }

    /// Shows the label as it was sent to the printer.
    fn show(&mut self, ctx: &egui::Context, data: &LabelData) {
        let bitmap = label::render(data, self.cfg.label.width_mm, self.cfg.label.height_mm, 8.0);
        let image = egui::ColorImage::from_gray([bitmap.width as usize, bitmap.height as usize], &bitmap.pixels);
        self.preview = Some(ctx.load_texture("label", image, egui::TextureOptions::LINEAR));
    }

    fn scan_field(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Scan a product")).size(22.0).strong());
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.scan)
                .hint_text(tr("Barcode or reference, then Enter"))
                .font(egui::FontId::proportional(24.0))
                .desired_width(f32::INFINITY),
        );
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            self.submit_scan();
        }
        // The scanner types like a keyboard: keep the field ready for it
        // whenever nothing else is being typed in.
        if entered || ui.memory(|m| m.focused().is_none()) {
            edit.request_focus();
        }
    }

    fn status_line(&self, ui: &mut egui::Ui) {
        let (text, colour) = match &self.status {
            Status::Idle => (tr("Waiting for a scan…").to_string(), ui.visuals().weak_text_color()),
            Status::Working(text) => (text.clone(), ui.visuals().text_color()),
            Status::Done(text) => (format!("✔ {text}"), GREEN),
            Status::Problem(text) => (format!("✖ {text}"), RED),
        };
        ui.label(RichText::new(text).size(18.0).color(colour));
    }

    fn print_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(tr("Printer"));
            let shown = if self.cfg.printer.is_empty() { "—" } else { self.cfg.printer.as_str() };
            egui::ComboBox::from_id_salt("printer").selected_text(shown.to_string()).width(260.0).show_ui(ui, |ui| {
                for name in &self.printers {
                    ui.selectable_value(&mut self.cfg.printer, name.clone(), name.as_str());
                }
            });
            if ui.button("⟳").on_hover_text(tr("Refresh the list of printers")).clicked() {
                self.printers = printer::list();
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Labels per scan"));
            if ui.button("−").clicked() {
                self.cfg.copies = self.cfg.copies.saturating_sub(1);
            }
            ui.add(egui::DragValue::new(&mut self.cfg.copies).range(1..=99));
            if ui.button("+").clicked() {
                self.cfg.copies += 1;
            }
            self.cfg.copies = self.cfg.copies.clamp(1, 99);
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let mut save = false;
        let mut test_print = false;
        egui::CollapsingHeader::new(tr("Settings")).open(self.settings_open.then_some(true)).show(ui, |ui| {
            egui::Grid::new("odoo").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Odoo address"));
                ui.add(egui::TextEdit::singleline(&mut self.draft.url).hint_text("https://www.example.com").desired_width(320.0));
                ui.end_row();
                ui.label(tr("Database (optional)"));
                ui.add(egui::TextEdit::singleline(&mut self.draft.database).desired_width(320.0));
                ui.end_row();
                ui.label(tr("API key"));
                ui.add(egui::TextEdit::singleline(&mut self.draft.api_key).password(true).desired_width(320.0));
                ui.end_row();
                ui.label(tr("Language of the names (optional)"));
                ui.add(egui::TextEdit::singleline(&mut self.draft.lang).hint_text("fr_BE").desired_width(320.0));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                save = ui.button(tr("Save and test")).clicked();
                test_print = ui.button(tr("Print a test label")).clicked();
            });
            ui.weak(format!("{} {}", tr("Settings file:"), config::path().display()));
        });
        // Forced open only until the first interaction.
        self.settings_open = false;
        if save {
            self.cfg.odoo = self.draft.clone();
            self.send(Job::Check, tr("Testing the connection…").into());
        }
        if test_print {
            self.send(Job::TestPrint, tr("Printing a test label…").into());
        }
    }

    fn history(&mut self, ui: &mut egui::Ui) {
        if self.history.is_empty() {
            return;
        }
        ui.label(RichText::new(tr("Last labels")).strong());
        let mut again = None;
        egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
            for (i, entry) in self.history.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("⎙").on_hover_text(tr("Print again")).clicked() {
                        again = Some(i);
                    }
                    ui.label(describe(&entry.data, entry.copies));
                });
            }
        });
        if let Some(i) = again {
            let data = self.history[i].data.clone();
            self.send(Job::Reprint(data), format!("{}…", tr("Print again")));
        }
    }
}

fn describe(data: &LabelData, copies: u32) -> String {
    let price = data.price.as_ref().map(|p| format!(" — {}", p.text())).unwrap_or_default();
    format!("{copies} × {}{price}", data.name)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        self.snapshot_step(ui);
        egui::CentralPanel::default().show(ui, |ui| {
            self.scan_field(ui);
            ui.add_space(6.0);
            self.status_line(ui);
            if let Some(texture) = &self.preview {
                ui.add_space(6.0);
                let size = texture.size_vec2() * (300.0 / texture.size_vec2().x);
                egui::Frame::new().stroke(egui::Stroke::new(1.0, Color32::GRAY)).show(ui, |ui| {
                    ui.add(egui::Image::from_texture(texture).fit_to_exact_size(size));
                });
            }
            ui.add_space(10.0);
            ui.separator();
            self.print_options(ui);
            ui.add_space(4.0);
            self.settings(ui);
            ui.add_space(6.0);
            ui.separator();
            self.history(ui);
        });
        if self.cfg != self.saved {
            match self.cfg.save() {
                Ok(()) => self.saved = self.cfg.clone(),
                Err(e) => self.status = Status::Problem(format!("{e:#}")),
            }
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    let (cfg, problem) = match Config::load() {
        Ok(cfg) => (cfg, None),
        Err(e) => (Config::default(), Some(format!("{e:#}"))),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tr("Product labels"))
            .with_app_id("label-station")
            .with_inner_size([560.0, 680.0])
            .with_min_inner_size([420.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native("label-station", options, Box::new(move |cc| Ok(Box::new(App::new(cc, cfg, problem)))))
        .map_err(|e| anyhow::anyhow!("{e}"))
}
