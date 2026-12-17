//! The search dialog's pickers: a price range on one slider, periods with
//! quick buttons and calendars, and rows of choices.

use chrono::{DateTime, Datelike, Days, Local, Months, NaiveDate, TimeDelta, TimeZone, Utc};
use eframe::egui::{
    self, Align2, Button, Color32, CornerRadius, FontId, Id, Popup, PopupCloseBehavior, RichText, Sense, Stroke,
    TextEdit, Vec2,
};

use super::super::{LINE, MUTED, NAVY, RED, TEAL, bold};
use crate::i18n::tr;

/// A row of buttons, one of them chosen. Gives whether the choice changed.
pub fn choices<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (option, label) in options {
            let button =
                Button::selectable(*value == *option, RichText::new(*label).size(15.0)).min_size(Vec2::new(0.0, 30.0));
            if ui.add(button).clicked() && *value != *option {
                *value = *option;
                changed = true;
            }
        }
    });
    changed
}

/// A price as typed: "12,50", "8 €".
pub fn price(text: &str) -> Option<f64> {
    text.trim().trim_end_matches('€').trim().replace(',', ".").parse().ok().filter(|p: &f64| *p >= 0.0)
}

/// The slider's end: `top` rounded up to a round price.
pub fn slider_top(top: f64) -> f64 {
    if top <= 0.0 {
        return 0.0;
    }
    let step = 10f64.powf(top.log10().floor()) / 2.0;
    let step = step.max(1.0);
    (top / step).ceil() * step
}

/// Prices are cheap more often than dear: more room for the low ones.
fn to_slider(price: f64, top: f64) -> f32 {
    (price / top).clamp(0.0, 1.0).sqrt() as f32
}

fn from_slider(t: f32, top: f64) -> f64 {
    let price = top * f64::from(t.clamp(0.0, 1.0)).powi(2);
    let step = if price < 20.0 {
        0.5
    } else if price < 100.0 {
        1.0
    } else if price < 500.0 {
        5.0
    } else {
        10.0
    };
    ((price / step).round() * step).min(top)
}

