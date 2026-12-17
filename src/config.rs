//! Settings, kept in a TOML file in the user's configuration directory.

use std::path::PathBuf;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::own_barcode::{Refused, Scheme};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Name of the label printer, as the system lists it. Empty: the system's
    /// default printer.
    pub printer: String,
    /// Labels printed per scan.
    pub copies: u32,
    /// Print as soon as a product is scanned. Off: the label is shown first,
    /// and printed with the Print button or Enter.
    pub auto_print: bool,
    pub odoo: OdooConfig,
    pub label: LabelConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OdooConfig {
    /// Base address, e.g. `https://www.example.com`.
    pub url: String,
    /// Database name. Only needed when the server hosts several.
    pub database: String,
    /// API key of the Odoo user (Preferences → Account security).
    pub api_key: String,
    /// Language of the product names, e.g. `fr_BE`. Empty: the user's own.
    pub lang: String,
    /// Start of the barcodes Krakiteque makes for the shop's products:
    /// digits for standard EAN-13 codes ("045"), letters for the shop's own
    /// ("SHOP"); see `own_barcode`. Empty: it makes none.
    pub barcode_prefix: String,
}

impl Default for OdooConfig {
    fn default() -> Self {
        OdooConfig {
            url: String::new(),
            database: String::new(),
            api_key: String::new(),
            lang: String::new(),
            // Standard EAN-13 codes of GS1's in-company range, one that
            // Odoo's default nomenclature leaves free.
            barcode_prefix: "045".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LabelConfig {
    pub width_mm: f32,
    pub height_mm: f32,
    /// Turn the label a quarter turn from what the page's shape suggests,
    /// for a driver that feeds it the other way. (Was `turn`, on by default
    /// in 0.4: dropped, as the label's sideways printing came from forcing a
    /// paper the roll did not have.)
    pub rotate: bool,
    /// The driver's paper to print on, by its name in the driver: the one of
    /// the roll in the printer. Empty: chosen automatically.
    pub paper: String,
    /// The shop's logo on product labels.
    pub logo: bool,
    /// Resolution used where the printer's own is unknown (Linux, previews).
    pub dpi: u32,
    /// Decimal separator of the price.
    pub decimal_separator: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            printer: String::new(),
            copies: 1,
            auto_print: true,
            odoo: OdooConfig::default(),
            label: LabelConfig::default(),
        }
    }
}

impl LabelConfig {
    pub fn style(&self) -> crate::label::Style {
        crate::label::Style { logo: self.logo }
    }
}

impl Default for LabelConfig {
    /// Odoo's "Dymo Label Sheet" paper format: 57 × 32 mm (Dymo 11354), on a
    /// 300 dpi LabelWriter.
    fn default() -> Self {
        LabelConfig {
            width_mm: 57.0,
            height_mm: 32.0,
            rotate: false,
            paper: String::new(),
            logo: false,
            dpi: 300,
            decimal_separator: ",".into(),
        }
    }
}

impl OdooConfig {
    pub fn is_complete(&self) -> bool {
        !self.url.trim().is_empty() && !self.api_key.trim().is_empty()
    }

    /// The kind of barcodes the prefix asks for.
    pub fn barcodes(&self) -> Result<Scheme, Refused> {
        Scheme::of(&self.barcode_prefix)
    }
}

pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("KRAKITEQUE_CONFIG") {
        return PathBuf::from(p);
    }
    directories::ProjectDirs::from("be", "Valuya", "krakiteque")
        .map(|d| d.config_dir().join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("krakiteque.toml"))
}

impl Config {
    /// The saved settings, or the defaults when there are none yet.
    pub fn load() -> anyhow::Result<Config> {
        let path = path();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let mut cfg: Config = toml::from_str(&text).with_context(|| format!("{}", path.display()))?;
                cfg.copies = cfg.copies.clamp(1, 99);
                Ok(cfg)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("{}", path.display())),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self)?;
        write_private(&path, &text).with_context(|| format!("{}", path.display()))
    }
}

/// The file holds an API key: readable by its owner only.
#[cfg(unix)]
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(text.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_keys_take_their_defaults() {
        let cfg: Config = toml::from_str("printer = \"DYMO\"\n[odoo]\nurl = \"https://x\"\n").unwrap();
        assert_eq!(cfg.printer, "DYMO");
        assert_eq!(cfg.copies, 1);
        assert!(cfg.auto_print);
        assert_eq!(cfg.label.width_mm, 57.0);
        assert_eq!(cfg.label.height_mm, 32.0);
        assert!(!cfg.odoo.is_complete());
    }

    #[test]
    fn round_trip() {
        let mut cfg = Config::default();
        cfg.odoo.api_key = "k".into();
        cfg.copies = 3;
        let back: Config = toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap();
        assert_eq!(back, cfg);
    }
}
