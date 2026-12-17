//! Finding a product without its code: by words of its name, its brand, its
//! reference, its category, its price. A click on a product does what
//! scanning it would have done.

use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontId, Frame, Key, Label, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, TextEdit, UiBuilder, Vec2,
};

use super::PAGE;
use super::thumbnails::{Thumb, Thumbnails};
use super::{AMBER, AMBER_BG, App, CARD, Event, INK, Job, LINE, MUTED, NAVY, OLIVE, RED, TEAL, bold, card};
use crate::i18n::tr;
use crate::odoo::{Criteria, Found, Product};

/// Products listed at most: past that, more words narrow the list.
pub const RESULTS: usize = 40;

pub struct Search {
    criteria: Criteria,
    /// The prices as typed.
    min_price: String,
    max_price: String,
    /// The scanned code the dialog opened for, if any: written in the journal.
    code: Option<String>,
    /// Why the dialog opened by itself, said above the list.
    intro: Option<String>,
    state: State,
    /// Put the keyboard in the words' field, once.
    focus: bool,
}

enum State {
    Idle,
    Searching,
    Found(Found),
    Failed(String),
}

/// Opens the dialog: next to the scan field, for a product without its code.
pub(super) fn button(ui: &mut egui::Ui) -> bool {
    let text = bold(&format!("🔍  {}", tr("Search by name")), 15.0).color(Color32::WHITE);
    ui.add(Button::new(text).fill(TEAL).min_size(Vec2::new(0.0, 34.0)))
        .on_hover_text(tr("Find a product by its name, brand, reference, category or price"))
        .clicked()
}

impl App {
    /// Opens the dialog on `words`, searching at once when there are some;
    /// with `found`, shows them instead.
    pub(super) fn open_search(&mut self, words: String, found: Option<Found>) {
        let searching = found.is_none() && !words.trim().is_empty();
        if let Some(found) = &found {
            self.thumbnails.want(&found.products, &self.cfg.odoo);
        }
        let mut dialog = Search {
            criteria: Criteria { words, ..Criteria::default() },
            min_price: String::new(),
            max_price: String::new(),
            code: None,
            intro: None,
            state: match found {
                Some(found) => State::Found(found),
                None => State::Idle,
            },
            focus: true,
        };
        if searching {
            dialog.state = State::Searching;
            let _ = self.jobs.send((Job::Search(dialog.criteria.clone()), self.cfg.clone()));
        }
        self.search = Some(dialog);
        if self.categories.is_none() {
            let _ = self.jobs.send((Job::Categories, self.cfg.clone()));
        }
    }

    /// A scan found several products, or none by its code but some by name:
    /// the list to pick the right one from.
    pub(super) fn choose(&mut self, code: String, products: Vec<Product>, total: u64, ambiguous: bool) {
        self.shown = None;
        self.current = None;
        self.unknown = None;
        self.outcome = super::Outcome::Idle;
        let intro = if ambiguous {
            format!("{} {code} : {}", tr("Several products have the reference"), tr("which one is it?"))
        } else {
            format!("{} {code}. {}", tr("No product has the code"), tr("Is it one of these?"))
        };
        // Words to search by name; a reference shared by several products
        // is not one.
        let words = if ambiguous { String::new() } else { code.clone() };
        self.open_search(words, Some(Found { products, total }));
        if let Some(dialog) = &mut self.search {
            dialog.code = Some(code);
            dialog.intro = Some(intro);
        }
    }

    /// The worker's answers to the dialogs.
    pub(super) fn dialog_event(&mut self, event: Event) {
        match event {
            Event::Searched(result) => {
                if let (Some(_), Ok(found)) = (&self.search, &result) {
                    self.thumbnails.want(&found.products, &self.cfg.odoo);
                }
                if let Some(dialog) = &mut self.search {
                    dialog.state = match result {
                        Ok(found) => State::Found(found),
                        Err(e) => State::Failed(e),
                    };
                }
            }
            Event::Categories(Ok(categories)) => self.categories = Some(categories),
            // Without the list, the dialog does without categories.
            Event::Categories(Err(_)) => {}
            Event::BarcodeMade(result) => self.barcode_made(result),
            _ => {}
        }
    }

    /// A dialog waits for Odoo.
    pub(super) fn dialog_working(&self) -> bool {
        let searching = self.search.as_ref().is_some_and(|d| matches!(d.state, State::Searching));
        let loading = self.search.is_some() && self.categories.is_none();
        let pictures = self.search.is_some() && self.thumbnails.loading();
        searching || loading || pictures || self.new_barcode.as_ref().is_some_and(|d| d.working())
    }

