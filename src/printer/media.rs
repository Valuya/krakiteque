//! Finding, among a driver's paper sizes, the one that is the label.

/// Sizes within this many millimetres are the same label.
const TOLERANCE_MM: f32 = 1.5;

/// Whether a paper of `paper_mm` is a label of `label_mm`, either way round.
pub fn same_size(paper_mm: (f32, f32), label_mm: (f32, f32)) -> bool {
    let close = |a: f32, b: f32| (a - b).abs() <= TOLERANCE_MM;
    (close(paper_mm.0, label_mm.0) && close(paper_mm.1, label_mm.1))
        || (close(paper_mm.0, label_mm.1) && close(paper_mm.1, label_mm.0))
}

#[cfg_attr(windows, allow(dead_code))]
/// Size in millimetres of a CUPS page size name: `w162h90` (points, how label
/// drivers name them, possibly followed by a suffix) or `57x32mm`.
pub fn cups_size(name: &str) -> Option<(f32, f32)> {
    if let Some(rest) = name.strip_prefix('w') {
        let (width, rest) = number(rest)?;
        let (height, _) = number(rest.strip_prefix('h')?)?;
        return Some((width * 25.4 / 72.0, height * 25.4 / 72.0));
    }
    let (width, rest) = number(name)?;
    let (height, rest) = number(rest.strip_prefix('x')?)?;
    rest.starts_with("mm").then_some((width, height))
}

/// A leading decimal number and what follows it.
#[cfg_attr(windows, allow(dead_code))]
fn number(text: &str) -> Option<(f32, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dymo_11354_is_57_by_32() {
        let size = cups_size("w162h90").unwrap();
        assert!(same_size(size, (57.0, 32.0)));
        assert!(same_size((size.1, size.0), (57.0, 32.0)));
        assert!(same_size(cups_size("w162h90.Fullbleed").unwrap(), (57.0, 32.0)));
    }

    #[test]
    fn other_labels_are_not() {
        assert!(!same_size(cups_size("w162h225").unwrap(), (57.0, 32.0)));
        assert!(!same_size(cups_size("w81h252").unwrap(), (57.0, 32.0)));
        assert!(cups_size("A4").is_none());
        assert!(cups_size("Letter").is_none());
    }

    #[test]
    fn metric_names() {
        assert_eq!(cups_size("57x32mm"), Some((57.0, 32.0)));
        assert!(cups_size("4x6").is_none());
    }
}
