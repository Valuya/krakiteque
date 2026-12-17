//! What a scan does: find the product, print its label.

use crate::config::Config;
use crate::label::LabelData;
use crate::odoo::Client;
use crate::printer;

/// The scanned product, for its stock.
#[derive(Debug, Clone)]
pub struct Item {
    pub product_id: i64,
    pub template_id: i64,
    /// The stock on hand; none when Odoo does not track it.
    pub on_hand: Option<f64>,
}

pub enum Lookup {
    Found(LabelData, Item),
    NotFound,
    /// Several products share the scanned reference: their names.
    Ambiguous(Vec<String>),
}

pub fn lookup(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let products = client.find(code.trim())?;
    Ok(match products.as_slice() {
        [] => Lookup::NotFound,
        [product] => Lookup::Found(
            client.label(product, &cfg.label.decimal_separator),
            Item { product_id: product.id, template_id: product.template_id, on_hand: product.on_hand },
        ),
        several => Lookup::Ambiguous(several.iter().map(|p| p.name.clone()).collect()),
    })
}

/// Looks `code` up and, when it is one product, prints its labels.
pub fn scan(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let found = lookup(client, cfg, code)?;
    if let Lookup::Found(data, _) = &found {
        printer::print(&cfg.printer, data, &cfg.label, cfg.copies)?;
    }
    Ok(found)
}
