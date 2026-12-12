//! Barcode modules (true = black bar), with the same symbology guess as Odoo's
//! label reports ("auto"): EAN-13 / EAN-8 when the check digit is right,
//! Code 128 for everything else.

use barcoders::sym::code128::Code128;
use barcoders::sym::ean8::EAN8;
use barcoders::sym::ean13::EAN13;

/// Bars of `code`, one entry per module, or `None` when it cannot be encoded
/// (characters outside printable ASCII).
pub fn modules(code: &str) -> Option<Vec<bool>> {
    let digits = code.chars().all(|c| c.is_ascii_digit());
    let encoded = match code.len() {
        13 if digits => EAN13::new(code).ok().map(|b| b.encode()),
        8 if digits => EAN8::new(code).ok().map(|b| b.encode()),
        _ => None,
    };
    let encoded = match encoded {
        Some(e) => e,
        None => code128(code)?,
    };
    Some(encoded.into_iter().map(|m| m == 1).collect())
}

fn code128(code: &str) -> Option<Vec<u8>> {
    if code.is_empty() || !code.chars().all(|c| (' '..='~').contains(&c)) {
        return None;
    }
    // Character set C packs two digits per symbol: half the width for numeric
    // codes of even length. Set B covers the rest of printable ASCII.
    let digits = code.chars().all(|c| c.is_ascii_digit());
    let set = if digits && code.len().is_multiple_of(2) { '\u{0106}' } else { '\u{0181}' };
    Code128::new(format!("{set}{code}")).ok().map(|b| b.encode())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ean13_is_95_modules() {
        assert_eq!(modules("5412345678908").unwrap().len(), 95);
    }

    #[test]
    fn ean8_is_67_modules() {
        assert_eq!(modules("96385074").unwrap().len(), 67);
    }

    #[test]
    fn bad_check_digit_falls_back_to_code128() {
        let bars = modules("5412345678901").unwrap();
        assert_ne!(bars.len(), 95);
        // Start C + 6 pairs + odd digit is not possible in set C: set B, 13
        // symbols + start + checksum (11 modules each) + stop (13).
        assert_eq!(bars.len(), 15 * 11 + 13);
    }

    #[test]
    fn even_numeric_code_uses_the_compact_set() {
        // start + 3 pairs + checksum, then the stop pattern.
        assert_eq!(modules("123456").unwrap().len(), 5 * 11 + 13);
    }

    #[test]
    fn text_codes_are_encoded() {
        assert!(modules("NAPO-0042").is_some());
    }

    #[test]
    fn non_ascii_is_refused() {
        assert!(modules("étiquette").is_none());
        assert!(modules("").is_none());
    }
}