/// A price to put back in a field: "12", "12,5".
fn typed(price: f64, separator: &str) -> String {
    let text = format!("{price:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', separator)
}

/// The price range on one slider with two handles, `top` at its end, in
/// step with the two fields: it shows what they hold, and fills them when a
/// handle moves (an end left empty: no limit). Gives whether a handle was
/// let go (it searches then).
pub fn price_range(ui: &mut egui::Ui, min: &mut String, max: &mut String, top: f64, separator: &str) -> bool {
    let size = Vec2::new(ui.available_width().max(120.0), 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let track = rect.shrink2(Vec2::new(12.0, 0.0));
    let x = |t: f32| track.left() + t * track.width();
    let mut low = to_slider(price(min).unwrap_or(0.0), top);
    let mut high = to_slider(price(max).unwrap_or(top), top);
    if low > high {
        std::mem::swap(&mut low, &mut high);
    }
    let held = response.id.with("handle");
    // Once a drag (or a click) is under way: a press alone moves nothing.
    if let Some(pointer) = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked()) {
        let t = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        // The handle nearer the pointer, kept while dragging.
        if response.drag_started() || response.clicked() {
            let high_one = (t - high).abs() < (t - low).abs() || (high == low && t > high);
            ui.data_mut(|d| d.insert_temp(held, high_one));
        }
        let price = from_slider(t, top);
        if ui.data(|d| d.get_temp(held).unwrap_or(false)) {
            let price = price.max(price_or(min, 0.0));
            *max = if price >= top { String::new() } else { typed(price, separator) };
            high = to_slider(price, top);
        } else {
            let price = price.min(price_or(max, top));
            *min = if price <= 0.0 { String::new() } else { typed(price, separator) };
            low = to_slider(price, top);
        }
    }
    let painter = ui.painter();
    let y = rect.center().y - 4.0;
    let line = |from: f32, to: f32| egui::Rect::from_min_max(egui::pos2(x(from), y - 3.0), egui::pos2(x(to), y + 3.0));
    painter.rect_filled(line(0.0, 1.0), CornerRadius::same(3), LINE);
    painter.rect_filled(line(low, high), CornerRadius::same(3), TEAL);
    for t in [low, high] {
        painter.circle(egui::pos2(x(t), y), 10.0, Color32::WHITE, Stroke::new(2.5, TEAL));
    }
    let font = FontId::proportional(12.0);
    let bottom = rect.bottom() + 2.0;
    painter.text(egui::pos2(track.left(), bottom), Align2::LEFT_BOTTOM, "0 €", font.clone(), MUTED);
    painter.text(
        egui::pos2(track.right(), bottom),
        Align2::RIGHT_BOTTOM,
        format!("{} €", typed(top, separator)),
        font,
        MUTED,
    );
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    response.drag_stopped() || response.clicked()
}

fn price_or(text: &str, default: f64) -> f64 {
    price(text).unwrap_or(default)
}

/// A period: the last days, or from one date to another.
#[derive(Debug, Default, Clone)]
pub struct Period {
    pub days: Option<u32>,
    /// The dates as typed.
    pub from: String,
    pub to: String,
}

/// The quick choices, in days.
pub const QUICK_DAYS: [u32; 5] = [1, 3, 7, 31, 365];

impl Period {
    pub fn is_set(&self) -> bool {
        self.days.is_some() || !self.from.trim().is_empty() || !self.to.trim().is_empty()
    }

    /// Odoo's bounds: from, and before, in UTC; `now`: the local time.
    pub fn bounds(&self, now: DateTime<Local>) -> (Option<String>, Option<String>) {
        let odoo = |time: DateTime<Utc>| time.format("%Y-%m-%d %H:%M:%S").to_string();
        if let Some(days) = self.days {
            // N times 24 hours, whatever the clocks did meanwhile.
            return (Some(odoo(now.to_utc() - TimeDelta::days(days.into()))), None);
        }
        let today = now.date_naive();
        // A day's start: midnight, or the first hour after it where clocks
        // skip midnight.
        let midnight = |day: NaiveDate| {
            (0..3)
                .find_map(|hour| Local.from_local_datetime(&day.and_hms_opt(hour, 0, 0)?).earliest())
                .map(|t| odoo(t.to_utc()))
        };
        let from = date(&self.from, today).and_then(midnight);
        // Up to the end of that day.
        let to = date(&self.to, today).and_then(|day| day.succ_opt()).and_then(midnight);
        (from, to)
    }
}

/// A date as typed: "17/12/2026", "17-12-26", "17.12", "2026-12-17".
pub fn date(text: &str, today: NaiveDate) -> Option<NaiveDate> {
    let parts: Vec<&str> = text.split(['/', '-', '.', ' ']).filter(|p| !p.is_empty()).collect();
    let numbers: Vec<u32> = parts.iter().map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match (numbers.as_slice(), parts.first().map(|p| p.len())) {
        ([year, month, day], Some(4)) => NaiveDate::from_ymd_opt(*year as i32, *month, *day),
        ([day, month, year], _) => {
            let year = if *year < 100 { 2000 + *year } else { *year };
            NaiveDate::from_ymd_opt(year as i32, *month, *day)
        }
        ([day, month], _) => NaiveDate::from_ymd_opt(today.year(), *month, *day),
        _ => None,
    }
}

fn shown(day: NaiveDate) -> String {
    day.format("%d/%m/%Y").to_string()
}

/// A period's row: the quick buttons, then from and to, typed or picked in
/// a calendar. Gives whether to search at once (a button, a day picked),
/// and whether a field let the keyboard go (Enter searches).
pub fn period(ui: &mut egui::Ui, id: Id, period: &mut Period) -> (bool, bool) {
    let (mut now, mut lost) = (false, false);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for days in QUICK_DAYS {
                let label = RichText::new(format!("{days} {}", tr("d"))).size(15.0);
                let button = Button::selectable(period.days == Some(days), label).min_size(Vec2::new(40.0, 30.0));
                if ui.add(button).on_hover_text(format!("{} {days} {}", tr("The last"), tr("days"))).clicked() {
                    period.days = if period.days == Some(days) { None } else { Some(days) };
                    period.from.clear();
                    period.to.clear();
                    now = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let today = Local::now().date_naive();
            for (label, text, salt) in [(tr("since"), &mut period.from, "from"), (tr("until"), &mut period.to, "to")] {
                ui.label(RichText::new(label).color(MUTED));
                let wrong = !text.trim().is_empty() && date(text, today).is_none();
                let field = TextEdit::singleline(text)
                    .hint_text(tr("dd/mm/yyyy"))
                    .text_color_opt(wrong.then_some(RED))
                    .desired_width(88.0);
                let response = ui.add_sized([88.0, 30.0], field);
                if response.changed() {
                    period.days = None;
                }
                lost |= response.lost_focus();
                if calendar(ui, id.with(salt), text, today) {
                    period.days = None;
                    now = true;
                }
            }
        });
    });
    (now, lost)
}

