//! A barcode of the shop's own for a product: for one that has none, in
//! place of its barcode, or as one more.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Align, Button, Color32, Frame, Key, Label, Layout, Margin, RichText, Stroke, Vec2};

use super::{
    AMBER, AMBER_BG, Action, App, CARD, Event, INK, Job, LINE, MUTED, NAVY, OLIVE, OLIVE_BG, RED, TEAL, bold, card,
    primary,
};
use crate::config::Config;
use crate::i18n::tr;
use crate::label::LabelData;
use crate::odoo::{Client, NewBarcode};
use crate::own_barcode::{Refused, Scheme};
use crate::station;

pub struct NewBarcodeDialog {
    product_id: i64,
    data: LabelData,
    state: State,
}

enum State {
    Choosing,
    Working,
    Done(String),
    Failed(String),
}

impl NewBarcodeDialog {
    pub(super) fn working(&self) -> bool {
        matches!(self.state, State::Working)
    }
}

/// Debug aid, KRAKITEQUE_NEW_BARCODE: opened once by itself.
static OPENED: AtomicBool = AtomicBool::new(false);

/// Makes the barcode, then shows the label with it, ready to print.
pub(super) fn make(client: &mut Client, cfg: &Config, product_id: i64, kind: NewBarcode) -> Vec<Event> {
    let code = match client.new_barcode(product_id, kind) {
        Ok(code) => code,
        Err(e) => return vec![Event::BarcodeMade(Err(format!("{e:#}")))],
    };
    let mut events = vec![Event::BarcodeMade(Ok(code.clone()))];
    if let Ok(products) = client.find(&code)
        && let [product] = products.as_slice()
    {
        let (mut data, _) = station::chosen(client, cfg, product);
        // One more barcode: the label shows the new one.
        data.barcode = Some(code);
        events.push(Event::Found(data));
    }
    events
}

/// Under the label on show, for a product that has a barcode: to change it.
pub(super) fn button(ui: &mut egui::Ui, data: &LabelData, product_id: i64, action: &mut Option<Action>) {
    if data.barcode.is_none() {
        return;
    }
    let button = ui.button(format!("✚  {}", tr("New barcode…")));
    if button.on_hover_text(tr("Replace the barcode, or add another one")).clicked() {
        *action = Some(Action::NewBarcode(product_id, data.clone()));
    }
}

