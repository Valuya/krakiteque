//! What a scan does: find the product, print its label.

use crate::config::Config;
use crate::label::LabelData;
use crate::odoo::Client;
use crate::printer;

pub enum Lookup {
    Found(LabelData),
    NotFound,
    /// Several products share the scanned reference: their names.
    Ambiguous(Vec<String>),
}

pub fn lookup(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let products = client.find(code.trim())?;
    Ok(match products.as_slice() {
        [] => Lookup::NotFound,
        [product] => Lookup::Found(client.label(product, &cfg.label.decimal_separator)),
        several => Lookup::Ambiguous(several.iter().map(|p| p.name.clone()).collect()),
    })
}

/// Looks `code` up and, when it is one product, prints its labels.
pub fn scan(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let found = lookup(client, cfg, code)?;
    if let Lookup::Found(data) = &found {
        printer::print(&cfg.printer, data, &cfg.label, cfg.copies)?;
    }
    Ok(found)
}