    pub(super) fn search_dialog(&mut self, ctx: &egui::Context) {
        self.thumbnails.poll(ctx);
        let Some(dialog) = &mut self.search else { return };
        let thumbnails = &self.thumbnails;
        let (mut search, mut close, mut picked) = (false, false, None);
        let width = (ctx.content_rect().width() - 2.0 * 24.0 - 40.0).clamp(320.0, 760.0);
        let height = (ctx.content_rect().height() - 430.0).max(160.0);
        let separator = self.cfg.label.decimal_separator.clone();
        let (categories, has_brand) = match &self.categories {
            Some((categories, brand)) => (categories.as_slice(), *brand),
            None => (&[][..], true),
        };
        egui::Modal::new(egui::Id::new("search")).frame(card(CARD, LINE).inner_margin(Margin::same(22))).show(
            ctx,
            |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(bold(tr("Find a product"), 22.0).color(NAVY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui.add(Button::new(bold(tr("Close"), 15.0)).min_size(Vec2::new(0.0, 36.0))).clicked();
                    });
                });
                if let Some(intro) = &dialog.intro {
                    Frame::new()
                        .fill(AMBER_BG)
                        .stroke(Stroke::new(1.0, AMBER))
                        .corner_radius(8)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(Label::new(bold(intro, 16.0).color(AMBER)).wrap());
                        });
                }
                let mut enter = false;
                let words = ui.add(
                    TextEdit::singleline(&mut dialog.criteria.words)
                        .hint_text(tr("Words of the name, brand, reference or barcode"))
                        .font(FontId::proportional(22.0))
                        .margin(Margin::symmetric(12, 8))
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut dialog.focus) {
                    words.request_focus();
                }
                enter |= words.lost_focus();
                egui::Grid::new("criteria").num_columns(4).spacing([10.0, 8.0]).show(ui, |ui| {
                    let field = [(width - 220.0) / 2.0, 30.0];
                    if has_brand {
                        ui.label(RichText::new(tr("Brand")).color(MUTED));
                        enter |= ui.add_sized(field, TextEdit::singleline(&mut dialog.criteria.brand)).lost_focus();
                    }
                    ui.label(RichText::new(tr("Reference")).color(MUTED));
                    enter |= ui.add_sized(field, TextEdit::singleline(&mut dialog.criteria.reference)).lost_focus();
                    ui.end_row();
                    if !categories.is_empty() {
                        ui.label(RichText::new(tr("Category")).color(MUTED));
                        let chosen = dialog
                            .criteria
                            .category
                            .and_then(|id| categories.iter().find(|(c, _)| *c == id))
                            .map_or(tr("All categories"), |(_, name)| name.as_str());
                        egui::ComboBox::from_id_salt("category")
                            .selected_text(chosen)
                            .width(field[0])
                            .height(360.0)
                            .show_ui(ui, |ui| {
                                search |= ui
                                    .selectable_value(&mut dialog.criteria.category, None, tr("All categories"))
                                    .clicked();
                                for (id, name) in categories {
                                    search |=
                                        ui.selectable_value(&mut dialog.criteria.category, Some(*id), name).clicked();
                                }
                            });
                    }
                    ui.label(RichText::new(tr("Price")).color(MUTED));
                    ui.horizontal(|ui| {
                        let price = [(field[0] - 70.0) / 2.0, 30.0];
                        enter |= ui
                            .add_sized(price, TextEdit::singleline(&mut dialog.min_price).hint_text(tr("from")))
                            .lost_focus();
                        ui.label("–");
                        enter |= ui
                            .add_sized(price, TextEdit::singleline(&mut dialog.max_price).hint_text(tr("to")))
                            .lost_focus();
                        ui.label("€");
                    });
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    search |= ui
                        .checkbox(&mut dialog.criteria.without_barcode, tr("Only products without a barcode"))
                        .changed();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let button = Button::new(bold(&format!("🔍  {}", tr("Search")), 17.0).color(Color32::WHITE))
                            .fill(NAVY)
                            .min_size(Vec2::new(150.0, 44.0));
                        search |= ui.add(button).clicked();
                    });
                });
                search |= enter && ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(4.0);
                match &dialog.state {
                    State::Idle => {
                        ui.label(RichText::new(tr("Type a few words, then Enter.")).color(MUTED));
                    }
                    State::Searching => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0).color(TEAL));
                            ui.label(RichText::new(tr("Searching…")).color(MUTED));
                        });
                    }
                    State::Failed(message) => {
                        ui.add(Label::new(RichText::new(format!("✖  {message}")).color(RED)).wrap());
                    }
                    State::Found(found) => {
                        let count = if found.products.is_empty() {
                            tr("No product found.").to_string()
                        } else if found.total > found.products.len() as u64 {
                            format!(
                                "{} {} / {} — {}",
                                tr("Products"),
                                found.products.len(),
                                found.total,
                                tr("add words to narrow the list.")
                            )
                        } else {
                            format!("{} {} — {}", found.products.len(), tr("products"), tr("click the right one."))
                        };
                        ui.label(RichText::new(count).color(MUTED));
                        // Room for the rows, the window allowing.
                        let rows = (found.products.len() as f32 * 70.0).min(height);
                        egui::ScrollArea::vertical()
                            .max_height(height)
                            .min_scrolled_height(rows)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for product in &found.products {
                                    if row(ui, product, thumbnails, &separator).clicked() {
                                        picked = Some(product.clone());
                                    }
                                }
                            });
                    }
                }
            },
        );
        if search {
            dialog.criteria.min_price = price(&dialog.min_price);
            dialog.criteria.max_price = price(&dialog.max_price);
            dialog.state = State::Searching;
            let job = Job::Search(dialog.criteria.clone());
            let _ = self.jobs.send((job, self.cfg.clone()));
        }
        if let Some(product) = picked {
            // Journal's code: the one scanned, else the product's own.
            let code = dialog
                .code
                .clone()
                .or_else(|| product.barcode.clone())
                .or_else(|| product.default_code.clone())
                .unwrap_or_default();
            self.search = None;
            self.pick(product, code);
        } else if close || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.search = None;
        }
    }

    /// Does what scanning `product` would have done.
    fn pick(&mut self, product: Product, code: String) {
        let busy = format!("{} {}…", tr("Looking up"), product.name);
        if self.cfg.auto_print {
            self.queued += 1;
        }
        let job = Job::Pick { product, code, print: self.cfg.auto_print, add: self.add_stock };
        self.send(job, self.cfg.clone(), Some(busy));
    }
}

