//! Finding a product without its code: by words of its name, its brand, its
//! reference, its category, its price. A click on a product does what
//! scanning it would have done.

use eframe::egui::{
    self, Align, Button, Color32, CornerRadius, FontId, Frame, Key, Label, Layout, Margin, Modifiers, Popup,
    PopupCloseBehavior, RichText, Sense, Stroke, StrokeKind, TextEdit, UiBuilder, Vec2,
};

use super::PAGE;
use super::thumbnails::{Thumb, Thumbnails};
use super::{AMBER, AMBER_BG, App, CARD, Event, INK, Job, LINE, MUTED, NAVY, OLIVE, RED, TEAL, bold, card};
use crate::i18n::tr;
use crate::odoo::{Brand, Client, Criteria, Found, Product};

/// Products listed at most: past that, more words narrow the list.
pub const RESULTS: usize = 40;

/// Brands suggested at most under the brand field.
const SUGGESTIONS: usize = 8;

/// What the dialog's criteria choose from, read once.
pub struct Lists {
    pub categories: Vec<(i64, String)>,
    /// The brands in use; `None` where products have no brand.
    pub brands: Option<Vec<Brand>>,
}

/// Reads the lists (the worker's side).
pub(super) fn lists(client: &mut Client) -> Result<Lists, String> {
    let categories = client.categories().map_err(|e| format!("{e:#}"))?;
    // Without the brands, the brand field still searches by name.
    let brands = client.brands().unwrap_or_else(|_| client.brand_field().map(|_| Vec::new()));
    Ok(Lists { categories, brands })
}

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
    /// Brands are suggested under the brand field.
    suggest: bool,
    /// The suggestion the arrow keys are on.
    highlight: Option<usize>,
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
            suggest: false,
            highlight: None,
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
            dialog.criteria.brand = typed;
            dialog.suggest = true;
            dialog.focus = false;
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
        let (categories, brands) = match &self.categories {
            Some(lists) => (lists.categories.as_slice(), lists.brands.as_deref()),
            None => (&[][..], None),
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
                    if let Some(brands) = brands {
                        ui.label(RichText::new(tr("Brand")).color(MUTED));
                        let (lost, picked) = brand_field(ui, dialog, brands, field);
                        enter |= lost;
                        search |= picked;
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
            // A brand by its name: the very one, when the dialog knows it.
            let typed = fold(dialog.criteria.brand.trim());
            dialog.criteria.brand_id = brands.unwrap_or_default().iter().find(|b| fold(&b.name) == typed).map(|b| b.id);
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

/// The brand field, suggesting the brands that match what is typed. Gives
/// whether it lost the keyboard (Enter searches), and whether a brand was
/// picked (it searches at once).
fn brand_field(ui: &mut egui::Ui, dialog: &mut Search, brands: &[Brand], size: [f32; 2]) -> (bool, bool) {
    let id = egui::Id::new("brand-field");
    let suggestions = suggestions(brands, &dialog.criteria.brand);
    let shown = dialog.suggest && !suggestions.is_empty();
    let mut picked = None;
    // Escape closes the list, not the dialog.
    if shown && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        dialog.suggest = false;
    }
    // The keys that move through the list, taken before the field sees them.
    if shown && ui.memory(|m| m.has_focus(id)) {
        let (down, up) = ui.input_mut(|i| {
            (i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::ArrowUp))
        });
        let last = suggestions.len() - 1;
        if down {
            dialog.highlight = Some(dialog.highlight.map_or(0, |i| (i + 1).min(last)));
        }
        if up {
            dialog.highlight = dialog.highlight.and_then(|i| i.checked_sub(1));
        }
    }
    let response =
        ui.add_sized(size, TextEdit::singleline(&mut dialog.criteria.brand).id(id).hint_text(tr("Type, then pick")));
    if response.changed() {
        dialog.suggest = true;
        dialog.highlight = None;
    }
    // Those of the text as it is now.
    let suggestions = self::suggestions(brands, &dialog.criteria.brand);
    let lost = response.lost_focus();
    if lost {
        let (enter, tab) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Tab)));
        if enter {
            picked = dialog.highlight.filter(|_| shown);
        }
        // Left with the keyboard. Left with a click: the list takes it, or
        // closes, clicked outside.
        if enter || tab {
            dialog.suggest = false;
        }
    }
    let mut open = dialog.suggest && !suggestions.is_empty();
    let list = Popup::from_response(&response)
        .id(id.with("suggestions"))
        .open_bool(&mut open)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(size[0])
        .show(|ui| {
            ui.set_min_width(size[0] - 12.0);
            for (i, brand) in suggestions.iter().enumerate() {
                let text = RichText::new(&brand.name).size(16.0);
                let button = Button::selectable(dialog.highlight == Some(i), text)
                    .min_size(Vec2::new(ui.available_width(), 32.0));
                if ui.add(button).clicked() {
                    picked = Some(i);
                }
            }
        });
    // Above the dialog, whichever was clicked last.
    if let Some(list) = list
        && list.response.layer_id.order == ui.layer_id().order
    {
        ui.ctx().set_sublayer(ui.layer_id(), list.response.layer_id);
    }
    dialog.suggest &= open;
    let picked = picked.map(|i| suggestions[i]);
    if let Some(brand) = picked {
        dialog.criteria.brand = brand.name.clone();
        dialog.suggest = false;
        dialog.highlight = None;
    }
    (lost, picked.is_some())
}

