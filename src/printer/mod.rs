//! Printing: CUPS on Linux (and macOS), the Windows spooler through GDI.
//! Either way the label goes out on the media the printer is set up for.

#[cfg(not(windows))]
mod cups;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use cups as system;
#[cfg(windows)]
use windows as system;

use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::LabelData;

/// Names of the installed printers.
pub fn list() -> Vec<String> {
    let mut printers = system::list();
    printers.sort_by_key(|p| p.to_lowercase());
    printers
}

pub fn default_printer() -> Option<String> {
    system::default_printer()
}

/// The printer most likely to be the label printer: a guess for the first run.
pub fn guess(printers: &[String]) -> Option<String> {
    let label_printer = |name: &&String| {
        let name = name.to_lowercase();
        ["dymo", "labelwriter", "label", "zebra", "brother ql", "ql-", "étiquette", "etiquette"]
            .iter()
            .any(|hint| name.contains(hint))
    };
    printers.iter().find(label_printer).cloned().or_else(default_printer).or_else(|| printers.first().cloned())
}

/// Prints `copies` labels of `data` on `printer`.
pub fn print(printer: &str, data: &LabelData, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    anyhow::ensure!(!printer.trim().is_empty(), "{}", tr("no printer selected"));
    // To try the application without a label printer at hand.
    if std::env::var_os("LABEL_STATION_DRY_RUN").is_some() {
        return Ok(());
    }
    system::print(printer, data, label, copies.max(1))
}

/// An audible "that did not work": whoever scans is not looking at the screen.
pub fn alert() {
    system::alert();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_printer_is_preferred() {
        let printers = vec!["Brother HL-L2375DW".to_string(), "DYMO LabelWriter 450".to_string()];
        assert_eq!(guess(&printers).as_deref(), Some("DYMO LabelWriter 450"));
    }
}
