//! Finding a product without its code: by words of its name, its brand, its
//! reference, its category, its price, its dates and more. A click on a
//! product does what scanning it would have done.

mod pickers;
mod suggest;

use chrono::Local;
use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontId, Frame, Key, Label, Layout, Margin, Popup, RichText, Sense,
    Stroke, StrokeKind, TextEdit, UiBuilder, Vec2,
};

use super::PAGE;
use super::thumbnails::{Thumb, Thumbnails};
use super::{AMBER, AMBER_BG, App, CARD, Event, INK, Job, LINE, MUTED, NAVY, OLIVE, RED, TEAL, bold, card};
use crate::i18n::tr;
use crate::odoo::{Archived, Choice, Client, Criteria, Fields, Found, Order, Product, Stock};
use pickers::{Period, price};
use suggest::{Suggest, fold};

/// Products listed at most: past that, more words narrow the list.
pub const RESULTS: usize = 40;

/// What the dialog's criteria choose from, read once.
pub struct Lists {
    pub categories: Vec<(i64, String)>,
    /// The brands in use; `None` where products have no brand.
    pub brands: Option<Vec<Choice>>,
    /// The suppliers products have: none without supplier prices.
    pub suppliers: Vec<Choice>,
    /// The optional criteria this Odoo has the fields for.
    pub fields: Fields,
    /// The end of the price slider: the highest price, rounded up.
    pub top_price: f64,
}

/// Reads the lists (the worker's side).
pub(super) fn lists(client: &mut Client) -> Result<Lists, String> {
    let categories = client.categories().map_err(|e| format!("{e:#}"))?;
    // Without the brands, the brand field still searches by name.
    let brands = client.brands().unwrap_or_else(|_| client.brand_field().map(|_| Vec::new()));
    // Each of the others missing: the dialog does without it.
    let fields = client.fields().unwrap_or_default();
    let suppliers = if fields.suppliers { client.suppliers().unwrap_or_default() } else { Vec::new() };
    let top_price = pickers::slider_top(client.top_price().unwrap_or_default());
    Ok(Lists { categories, brands, suppliers, fields, top_price })
}

pub struct Search {
    criteria: Criteria,
    /// The prices as typed.
    min_price: String,
    max_price: String,
    /// When products were added, and last changed.
    added: Period,
    updated: Period,
    /// The criteria past the first ones are shown.
    more: bool,
    /// The scanned code the dialog opened for, if any: written in the journal.
    code: Option<String>,
    /// Why the dialog opened by itself, said above the list.
    intro: Option<String>,
    state: State,
    /// Put the keyboard in the words' field, once.
    focus: bool,
    /// The names suggested under the brand and supplier fields.
    brands: Suggest,
    suppliers: Suggest,
    /// Debug aids: search once the lists are read; open a calendar.
    run: bool,
    calendar: bool,
}