/// The brands matching `typed`, without case or accents: those it starts,
/// then those with a word it starts, then those holding it; the most used
/// first in each. None for the very brand typed.
fn suggestions<'a>(brands: &'a [Brand], typed: &str) -> Vec<&'a Brand> {
    let typed = fold(typed.trim());
    if typed.is_empty() {
        return Vec::new();
    }
    let rank = |name: &str| {
        let name = fold(name);
        if name == typed {
            Some(0)
        } else if name.starts_with(&typed) {
            Some(1)
        } else if name.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(&typed)) {
            Some(2)
        } else {
            name.contains(&typed).then_some(3)
        }
    };
    let mut found: Vec<_> = brands.iter().filter_map(|brand| Some((rank(&brand.name)?, brand))).collect();
    // Stable: the most used first within a rank, as the brands come.
    found.sort_by_key(|(rank, _)| *rank);
    if found.len() == 1 && found[0].0 == 0 {
        return Vec::new();
    }
    found.into_iter().take(SUGGESTIONS).map(|(_, brand)| brand).collect()
}

/// `text` without case or accents, to compare names as people type them.
fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => folded.push('a'),
            'ç' | 'ć' | 'č' => folded.push('c'),
            'ď' | 'đ' => folded.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => folded.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => folded.push('i'),
            'ł' | 'ľ' => folded.push('l'),
            'ñ' | 'ń' | 'ň' => folded.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => folded.push('o'),
            'ř' => folded.push('r'),
            'ś' | 'š' | 'ş' => folded.push('s'),
            'ť' | 'ţ' => folded.push('t'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => folded.push('u'),
            'ý' | 'ÿ' => folded.push('y'),
            'ź' | 'ż' | 'ž' => folded.push('z'),
            'æ' => folded += "ae",
            'œ' => folded += "oe",
            'ß' => folded += "ss",
            c => folded.push(c),
        }
    }
    folded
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

    #[test]
    fn brand_suggestions() {
        let brand = |id, name: &str| Brand { id, name: name.into(), products: 1 };
        // As Odoo gives them: the most used first.
        let brands = [
            brand(1, "Petit Bateau"),
            brand(2, "Bazou"),
            brand(3, "Les Déglingos"),
            brand(4, "Deglingos Mini"),
            brand(5, "Little Dutch"),
        ];
        let names = |typed| suggestions(&brands, typed).iter().map(|b| b.id).collect::<Vec<_>>();
        // Without case or accents; the names it starts first.
        assert_eq!(names("DÉGL"), [4, 3]);
        // Then a word it starts, then anywhere.
        assert_eq!(names("ba"), [2, 1]);
        assert_eq!(names("tch"), [5]);
        assert_eq!(names("  "), Vec::<i64>::new());
        assert_eq!(names("zz"), Vec::<i64>::new());
        // Nothing left to suggest once the very brand is typed.
        assert_eq!(names("bazou"), Vec::<i64>::new());
        assert_eq!(fold("Œuvre Ça Straße"), "oeuvre ca strasse");
    }

    /// The brand field in a window of its own, fed `events`; gives what it
    /// answered.
    struct Field {
        ctx: egui::Context,
        dialog: Search,
        brands: Vec<Brand>,
    }

    impl Field {
        fn new() -> Field {
            let brand = |id, name: &str| Brand { id, name: name.into(), products: 1 };
            let brands = vec![brand(1, "Les Déglingos"), brand(2, "Deglingos Mini"), brand(3, "Bazou")];
            let dialog = Search {
                criteria: Criteria::default(),
                min_price: String::new(),
                max_price: String::new(),
                code: None,
                intro: None,
                state: State::Idle,
                focus: false,
                suggest: false,
                highlight: None,
            };
            let field = Field { ctx: egui::Context::default(), dialog, brands };
            field.ctx.memory_mut(|m| m.request_focus(egui::Id::new("brand-field")));
            field
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> (bool, bool) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(600.0, 400.0))),
                events,
                ..Default::default()
            };
            let mut answer = (false, false);
            let mut output = self.ctx.run_ui(input, |ui| {
                answer = brand_field(ui, &mut self.dialog, &self.brands, [200.0, 30.0]);
            });
            // No screen to draw on.
            output.textures_delta.clear();
            answer
        }

        /// The suggestions' list, where it is.
        fn list(&self) -> Option<egui::Rect> {
            self.ctx.memory(|m| m.area_rect(egui::Id::new("brand-field").with("suggestions")))
        }
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    #[test]
    fn picking_a_brand_with_the_keyboard() {
        let mut field = Field::new();
        field.frame(vec![]);
        field.frame(vec![egui::Event::Text("DÉG".into())]);
        assert!(field.dialog.suggest);
        field.frame(vec![key(Key::ArrowDown)]);
        field.frame(vec![key(Key::ArrowDown)]);
        assert_eq!(field.dialog.highlight, Some(1));
        // Enter: that brand, and the search.
        assert_eq!(field.frame(vec![key(Key::Enter)]), (true, true));
        assert_eq!(field.dialog.criteria.brand, "Les Déglingos");
        assert!(!field.dialog.suggest);
    }

    #[test]
    fn picking_a_brand_with_a_click() {
        let mut field = Field::new();
        field.frame(vec![]);
        field.frame(vec![egui::Event::Text("ba".into())]);
        field.frame(vec![]);
        let at = field.list().expect("the suggestions are shown").left_top() + Vec2::new(30.0, 20.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        field.frame(vec![egui::Event::PointerMoved(at)]);
        // Pressed: the field lets the keyboard go, the list stays.
        field.frame(vec![button(true)]);
        assert!(field.list().is_some() && field.dialog.suggest);
        let (_, picked) = field.frame(vec![button(false)]);
        assert!(picked);
        assert_eq!(field.dialog.criteria.brand, "Bazou");
    }

    #[test]
    fn escape_closes_the_suggestions_only() {
        let mut field = Field::new();
        field.frame(vec![]);
        field.frame(vec![egui::Event::Text("de".into())]);
        field.frame(vec![key(Key::Escape)]);
        assert!(!field.dialog.suggest);
        // The dialog does not see it: it stays open.
        assert!(!field.ctx.input(|i| i.key_pressed(Key::Escape)));
        assert_eq!(field.dialog.criteria.brand, "de");
    }
}