/// A calendar button, its month shown below it; a click on a day writes it
/// in `text`. Gives whether a day was picked.
fn calendar(ui: &mut egui::Ui, id: Id, text: &mut String, today: NaiveDate) -> bool {
    let button = ui.add(Button::new(RichText::new("📅").size(16.0)).min_size(Vec2::new(30.0, 30.0)));
    let button = button.on_hover_text(tr("Pick in a calendar"));
    let month_id = id.with("month");
    let chosen = date(text, today);
    // The month of the date in the field, else this one.
    let first = |day: NaiveDate| day.with_day(1).unwrap_or(day);
    if button.clicked() {
        ui.data_mut(|d| d.insert_temp(month_id, first(chosen.unwrap_or(today))));
    }
    let mut picked = None;
    let popup = Popup::from_toggle_button_response(&button)
        .id(id)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut month: NaiveDate = ui.data(|d| d.get_temp(month_id)).unwrap_or(first(chosen.unwrap_or(today)));
            ui.horizontal(|ui| {
                if ui.add(Button::new("◀").min_size(Vec2::new(32.0, 28.0))).clicked() {
                    month = month.checked_sub_months(Months::new(1)).unwrap_or(month);
                }
                let title = format!("{} {}", tr(MONTHS[month.month0() as usize]), month.year());
                ui.add_sized([7.0 * 36.0 - 2.0 * 40.0, 28.0], egui::Label::new(bold(&title, 16.0).color(NAVY)));
                if ui.add(Button::new("▶").min_size(Vec2::new(32.0, 28.0))).clicked() {
                    month = month.checked_add_months(Months::new(1)).unwrap_or(month);
                }
            });
            ui.data_mut(|d| d.insert_temp(month_id, month));
            egui::Grid::new(id.with("days")).spacing([2.0, 2.0]).show(ui, |ui| {
                for name in WEEKDAYS {
                    ui.add_sized([34.0, 20.0], egui::Label::new(RichText::new(tr(name)).color(MUTED).size(13.0)));
                }
                ui.end_row();
                // From the Monday of the month's first week, six weeks.
                let start = month - Days::new(month.weekday().num_days_from_monday().into());
                for week in 0..6 {
                    for weekday in 0..7 {
                        let day = start + Days::new(week * 7 + weekday);
                        let mut label = RichText::new(day.day().to_string()).size(15.0);
                        if day == today {
                            label = label.strong().color(TEAL);
                        } else if day.month() != month.month() {
                            label = label.color(MUTED);
                        }
                        let button = Button::selectable(chosen == Some(day), label).min_size(Vec2::new(34.0, 30.0));
                        if ui.add(button).clicked() {
                            picked = Some(day);
                        }
                    }
                    ui.end_row();
                }
            });
        });
    // Above the dialog, whichever was clicked last.
    if let Some(popup) = popup
        && popup.response.layer_id.order == ui.layer_id().order
    {
        ui.ctx().set_sublayer(ui.layer_id(), popup.response.layer_id);
    }
    if let Some(day) = picked {
        *text = shown(day);
        Popup::close_id(ui.ctx(), id);
    }
    picked.is_some()
}

