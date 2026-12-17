//! A text field suggesting names as they are typed: brands, suppliers.

use eframe::egui::{self, Button, Id, Key, Modifiers, Popup, PopupCloseBehavior, RichText, TextEdit, Vec2};

use crate::i18n::tr;
use crate::odoo::Choice;

/// Names suggested at most under the field.
const SUGGESTIONS: usize = 8;

/// The list under a field.
#[derive(Debug, Default)]
pub struct Suggest {
    /// The list is shown.
    pub suggest: bool,
    /// The suggestion the arrow keys are on.
    pub highlight: Option<usize>,
}

/// A field suggesting the `choices` that match what is typed (a brand, a
/// supplier). Gives whether it lost the keyboard (Enter searches), and
/// whether a choice was picked (it searches at once).
pub fn field(
    ui: &mut egui::Ui,
    id: Id,
    text: &mut String,
    dialog: &mut Suggest,
    choices: &[Choice],
    size: [f32; 2],
) -> (bool, bool) {
    let suggestions = suggestions(choices, text);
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
    let response = ui.add_sized(size, TextEdit::singleline(text).id(id).hint_text(tr("Type, then pick")));
    if response.changed() {
        dialog.suggest = true;
        dialog.highlight = None;
    }
    // Those of the text as it is now.
    let suggestions = self::suggestions(choices, text);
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
            for (i, choice) in suggestions.iter().enumerate() {
                let text = RichText::new(&choice.name).size(16.0);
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
    if let Some(choice) = picked {
        *text = choice.name.clone();
        dialog.suggest = false;
        dialog.highlight = None;
    }
    (lost, picked.is_some())
}

/// The choices matching `typed`, without case or accents: those it starts,
/// then those with a word it starts, then those holding it; the most used
/// first in each. None for the very one typed.
fn suggestions<'a>(choices: &'a [Choice], typed: &str) -> Vec<&'a Choice> {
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
    let mut found: Vec<_> = choices.iter().filter_map(|choice| Some((rank(&choice.name)?, choice))).collect();
    // Stable: the most used first within a rank, as the choices come.
    found.sort_by_key(|(rank, _)| *rank);
    if found.len() == 1 && found[0].0 == 0 {
        return Vec::new();
    }
    found.into_iter().take(SUGGESTIONS).map(|(_, choice)| choice).collect()
}

/// `text` without case or accents, to compare names as people type them.
pub fn fold(text: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_suggestions() {
        let brand = |id, name: &str| Choice { id, name: name.into(), products: 1 };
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
        text: String,
        dialog: Suggest,
        choices: Vec<Choice>,
    }

    impl Field {
        fn new() -> Field {
            let brand = |id, name: &str| Choice { id, name: name.into(), products: 1 };
            let choices = vec![brand(1, "Les Déglingos"), brand(2, "Deglingos Mini"), brand(3, "Bazou")];
            let field =
                Field { ctx: egui::Context::default(), text: String::new(), dialog: Suggest::default(), choices };
            field.ctx.memory_mut(|m| m.request_focus(id()));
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
                answer = field(ui, id(), &mut self.text, &mut self.dialog, &self.choices, [200.0, 30.0]);
            });
            // No screen to draw on.
            output.textures_delta.clear();
            answer
        }

        /// The suggestions' list, where it is.
        fn list(&self) -> Option<egui::Rect> {
            self.ctx.memory(|m| m.area_rect(id().with("suggestions")))
        }
    }

    fn id() -> Id {
        Id::new("brand-field")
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
        assert_eq!(field.text, "Les Déglingos");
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
        assert_eq!(field.text, "Bazou");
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
        assert_eq!(field.text, "de");
    }
}
