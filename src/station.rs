//! What a scan does: find the product, print its label.

use crate::config::Config;
use crate::label::LabelData;
use crate::odoo::{Client, Criteria, Product};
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
    /// Several products share the scanned reference.
    Ambiguous(Vec<Product>),
    /// No product has the code, these have it in their name, brand or
    /// reference: the first ones, out of `total`.
    Candidates(Vec<Product>, u64),
}

/// Products offered when a code is unknown.
pub const CANDIDATES: usize = 40;

pub fn lookup(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let code = code.trim();
    let products = client.find(code)?;
    Ok(match products.as_slice() {
        [] => {
            // Not a code: maybe words of the product's name.
            let found = client.search(&Criteria { words: code.to_string(), ..Criteria::default() }, CANDIDATES)?;
            match found.products.as_slice() {
                [] => Lookup::NotFound,
                _ => Lookup::Candidates(found.products, found.total),
            }
        }
        [product] => {
            let (data, item) = chosen(client, cfg, product);
            Lookup::Found(data, item)
        }
        several => Lookup::Ambiguous(several.to_vec()),
    })
}

/// A product picked from a list: its label, as if it had been scanned.
pub fn chosen(client: &mut Client, cfg: &Config, product: &Product) -> (LabelData, Item) {
    (
        client.label(product, &cfg.label.decimal_separator),
        Item { product_id: product.id, template_id: product.template_id, on_hand: product.on_hand },
    )
}

/// Looks `code` up and, when it is one product, prints its labels.
pub fn scan(client: &mut Client, cfg: &Config, code: &str) -> anyhow::Result<Lookup> {
    let found = lookup(client, cfg, code)?;
    if let Lookup::Found(data, _) = &found {
        printer::print(&cfg.printer, data, &cfg.label, cfg.copies)?;
    }
    Ok(found)
}