impl App {
    /// Above the label on show, for a product without a barcode: say so,
    /// with the button that gives it one.
    pub(super) fn barcode_warning(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let Some((data, _)) = &self.shown else { return };
        let line = self.current.and_then(|i| self.journal.get(i)).filter(|e| e.name == data.name);
        let (None, Some(line)) = (&data.barcode, line) else { return };
        ui.add_space(8.0);
        Frame::new()
            .fill(AMBER_BG)
            .stroke(Stroke::new(1.0, AMBER))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, &format!("✚  {}", tr("Generate a barcode"))).clicked() {
                            *action = Some(Action::NewBarcode(line.product_id, data.clone()));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let text = format!("⚠  {}", tr("No barcode: a scan cannot find this product."));
                            ui.add(Label::new(bold(&text, 16.0).color(AMBER)).wrap());
                        });
                    });
                });
            });
    }

    pub(super) fn open_new_barcode(&mut self, product_id: i64, data: LabelData) {
        self.new_barcode = Some(NewBarcodeDialog { product_id, data, state: State::Choosing });
    }

    pub(super) fn barcode_made(&mut self, result: Result<String, String>) {
        if result.is_err() {
            crate::printer::alert();
        }
        if let Some(dialog) = &mut self.new_barcode {
            dialog.state = match result {
                Ok(code) => State::Done(code),
                Err(e) => State::Failed(e),
            };
        }
    }

    pub(super) fn new_barcode_dialog(&mut self, ctx: &egui::Context) {
        self.debug_new_barcode();
        let Some(dialog) = &mut self.new_barcode else { return };
        let scheme = self.cfg.odoo.barcodes();
        let (mut make, mut close, mut settings) = (None, false, false);
        let width = (ctx.content_rect().width() - 2.0 * 24.0 - 40.0).clamp(320.0, 560.0);
        // A new id once done: the dialog takes the size of what it then says.
        let done = matches!(dialog.state, State::Done(_));
        egui::Modal::new(egui::Id::new(("new-barcode", done)))
            .frame(card(CARD, LINE).inner_margin(Margin::same(22)))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.label(bold(tr("Barcode"), 22.0).color(NAVY));
                ui.add(Label::new(bold(&dialog.data.name, 17.0).color(INK)).wrap());
                ui.add_space(6.0);
                let working = matches!(dialog.state, State::Working);
                match (&dialog.state, &scheme, &dialog.data.barcode) {
                    (State::Done(code), _, _) => {
                        note(ui, OLIVE, OLIVE_BG, &format!("✔  {} {code}", tr("New barcode, saved in Odoo:")));
                        ui.label(
                            RichText::new(tr("The label on show has it: print it and stick it on the product."))
                                .color(INK),
                        );
                    }
                    (_, Err(refused), _) => {
                        let text = format!("{} {}", tr(refused.text()), tr("See Settings, Odoo section."));
                        note(ui, AMBER, AMBER_BG, &format!("⚠  {text}"));
                        settings = primary(ui, tr("Open the settings")).clicked();
                    }
                    (_, Ok(scheme), None) => {
                        ui.label(RichText::new(tr("This product has no barcode.")).color(INK));
                        ui.label(RichText::new(example(scheme)).color(MUTED));
                        ui.add_space(6.0);
                        if big(ui, working, OLIVE, &format!("✚  {}", tr("Generate a barcode"))) {
                            make = Some(NewBarcode::Main);
                        }
                    }
                    (_, Ok(_), Some(current)) => {
                        ui.label(RichText::new(format!("{} {current}", tr("Barcode now:"))).color(INK));
                        ui.add_space(6.0);
                        if big(ui, working, OLIVE, &format!("✚  {}", tr("Add a second barcode"))) {
                            make = Some(NewBarcode::Extra);
                        }
                        ui.label(RichText::new(tr("Both barcodes will find the product.")).color(MUTED));
                        ui.add_space(8.0);
                        if big(ui, working, NAVY, &format!("⟲  {}", tr("Replace the barcode"))) {
                            make = Some(NewBarcode::Main);
                        }
                        ui.label(RichText::new(tr("The old barcode will no longer find the product.")).color(MUTED));
                    }
                }
                match &dialog.state {
                    State::Working => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0).color(TEAL));
                            ui.label(RichText::new(tr("Saving in Odoo…")).color(MUTED));
                        });
                    }
                    State::Failed(message) => {
                        ui.add(Label::new(RichText::new(format!("✖  {message}")).color(RED)).wrap());
                    }
                    State::Choosing | State::Done(_) => {}
                }
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let button = Button::new(bold(tr("Close"), 15.0)).min_size(Vec2::new(0.0, 40.0));
                    close = ui.add_enabled(!working, button).clicked();
                });
            });
        if let Some(kind) = make {
            dialog.state = State::Working;
            let job = Job::NewBarcode { product_id: dialog.product_id, kind };
            let _ = self.jobs.send((job, self.cfg.clone()));
        } else if settings {
            self.new_barcode = None;
            self.open_settings();
        } else if (close || ctx.input(|i| i.key_pressed(Key::Escape))) && !dialog.working() {
            self.new_barcode = None;
        }
    }

    /// Debug aid: KRAKITEQUE_NEW_BARCODE opens the dialog on the first label
    /// shown; "add" or "replace" also clicks that button (on a test Odoo!).
    fn debug_new_barcode(&mut self) {
        let Ok(click) = std::env::var("KRAKITEQUE_NEW_BARCODE") else { return };
        let line = self.current.and_then(|i| self.journal.get(i));
        let (Some((data, _)), Some(line)) = (&self.shown, line) else { return };
        if OPENED.swap(true, Ordering::Relaxed) {
            return;
        }
        let (product_id, data) = (line.product_id, data.clone());
        self.open_new_barcode(product_id, data);
        let kind = match click.as_str() {
            "add" => NewBarcode::Extra,
            "replace" => NewBarcode::Main,
            _ => return,
        };
        if let Some(dialog) = &mut self.new_barcode {
            dialog.state = State::Working;
        }
        let job = Job::NewBarcode { product_id, kind };
        let _ = self.jobs.send((job, self.cfg.clone()));
    }
}

/// What the barcodes will look like.
fn example(scheme: &Scheme) -> String {
    let kind = match scheme {
        Scheme::Ean13(_) => tr("a standard EAN-13, like"),
        Scheme::Letters(_) => tr("one of the shop's own, like"),
    };
    format!("{} {kind} {}", tr("Krakiteque gives it a new one:"), scheme.code(123).unwrap_or_default())
}

/// Under the prefix in the settings: what it makes, or what is wrong.
pub(super) fn prefix_hint(ui: &mut egui::Ui, prefix: &str) {
    let (text, colour) = match Scheme::of(prefix) {
        Ok(scheme) => (format!("{} {}", tr("e.g."), scheme.code(123).unwrap_or_default()), MUTED),
        Err(Refused::Empty) => (tr("No barcodes made.").to_string(), MUTED),
        Err(refused) => (tr(refused.text()).to_string(), RED),
    };
    ui.add(Label::new(RichText::new(text).color(colour).size(13.0)).wrap());
}

fn note(ui: &mut egui::Ui, colour: Color32, fill: Color32, text: &str) {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, colour))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(bold(text, 16.0).color(colour)).wrap());
        });
}

/// A wide button that is hard to miss.
fn big(ui: &mut egui::Ui, working: bool, fill: Color32, text: &str) -> bool {
    let button =
        Button::new(bold(text, 18.0).color(Color32::WHITE)).fill(fill).min_size(Vec2::new(ui.available_width(), 50.0));
    ui.add_enabled(!working, button).clicked()
}