const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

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
        assert_eq!(typed(12.5, ","), "12,5");
        assert_eq!(typed(40.0, ","), "40");
    }

    #[test]
    fn slider_prices() {
        assert_eq!(slider_top(42.0), 45.0);
        assert_eq!(slider_top(249.0), 250.0);
        assert_eq!(slider_top(1234.0), 1500.0);
        assert_eq!(slider_top(7.3), 8.0);
        assert_eq!(slider_top(0.0), 0.0);
        // Round prices, more room for the cheap ones.
        assert_eq!(from_slider(0.0, 250.0), 0.0);
        assert_eq!(from_slider(1.0, 250.0), 250.0);
        assert_eq!(from_slider(0.5, 250.0), 63.0);
        assert_eq!(from_slider(0.2, 250.0), 10.0);
        assert!((to_slider(62.5, 250.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn dragging_a_handle_fills_its_field() {
        let ctx = egui::Context::default();
        let (mut min, mut max) = ("5".to_string(), String::new());
        let frame = |events: Vec<egui::Event>, min: &mut String, max: &mut String| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(224.0, 100.0))),
                events,
                ..Default::default()
            };
            let mut stopped = false;
            let mut output = ctx.run_ui(input, |ui| stopped = price_range(ui, min, max, 100.0, ","));
            output.textures_delta.clear();
            stopped
        };
        let button = |x: f32, pressed| egui::Event::PointerButton {
            pos: egui::pos2(x, 13.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // The track runs from 12 to 212: the right handle, at 100, taken to
        // the middle (25: a quarter of the top).
        let (right, middle) = (204.0, 112.0);
        frame(vec![], &mut min, &mut max);
        frame(vec![egui::Event::PointerMoved(egui::pos2(right, 13.0)), button(right, true)], &mut min, &mut max);
        for x in [right - 20.0, right - 60.0, middle] {
            frame(vec![egui::Event::PointerMoved(egui::pos2(x, 13.0))], &mut min, &mut max);
        }
        assert!(frame(vec![button(middle, false)], &mut min, &mut max), "let go: it searches");
        assert_eq!((min.as_str(), max.as_str()), ("5", "25"));
    }

    #[test]
    fn calendar_names_are_translated() {
        for name in WEEKDAYS.iter().chain(&MONTHS) {
            assert!(crate::i18n::is_translated(name), "{name}");
        }
    }

    #[test]
    fn typed_dates() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
        assert_eq!(date("3/2/2026", today), day(2026, 2, 3));
        assert_eq!(date("03-02-26", today), day(2026, 2, 3));
        assert_eq!(date("3.2", today), day(2026, 2, 3));
        assert_eq!(date("2026-02-03", today), day(2026, 2, 3));
        assert_eq!(date("31/2/2026", today), None);
        assert_eq!(date("demain", today), None);
        assert_eq!(date("", today), None);
    }

    #[test]
    fn periods() {
        // Brussels, in winter: UTC+1.
        let now = Local.with_ymd_and_hms(2026, 12, 17, 15, 30, 0).unwrap();
        let utc = |text: &str| {
            let local = chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap();
            Local.from_local_datetime(&local).unwrap().to_utc().format("%Y-%m-%d %H:%M:%S").to_string()
        };
        let week = Period { days: Some(7), ..Period::default() };
        assert_eq!(week.bounds(now), (Some(utc("2026-12-10 15:30:00")), None));
        // Over a change of the clocks: still 24 hours, never no bound (02:30
        // on 29 March 2026 does not exist in Brussels).
        let day = Period { days: Some(1), ..Period::default() };
        let spring = Utc.with_ymd_and_hms(2026, 3, 30, 0, 30, 0).unwrap().with_timezone(&Local);
        assert_eq!(day.bounds(spring), (Some("2026-03-29 00:30:00".into()), None));
        let range = Period { from: "1/12".into(), to: "2/12/2026".into(), ..Period::default() };
        assert_eq!(range.bounds(now), (Some(utc("2026-12-01 00:00:00")), Some(utc("2026-12-03 00:00:00"))));
        let open = Period { to: "2/12".into(), ..Period::default() };
        assert_eq!(open.bounds(now), (None, Some(utc("2026-12-03 00:00:00"))));
        assert!(!Period::default().is_set());
    }
}