impl Search {
    /// The criteria past the first ones in use.
    fn more_in_use(&self) -> usize {
        let c = &self.criteria;
        [
            self.added.is_set(),
            self.updated.is_set(),
            c.stock != Stock::Any,
            c.pos.is_some(),
            c.website.is_some(),
            !c.supplier.trim().is_empty(),
            c.archived != Archived::No,
        ]
        .into_iter()
        .filter(|used| *used)
        .count()
    }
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

/// A criterion's name, left of it.
fn name(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED));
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
            added: Period::default(),
            updated: Period::default(),
            more: false,
            code: None,
            intro: None,
            state: match found {
                Some(found) => State::Found(found),
                None => State::Idle,
            },
            focus: true,
            brands: Suggest::default(),
            suppliers: Suggest::default(),
            run: false,
            calendar: false,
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
            Event::Categories(Ok(lists)) => self.categories = Some(lists),
            // Without the list, the dialog does without categories.
            Event::Categories(Err(_)) => {}
            Event::BarcodeMade(result) => self.barcode_made(result),
            _ => {}
        }
    }

    /// Debug aid: `typed` in the brand field, its suggestions shown.
    pub(super) fn type_brand(&mut self, typed: String) {
        if let Some(dialog) = &mut self.search {
            dialog.focus = false;
            dialog.criteria.brand = typed;
            dialog.brands.suggest = true;
        }
    }

    /// Debug aid: criteria set, then searched, from `KRAKITEQUE_CRITERIA`:
    /// "price:5-25", "more:7" (the other criteria shown, added in the last 7
    /// days), "more:1/12/2026-17/12/2026", "calendar" (its first one open),
    /// joined by ";".
    pub(super) fn debug_criteria(&mut self, criteria: &str) {
        let Some(dialog) = &mut self.search else { return };
        for part in criteria.split(';') {
            let (key, value) = part.split_once(':').unwrap_or((part, ""));
            match key {
                "price" => {
                    let (min, max) = value.split_once('-').unwrap_or((value, ""));
                    (dialog.min_price, dialog.max_price) = (min.to_string(), max.to_string());
                }
                "more" => {
                    dialog.more = true;
                    if let Ok(days) = value.parse() {
                        dialog.added.days = Some(days);
                    } else if let Some((from, to)) = value.split_once('-') {
                        (dialog.added.from, dialog.added.to) = (from.to_string(), to.to_string());
                    }
                }
                "calendar" => dialog.calendar = true,
                _ => {}
            }
        }
        dialog.run = true;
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
        // Escape closes a list or a calendar first.
        let popup = Popup::is_any_open(ctx);
        let Some(dialog) = &mut self.search else { return };
        let thumbnails = &self.thumbnails;
        let (mut search, mut close, mut picked) = (false, false, None);
        let width = (ctx.content_rect().width() - 2.0 * 24.0 - 40.0).clamp(320.0, 860.0);
        let separator = self.cfg.label.decimal_separator.clone();
        let lists = self.categories.as_ref();
        let categories = lists.map_or(&[][..], |l| l.categories.as_slice());
        let brands = lists.and_then(|l| l.brands.as_deref());
        let suppliers = lists.map_or(&[][..], |l| l.suppliers.as_slice());
        let fields = lists.map(|l| l.fields).unwrap_or_default();
        let top_price = lists.map_or(0.0, |l| l.top_price);
        // The dialog's height, the window allowing: its margins and a gap
        // around it taken away.
        let room = ctx.content_rect().height() - 2.0 * 22.0 - 2.0 * 16.0;
        if lists.is_some() {
            search |= std::mem::take(&mut dialog.run);
            if std::mem::take(&mut dialog.calendar) {
                Popup::open_id(ctx, egui::Id::new("added").with("from"));
            }
        }
        egui::Modal::new(egui::Id::new("search")).frame(card(CARD, LINE).inner_margin(Margin::same(22))).show(
            ctx,
            |ui| {
                ui.set_width(width);
                // Where the dialog starts: what is shown takes room from there.
                let top = ui.cursor().top();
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
                ui.horizontal(|ui| {
                    // The button first, from the right: the field takes the rest.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let button = Button::new(bold(&format!("🔍  {}", tr("Search")), 17.0).color(Color32::WHITE))
                            .fill(NAVY)
                            .min_size(Vec2::new(150.0, 46.0));
                        search |= ui.add(button).clicked();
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
                    });
                });
                egui::Grid::new("criteria").num_columns(4).spacing([10.0, 8.0]).show(ui, |ui| {
                    let field = [(width - 220.0) / 2.0, 30.0];
                    if let Some(brands) = brands {
                        name(ui, tr("Brand"));
                        let id = egui::Id::new("brand-field");
                        let text = &mut dialog.criteria.brand;
                        let (lost, picked) = suggest::field(ui, id, text, &mut dialog.brands, brands, field);
                        enter |= lost;
                        search |= picked;
                    }
                    name(ui, tr("Reference"));
                    enter |= ui.add_sized(field, TextEdit::singleline(&mut dialog.criteria.reference)).lost_focus();
                    ui.end_row();
                    if !categories.is_empty() {
                        name(ui, tr("Category"));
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
                    } else {
                        ui.label("");
                        ui.label("");
                    }
                    name(ui, tr("Price"));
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
                    if top_price > 0.0 {
                        for _ in 0..3 {
                            ui.label("");
                        }
                        ui.scope(|ui| {
                            ui.set_width(field[0]);
                            let (min, max) = (&mut dialog.min_price, &mut dialog.max_price);
                            search |= pickers::price_range(ui, min, max, top_price, &separator);
                        });
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    search |= ui
                        .checkbox(&mut dialog.criteria.without_barcode, tr("Only products without a barcode"))
                        .changed();
                    ui.add_space(12.0);
                    let used = dialog.more_in_use();
                    let mut label = format!("{}  {}", if dialog.more { "⏷" } else { "⏵" }, tr("More criteria"));
                    if used > 0 {
                        label = format!("{label} ({used})");
                    }
                    let toggle = Button::selectable(dialog.more, bold(&label, 15.0)).min_size(Vec2::new(0.0, 32.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(toggle).clicked() {
                            dialog.more = !dialog.more;
                        }
                    });
                });
                if dialog.more {
                    // Room left for the list, at least a few rows of it: past
                    // that, the other criteria scroll.
                    let left = room - (ui.cursor().top() - top) - 40.0 - 3.0 * 70.0;
                    egui::ScrollArea::vertical().id_salt("more-criteria").max_height(left.max(90.0)).show(ui, |ui| {
                        let (now, lost) = more_criteria(ui, dialog, fields, suppliers, width);
                        search |= now;
                        enter |= lost;
                    });
                }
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
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(count).color(MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                search |= order(ui, &mut dialog.criteria.order);
                            });
                        });
                        // Room for the rows, the window allowing.
                        let height = (room - (ui.cursor().top() - top)).max(70.0);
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
            let criteria = &mut dialog.criteria;
            // A brand or a supplier by its name: the very one, when the
            // dialog knows it.
            let known = |choices: &[Choice], typed: &str| {
                let typed = fold(typed.trim());
                choices.iter().find(|c| fold(&c.name) == typed).map(|c| c.id)
            };
            criteria.brand_id = known(brands.unwrap_or_default(), &criteria.brand);
            criteria.supplier_id = known(suppliers, &criteria.supplier);
            criteria.min_price = price(&dialog.min_price);
            criteria.max_price = price(&dialog.max_price);
            let now = Local::now();
            criteria.added = dialog.added.bounds(now);
            criteria.updated = dialog.updated.bounds(now);
            dialog.state = State::Searching;
            let job = Job::Search(criteria.clone());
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
        } else if close || (!popup && ctx.input(|i| i.key_pressed(Key::Escape))) {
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

/// The criteria past the first ones, those this Odoo has the fields for.
/// Gives whether to search at once, and whether a field let the keyboard go.
fn more_criteria(
    ui: &mut egui::Ui,
    dialog: &mut Search,
    fields: Fields,
    suppliers: &[Choice],
    width: f32,
) -> (bool, bool) {
    let (mut now, mut lost) = (false, false);
    Frame::new().fill(PAGE).corner_radius(8).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("more-criteria").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            for (label, period, id) in
                [(tr("Added"), &mut dialog.added, "added"), (tr("Updated"), &mut dialog.updated, "updated")]
            {
                name(ui, label);
                let (at_once, left) = pickers::period(ui, egui::Id::new(id), period);
                now |= at_once;
                lost |= left;
                ui.end_row();
            }
            let criteria = &mut dialog.criteria;
            if fields.stock {
                name(ui, tr("Stock"));
                let options = [
                    (Stock::Any, tr("Any")),
                    (Stock::Some, tr("In stock")),
                    (Stock::Out, tr("Out of stock")),
                    (Stock::Negative, tr("Negative")),
                ];
                now |= pickers::choices(ui, &mut criteria.stock, &options);
                ui.end_row();
            }
            let yes_no = [(None, tr("Any")), (Some(true), tr("Yes")), (Some(false), tr("No"))];
            if fields.pos {
                name(ui, tr("Sold at the till"));
                now |= pickers::choices(ui, &mut criteria.pos, &yes_no);
                ui.end_row();
            }
            if fields.website {
                name(ui, tr("On the website"));
                now |= pickers::choices(ui, &mut criteria.website, &yes_no);
                ui.end_row();
            }
            if !suppliers.is_empty() {
                name(ui, tr("Supplier"));
                let size = [(width - 220.0) / 2.0, 30.0];
                let id = egui::Id::new("supplier-field");
                let text = &mut criteria.supplier;
                let (left, picked) = suggest::field(ui, id, text, &mut dialog.suppliers, suppliers, size);
                lost |= left;
                now |= picked;
                ui.end_row();
            }
            name(ui, tr("Archived"));
            let options =
                [(Archived::No, tr("Not shown")), (Archived::Only, tr("Only them")), (Archived::Too, tr("Shown too"))];
            now |= pickers::choices(ui, &mut criteria.archived, &options);
            ui.end_row();
        });
    });
    (now, lost)
}

/// The order of the results. Gives whether it changed.
fn order(ui: &mut egui::Ui, order: &mut Order) -> bool {
    let label = |order: Order| match order {
        Order::Name => tr("By name"),
        Order::Newest => tr("Newest first"),
        Order::Updated => tr("Last updated first"),
        Order::Cheapest => tr("Cheapest first"),
        Order::Dearest => tr("Dearest first"),
    };
    let mut changed = false;
    egui::ComboBox::from_id_salt("order").selected_text(label(*order)).width(190.0).show_ui(ui, |ui| {
        for option in Order::ALL {
            changed |= ui.selectable_value(order, option, label(option)).clicked();
        }
    });
    changed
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