/// A product of the list, all of it one big button: its picture, its name,
/// what tells it apart, its price.
fn row(ui: &mut egui::Ui, product: &Product, thumbnails: &Thumbnails, separator: &str) -> egui::Response {
    const PICTURE: f32 = 52.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), Sense::click());
    let (fill, stroke) = if response.hovered() {
        (Color32::from_rgb(0xea, 0xf3, 0xf6), Stroke::new(2.0, TEAL))
    } else {
        (Color32::WHITE, Stroke::new(1.0, LINE))
    };
    ui.painter().rect(rect, CornerRadius::same(8), fill, stroke, StrokeKind::Inside);
    let frame = egui::Rect::from_min_size(rect.left_top() + Vec2::new(6.0, 6.0), Vec2::splat(PICTURE));
    match thumbnails.get(product.id) {
        Thumb::Picture(texture) => {
            let size = texture.size_vec2();
            let fitted = size * (PICTURE / size.x.max(size.y));
            let image = egui::Rect::from_center_size(frame.center(), fitted);
            egui::Image::from_texture(texture).corner_radius(6).paint_at(ui, image);
        }
        Thumb::Loading => {
            ui.painter().rect_filled(frame, CornerRadius::same(6), PAGE);
            egui::Spinner::new()
                .size(16.0)
                .color(LINE)
                .paint_at(ui, egui::Rect::from_center_size(frame.center(), Vec2::splat(16.0)));
        }
        Thumb::Missing => {
            ui.painter().rect_filled(frame, CornerRadius::same(6), PAGE);
        }
    }
    let inner = rect.shrink2(Vec2::new(14.0, 7.0)).with_min_x(frame.right() + 12.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::right_to_left(Align::Center)));
    {
        let ui = &mut ui;
        let price = format!("{:.2} €", product.price).replace('.', separator);
        ui.label(bold(&price, 17.0).color(INK));
        ui.add_space(12.0);
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(Label::new(bold(&product.name, 16.0).color(INK)).truncate().selectable(false));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let mut details = Vec::new();
                details.extend(product.brand.clone());
                details.extend(product.default_code.clone());
                let mut text = details.join("  ·  ");
                if !text.is_empty() {
                    text += "  ·  ";
                }
                ui.add(Label::new(RichText::new(text).color(MUTED).size(13.5)).selectable(false));
                match &product.barcode {
                    Some(code) => ui.add(Label::new(RichText::new(code).color(MUTED).size(13.5)).selectable(false)),
                    None => ui.add(
                        Label::new(RichText::new(tr("no barcode")).color(AMBER).size(13.5).strong()).selectable(false),
                    ),
                };
                if let Some(stock) = product.on_hand {
                    let text = format!("  ·  {} {}", tr("Stock:"), crate::journal::qty(stock));
                    let colour = if stock > 0.0 { OLIVE } else { MUTED };
                    ui.add(Label::new(RichText::new(text).color(colour).size(13.5)).selectable(false));
                }
            });
        });
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A price as typed: "12,50", "12.5", " 8 ".
fn price(text: &str) -> Option<f64> {
    text.trim().trim_end_matches('€').trim().replace(',', ".").parse().ok().filter(|p: &f64| *p >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_prices() {
        assert_eq!(price("12,50"), Some(12.5));
        assert_eq!(price(" 8 € "), Some(8.0));
        assert_eq!(price(""), None);
        assert_eq!(price("abc"), None);
        assert_eq!(price("-3"), None);
    }
}
