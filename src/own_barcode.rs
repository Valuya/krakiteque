//! The barcodes Krakiteque makes for the shop's products. The prefix of the
//! settings picks their kind:
//!
//! - digits ("045"): a standard EAN-13 of GS1's in-company range (040–049):
//!   the prefix, a number, and the EAN check digit, `0450000001239`;
//! - letters ("SHOP"): the shop's own, read as Code 128: the prefix, a
//!   six-digit number, "X", and two digits that make the number plus them a
//!   multiple of 97, `SHOP000123X71`.

/// Prefixes of digits the shop may use: GS1 keeps 040–049 for use inside a
/// company, and Odoo's default nomenclature reads 041 (cashiers), 042
/// (customers), 043 and 044 (coupons) as something else.
const FREE: &[&str] = &["040", "045", "046", "047", "048", "049"];

#[derive(Debug, Clone, PartialEq)]
pub enum Scheme {
    Ean13(String),
    Letters(String),
}

/// What is wrong with a prefix, to say in the settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// No barcodes wanted.
    Empty,
    Characters,
    /// Digits outside 040, 045–049, or too many of them.
    Digits,
}

impl Refused {
    pub fn text(self) -> &'static str {
        match self {
            Refused::Empty => "No barcode prefix in the settings.",
            Refused::Characters => "The barcode prefix takes letters and digits only.",
            Refused::Digits => "A prefix of digits must start with 040 or 045 to 049, with 6 digits at most.",
        }
    }
}

impl Scheme {
    pub fn of(prefix: &str) -> Result<Scheme, Refused> {
        let prefix = prefix.trim().to_uppercase();
        if prefix.is_empty() {
            return Err(Refused::Empty);
        }
        if prefix.len() > 10 || !prefix.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(Refused::Characters);
        }
        if !prefix.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(Scheme::Letters(prefix));
        }
        // Room for a number of six digits at least.
        if prefix.len() > 6 || !FREE.iter().any(|free| prefix.starts_with(free)) {
            return Err(Refused::Digits);
        }
        Ok(Scheme::Ean13(prefix))
    }

    pub fn prefix(&self) -> &str {
        match self {
            Scheme::Ean13(prefix) | Scheme::Letters(prefix) => prefix,
        }
    }

    /// The barcode of number `n`; none past the last one.
    pub fn code(&self, n: u64) -> Option<String> {
        match self {
            Scheme::Ean13(prefix) => {
                let width = 12 - prefix.len();
                let data = format!("{prefix}{n:0width$}");
                (data.len() == 12).then(|| format!("{data}{}", ean_check(&data)))
            }
            Scheme::Letters(prefix) => (n < 1_000_000).then(|| format!("{prefix}{n:06}X{:02}", (97 - n % 97) % 97)),
        }
    }

    /// The number of a barcode of this scheme. Shop codes typed by hand
    /// with fewer digits ("SHOP0544X38") count too.
    pub fn number(&self, code: &str) -> Option<u64> {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let rest = code
            .get(..self.prefix().len())
            .filter(|p| p.eq_ignore_ascii_case(self.prefix()))
            .and(code.get(self.prefix().len()..))?;
        match self {
            Scheme::Ean13(_) => {
                let valid = code.len() == 13 && digits(code) && code[12..].parse() == Ok(ean_check(&code[..12]));
                valid.then(|| rest[..rest.len() - 1].parse().ok()).flatten()
            }
            Scheme::Letters(_) => {
                let (number, check) = rest.split_once('X')?;
                (digits(number) && digits(check) && check.len() == 2).then(|| number.parse().ok()).flatten()
            }
        }
    }
}

/// The EAN check digit of the twelve digits before it.
fn ean_check(data: &str) -> u32 {
    let sum: u32 = data.bytes().enumerate().map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 }).sum();
    (10 - sum % 10) % 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prefix_picks_the_kind() {
        assert_eq!(Scheme::of(" 045 "), Ok(Scheme::Ean13("045".into())));
        assert_eq!(Scheme::of("0451"), Ok(Scheme::Ean13("0451".into())));
        assert_eq!(Scheme::of("napo"), Ok(Scheme::Letters("NAPO".into())));
        assert_eq!(Scheme::of("A1"), Ok(Scheme::Letters("A1".into())));
        assert_eq!(Scheme::of(""), Err(Refused::Empty));
        assert_eq!(Scheme::of("NA-PO"), Err(Refused::Characters));
        // Odoo's cashiers, customers, coupons, weighed goods; real GTINs.
        for taken in ["041", "042", "043", "044", "21", "23", "2", "37", "4", "04"] {
            assert_eq!(Scheme::of(taken), Err(Refused::Digits), "{taken}");
        }
        assert_eq!(Scheme::of("0450000"), Err(Refused::Digits));
    }

    #[test]
    fn ean13_codes() {
        let scheme = Scheme::of("045").unwrap();
        let code = scheme.code(123).unwrap();
        assert_eq!(code, "0450000001239");
        assert!(crate::barcode::modules(&code).is_some_and(|m| m.len() == 95), "printed as an EAN-13");
        assert_eq!(scheme.number(&code), Some(123));
        assert_eq!(scheme.number("0450000001231"), None, "wrong check digit");
        assert_eq!(scheme.number("0460000001230"), None);
        assert_eq!(scheme.number("045000000123"), None);
        assert_eq!(scheme.code(999_999_999), Some("0459999999992".into()));
        assert_eq!(scheme.code(1_000_000_000), None);
        // A known EAN-13.
        assert_eq!(ean_check("400638133393"), 1);
    }

    #[test]
    fn letter_codes() {
        // As found in a shop's Odoo.
        let scheme = Scheme::of("NAPO").unwrap();
        assert_eq!(scheme.code(2).as_deref(), Some("NAPO000002X95"));
        assert_eq!(scheme.code(284).as_deref(), Some("NAPO000284X07"));
        assert_eq!(scheme.code(228).as_deref(), Some("NAPO000228X63"));
        assert_eq!(Scheme::of("KRAK").unwrap().code(97).as_deref(), Some("KRAK000097X00"));
        assert_eq!(scheme.number("NAPO000540X42"), Some(540));
        assert_eq!(scheme.number("NAPO0544X38"), Some(544));
        assert_eq!(scheme.number("NAPOPL1010"), None);
        assert_eq!(scheme.number("NAPO§1011"), None);
        assert_eq!(scheme.number("NAPO12X3"), None);
        assert_eq!(scheme.number("KRAK000002X95"), None);
        assert_eq!(Scheme::of("NA").unwrap().number("NAPO000002X95"), None);
    }
}
