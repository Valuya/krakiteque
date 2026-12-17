//! Product lookup through Odoo's JSON-2 API (`POST /json/2/<model>/<method>`,
//! authenticated by an API key).

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, anyhow};
use serde_json::{Value, json};

use crate::config::OdooConfig;
use crate::i18n::tr;
use crate::journal::{Entry, Pending};
use crate::label::{LabelData, Price};
use crate::own_barcode::Scheme;

struct CallError {
    /// Odoo answered with an error: its transaction was rolled back.
    answered: bool,
    error: anyhow::Error,
}

/// Why the stock could not be changed.
#[derive(Debug)]
pub enum AdjustError {
    /// For sure: nothing was changed.
    NotApplied(anyhow::Error),
    /// Odoo did not answer the call that changes the stock, and it could
    /// not be told yet whether it did: `Client::settle` tells, later.
    Unknown(anyhow::Error, Pending),
}

impl AdjustError {
    pub fn message(&self) -> String {
        match self {
            AdjustError::NotApplied(e) | AdjustError::Unknown(e, _) => format!("{e:#}"),
        }
    }
}

/// Whether an adjustment Odoo did not answer was made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Settled {
    /// It was: what it added.
    Applied(f64),
    NotApplied,
    /// Cannot tell yet.
    Unknown,
}

/// A reference no other adjustment has.
fn reference() -> String {
    let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    n ^= u128::from(std::process::id()) << 64;
    let mut code = String::new();
    for _ in 0..6 {
        code.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0').to_ascii_uppercase());
        n /= 36;
    }
    format!("Krakiteque {code}")
}

pub struct Client {
    cfg: OdooConfig,
    agent: ureq::Agent,
    currencies: HashMap<i64, Currency>,
    /// Where added stock goes: the first warehouse's stock location.
    location: Option<i64>,
    /// The products' brand field, once asked: `None` without one.
    brand: Option<Option<String>>,
}

#[derive(Debug, Clone)]
struct Currency {
    symbol: String,
    before: bool,
    decimals: usize,
}

#[derive(Debug, Clone)]
pub struct Product {
    pub id: i64,
    /// The product template: the form people open in Odoo.
    pub template_id: i64,
    pub name: String,
    pub barcode: Option<String>,
    pub default_code: Option<String>,
    pub price: f64,
    currency_id: Option<i64>,
    /// The stock on hand, when Odoo tracks it for this product.
    pub on_hand: Option<f64>,
    pub brand: Option<String>,
    /// When the product last changed (Odoo's `write_date`).
    pub stamp: String,
}

/// What the search dialog looks for; empty criteria are left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Criteria {
    /// Words each found in the name, the reference, the barcode or the brand.
    pub words: String,
    pub brand: String,
    /// The brand, when `brand` is the name of one the dialog knows.
    pub brand_id: Option<i64>,
    pub reference: String,
    /// A product category, with its subcategories.
    pub category: Option<i64>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub without_barcode: bool,
    /// Added (`create_date`) from, and before: Odoo's UTC times.
    pub added: (Option<String>, Option<String>),
    /// Last changed (`write_date`) from, and before.
    pub updated: (Option<String>, Option<String>),
    pub stock: Stock,
    /// Sold at the till (`available_in_pos`), or not.
    pub pos: Option<bool>,
    /// Published on the website (`is_published`), or not.
    pub website: Option<bool>,
    /// A supplier's name; `supplier_id` when it is one the dialog knows.
    pub supplier: String,
    pub supplier_id: Option<i64>,
    pub archived: Archived,
    pub order: Order,
}

/// Products by their stock on hand, among those Odoo tracks.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Stock {
    #[default]
    Any,
    /// Some left.
    Some,
    /// None left.
    Out,
    /// Less than none: more sold than counted.
    Negative,
}

/// Products archived in Odoo, or not.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Archived {
    #[default]
    No,
    Only,
    Too,
}

/// The order of the results.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Order {
    #[default]
    Name,
    Newest,
    Updated,
    Cheapest,
    Dearest,
}

impl Order {
    pub const ALL: [Order; 5] = [Order::Name, Order::Newest, Order::Updated, Order::Cheapest, Order::Dearest];

    fn odoo(self) -> &'static str {
        match self {
            Order::Name => "name, id",
            Order::Newest => "create_date desc, id desc",
            Order::Updated => "write_date desc, id desc",
            Order::Cheapest => "list_price, name, id",
            Order::Dearest => "list_price desc, name, id",
        }
    }
}

/// The optional criteria this Odoo has the fields for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fields {
    /// Stock is tracked (`is_storable`, `qty_available`).
    pub stock: bool,
    /// The point of sale (`available_in_pos`).
    pub pos: bool,
    /// The website shop (`is_published`).
    pub website: bool,
    /// Supplier prices (`seller_ids`).
    pub suppliers: bool,
}

/// A page of search results, and how many products match in all.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub products: Vec<Product>,
    pub total: u64,
}

/// A brand or a supplier products have, and how many of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: i64,
    pub name: String,
    pub products: u64,
}

/// Brand fields of known modules, many-to-one, the first one found used:
/// a shop's own (`brand_id`, as in Valuya's `valuya_product_brand`), then
/// the community's (`product_brand_id`, OCA's `product_brand`).
const BRAND_FIELDS: [&str; 2] = ["brand_id", "product_brand_id"];

/// What a new barcode is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NewBarcode {
    /// The product's barcode: set, or replaced.
    Main,
    /// One more barcode for the product (a "unit barcode" in Odoo): the
    /// others keep working.
    Extra,
}

impl Client {
    pub fn new(cfg: OdooConfig) -> Client {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            // Odoo answers errors with a JSON body worth reading.
            .http_status_as_error(false);
        #[cfg(windows)]
        let config = config.tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        );
        Client { cfg, agent: config.build().into(), currencies: HashMap::new(), location: None, brand: None }
    }

    pub fn config(&self) -> &OdooConfig {
        &self.cfg
    }

    fn call(&self, model: &str, method: &str, args: Value) -> anyhow::Result<Value> {
        self.try_call(model, method, args).map_err(|e| e.error)
    }

    /// A call, telling apart the errors Odoo answered (its transaction was
    /// rolled back: nothing happened) from those it may never have answered.
    fn try_call(&self, model: &str, method: &str, mut args: Value) -> Result<Value, CallError> {
        let base = self.cfg.url.trim().trim_end_matches('/');
        if !self.cfg.lang.trim().is_empty() {
            args["context"]["lang"] = json!(self.cfg.lang.trim());
        }
        let mut request = self
            .agent
            .post(format!("{base}/json/2/{model}/{method}"))
            .header("Authorization", format!("bearer {}", self.cfg.api_key.trim()));
        if !self.cfg.database.trim().is_empty() {
            request = request.header("X-Odoo-Database", self.cfg.database.trim());
        }
        let unanswered = |error: anyhow::Error| CallError { answered: false, error };
        let mut response =
            request.send_json(&args).with_context(|| format!("{} {base}", tr("cannot reach"))).map_err(unanswered)?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap_or_default();
        if !(200..300).contains(&status) {
            // Odoo's own errors come as JSON; a proxy's (timeout, 502) do not.
            let answered = serde_json::from_str::<Value>(&text).is_ok_and(|v| v["name"].is_string());
            return Err(CallError { answered, error: anyhow!("{}", describe_error(status, &text)) });
        }
        serde_json::from_str(&text)
            .with_context(|| format!("{} {base}", tr("unexpected answer from")))
            .map_err(unanswered)
    }

    /// Who the journal's lines belong to: the same product id means another
    /// product in another database.
    pub fn identity(cfg: &OdooConfig) -> String {
        format!("{}|{}", cfg.url.trim().trim_end_matches('/'), cfg.database.trim())
    }

    /// Checks the address and the key; answers the number of products visible.
    pub fn check(&self) -> anyhow::Result<u64> {
        let count = self.call("product.product", "search_count", json!({ "domain": [] }))?;
        count.as_u64().ok_or_else(|| anyhow!("unexpected answer: {count}"))
    }

    /// Products matching a scanned code: by barcode (the product's own, then
    /// its extra ones), else by internal reference.
    pub fn find(&mut self, code: &str) -> anyhow::Result<Vec<Product>> {
        for field in ["barcode", "product_uom_ids.barcode", "default_code"] {
            let products = self.read_products(json!([[field, "=", code]]), 10, Order::Name, false)?;
            if !products.is_empty() {
                return Ok(products);
            }
        }
        // Some scanners read an EAN-13 starting with 0 as its 12-digit UPC-A.
        if code.len() == 12 && code.bytes().all(|b| b.is_ascii_digit()) {
            return self.find(&format!("0{code}"));
        }
        Ok(Vec::new())
    }

    /// Products matching `criteria`, by name: the first `limit` of them.
    pub fn search(&mut self, criteria: &Criteria, limit: usize) -> anyhow::Result<Found> {
        let brand = self.brand_field();
        let domain = domain(criteria, brand.as_deref());
        let archived = criteria.archived != Archived::No;
        let products = self.read_products(domain.clone(), limit, criteria.order, archived)?;
        let total = if products.len() < limit {
            products.len() as u64
        } else {
            let args = json!({ "domain": domain, "context": { "active_test": !archived } });
            self.call("product.product", "search_count", args)?.as_u64().unwrap_or_default()
        };
        Ok(Found { products, total })
    }

    /// The product categories, by their full name ("All / Bijoux").
    pub fn categories(&self) -> anyhow::Result<Vec<(i64, String)>> {
        let rows = self.call(
            "product.category",
            "search_read",
            json!({ "domain": [], "fields": ["complete_name"], "order": "complete_name" }),
        )?;
        let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(rows
            .iter()
            .filter_map(|row| Some((row["id"].as_i64()?, row["complete_name"].as_str()?.to_string())))
            .collect())
    }

    fn read_products(
        &mut self,
        domain: Value,
        limit: usize,
        order: Order,
        archived: bool,
    ) -> anyhow::Result<Vec<Product>> {
        let mut fields = vec![
            "display_name",
            "barcode",
            "default_code",
            "lst_price",
            "currency_id",
            "is_storable",
            "qty_available",
            "product_tmpl_id",
            "write_date",
        ];
        let brand = self.brand_field();
        fields.extend(brand.as_deref());
        let found = self.call(
            "product.product",
            "search_read",
            json!({
                "domain": domain,
                "fields": fields,
                "limit": limit,
                "order": order.odoo(),
                // Like the label report: the name without "[reference]".
                "context": { "display_default_code": false, "active_test": !archived },
            }),
        )?;
        let product = |row: &Value| product(row, brand.as_deref());
        Ok(found.as_array().map(|rows| rows.iter().map(product).collect()).unwrap_or_default())
    }

    /// The optional criteria this Odoo has the fields for.
    pub fn fields(&self) -> anyhow::Result<Fields> {
        let names = ["is_storable", "qty_available", "available_in_pos", "is_published", "seller_ids"];
        let fields =
            self.call("product.product", "fields_get", json!({ "allfields": names, "attributes": ["type"] }))?;
        Ok(optional_fields(&fields))
    }

    /// The suppliers products have, the most used first.
    pub fn suppliers(&self) -> anyhow::Result<Vec<Choice>> {
        let groups = self.call(
            "product.supplierinfo",
            "formatted_read_group",
            json!({ "domain": [], "groupby": ["partner_id"], "aggregates": ["__count"] }),
        )?;
        Ok(choices(&groups, "partner_id"))
    }

    /// The highest sale price of the products.
    pub fn top_price(&self) -> anyhow::Result<f64> {
        let rows = self.call(
            "product.template",
            "search_read",
            json!({ "domain": [], "fields": ["list_price"], "order": "list_price desc", "limit": 1 }),
        )?;
        Ok(rows[0]["list_price"].as_f64().unwrap_or_default())
    }

    /// The products' brand field, where a brand module is installed.
    pub fn brand_field(&mut self) -> Option<String> {
        if let Some(known) = &self.brand {
            return known.clone();
        }
        let fields = self.call(
            "product.product",
            "fields_get",
            json!({ "allfields": BRAND_FIELDS, "attributes": ["type", "relation"] }),
        );
        // Unknown till Odoo answers.
        let Ok(fields) = fields else { return None };
        let known = brand_field(&fields);
        self.brand = Some(known.clone());
        known
    }

    /// The brands products have, the most used first; `None` without a
    /// brand field. Only those in use: a brand may be any contact
    /// (`res.partner`), suppliers and customers alike.
    pub fn brands(&mut self) -> anyhow::Result<Option<Vec<Choice>>> {
        let Some(field) = self.brand_field() else { return Ok(None) };
        let groups = self.call(
            "product.template",
            "formatted_read_group",
            json!({
                "domain": [[field, "!=", false]],
                "groupby": [field],
                "aggregates": ["__count"],
            }),
        )?;
        Ok(Some(choices(&groups, &field)))
    }

    /// When the product templates `ids` last changed.
    pub fn template_stamps(&self, ids: &[i64]) -> anyhow::Result<HashMap<i64, String>> {
        let rows = self.call("product.template", "read", json!({ "ids": ids, "fields": ["write_date"] }))?;
        let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(rows.iter().filter_map(|row| Some((row["id"].as_i64()?, row["write_date"].as_str()?.to_string()))).collect())
    }

    /// The products' small pictures (128 pixels), as Odoo keeps them (WebP,
    /// PNG or JPEG); none for a product without one.
    pub fn images(&self, ids: &[i64]) -> anyhow::Result<Vec<(i64, Option<Vec<u8>>)>> {
        use base64::Engine;
        let rows = self.call("product.product", "read", json!({ "ids": ids, "fields": ["image_128"] }))?;
        let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(rows
            .iter()
            .filter_map(|row| {
                let image = row["image_128"]
                    .as_str()
                    .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok());
                Some((row["id"].as_i64()?, image))
            })
            .collect())
    }

    /// Gives the product a new barcode of the shop's (see `own_barcode`),
    /// one no product has yet; answers it.
    pub fn new_barcode(&mut self, product_id: i64, kind: NewBarcode) -> anyhow::Result<String> {
        let scheme = self.cfg.barcodes().map_err(|refused| anyhow!("{}", tr(refused.text())))?;
        let mut number = self.highest(&scheme)? + 1;
        let code = loop {
            let code =
                scheme.code(number).ok_or_else(|| anyhow!("{}", tr("No barcode number left for this prefix.")))?;
            if !self.barcode_taken(&code)? {
                break code;
            }
            number += 1;
        };
        match kind {
            NewBarcode::Main => {
                self.call("product.product", "write", json!({ "ids": [product_id], "vals": { "barcode": code } }))?;
            }
            NewBarcode::Extra => {
                let rows =
                    self.call("product.product", "read", json!({ "ids": [product_id], "fields": ["uom_id"] }))?;
                let uom = rows.get(0).and_then(|row| row["uom_id"].get(0)).and_then(Value::as_i64);
                let uom = uom.ok_or_else(|| anyhow!("{}", tr("product not found")))?;
                self.call(
                    "product.uom",
                    "create",
                    json!({ "vals_list": [{ "product_id": product_id, "uom_id": uom, "barcode": code }] }),
                )?;
            }
        }
        Ok(code)
    }

    /// The highest number of the shop's barcodes, archived products included.
    fn highest(&self, scheme: &Scheme) -> anyhow::Result<u64> {
        let mut highest = 0;
        for model in ["product.product", "product.uom"] {
            let rows = self.call(
                model,
                "search_read",
                json!({
                    "domain": [["barcode", "=ilike", format!("{}%", scheme.prefix())]],
                    "fields": ["barcode"],
                    "context": { "active_test": false },
                }),
            )?;
            for row in rows.as_array().map(Vec::as_slice).unwrap_or_default() {
                if let Some(number) = row["barcode"].as_str().and_then(|code| scheme.number(code)) {
                    highest = highest.max(number);
                }
            }
        }
        Ok(highest)
    }

    fn barcode_taken(&self, code: &str) -> anyhow::Result<bool> {
        for model in ["product.product", "product.uom"] {
            let count = self.call(
                model,
                "search_count",
                json!({ "domain": [["barcode", "=", code]], "context": { "active_test": false } }),
            )?;
            if count.as_u64() != Some(0) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What goes on the label of `product`, price formatted in its currency.
    pub fn label(&mut self, product: &Product, decimal_separator: &str) -> LabelData {
        let currency = product.currency_id.and_then(|id| self.currency(id)).unwrap_or(Currency {
            symbol: "€".into(),
            before: false,
            decimals: 2,
        });
        let (whole, cents) = split_amount(product.price, currency.decimals, decimal_separator);
        let (prefix, suffix) = if currency.before {
            (format!("{}\u{a0}", currency.symbol), String::new())
        } else {
            (String::new(), format!("\u{a0}{}", currency.symbol))
        };
        LabelData {
            name: product.name.clone(),
            barcode: product.barcode.clone(),
            default_code: product.default_code.clone(),
            price: Some(Price { prefix, whole, cents, suffix }),
        }
    }

    /// The product's stock on hand.
    pub fn on_hand(&self, product_id: i64) -> anyhow::Result<f64> {
        let rows = self.call("product.product", "read", json!({ "ids": [product_id], "fields": ["qty_available"] }))?;
        rows.get(0).and_then(|row| row["qty_available"].as_f64()).ok_or_else(|| anyhow!("{}", tr("product not found")))
    }

    /// Adds `delta` (negative: takes off) to the product's stock, as an
    /// inventory adjustment in the shop's stock location. Answers the stock
    /// on hand before, and what Odoo's stock move added.
    ///
    /// The stock move is `delta` itself, made by Odoo, not a quantity worked
    /// out here: a sale or another computer changing the stock meanwhile is
    /// neither lost nor overwritten. Odoo applies a count's difference
    /// (`inventory_diff_quantity`) and refuses to when the quantity moved
    /// since it was read; then it is read again and tried again.
    ///
    /// Each adjustment has its own reference ("Krakiteque" and a few
    /// letters), so that its stock move can be found again: what it added is
    /// read on it, and when Odoo does not answer, whether it was made.
    ///
    /// `from_zero`: a negative stock counts as 0, so that adding new goods
    /// to −3 gives what was added, not less.
    pub fn adjust(&mut self, product_id: i64, delta: f64, from_zero: bool) -> Result<(f64, f64), AdjustError> {
        let location = self.location().map_err(AdjustError::NotApplied)?;
        let before = self.on_hand(product_id).map_err(AdjustError::NotApplied)?;
        let reference = reference();
        let inventory = json!({ "inventory_mode": true, "inventory_name": reference });
        for _ in 0..3 {
            let here = self.quantity_at(product_id, location).map_err(AdjustError::NotApplied)?;
            let delta = if from_zero && here < 0.0 { delta - here } else { delta };
            // The quant counted as `here + delta`, its difference `delta`:
            // Odoo keeps both, written together.
            let created = self.call(
                "stock.quant",
                "create",
                json!({
                    "vals_list": [{ "product_id": product_id, "location_id": location, "inventory_quantity": here + delta }],
                    "context": inventory,
                }),
            );
            let quant = created
                .ok()
                .and_then(|ids| ids.get(0).and_then(Value::as_i64))
                .ok_or_else(|| AdjustError::NotApplied(anyhow!("{}", tr("Odoo did not apply the adjustment"))))?;
            let set = self.call(
                "stock.quant",
                "write",
                json!({ "ids": [quant], "vals": { "inventory_diff_quantity": delta }, "context": inventory }),
            );
            if let Err(e) = set {
                self.clear_count(quant);
                return Err(AdjustError::NotApplied(e));
            }
            match self.try_call(
                "stock.quant",
                "action_apply_inventory",
                json!({ "ids": [quant], "context": inventory }),
            ) {
                // Nothing back: applied. A window back: the quantity moved
                // since it was read, nothing applied.
                Ok(Value::Null) | Ok(Value::Bool(_)) => {
                    let added = self.moved(&reference, location).ok().flatten().unwrap_or(delta);
                    return Ok((before, added));
                }
                Ok(_) => self.clear_count(quant),
                Err(CallError { answered: true, error }) => {
                    self.clear_count(quant);
                    return Err(AdjustError::NotApplied(error));
                }
                Err(CallError { answered: false, error }) => {
                    let pending = Pending { quant, reference, since: Entry::now() };
                    // Odoo may still be at it: a few looks before giving up.
                    for wait in [1, 2, 4] {
                        std::thread::sleep(std::time::Duration::from_secs(wait));
                        match self.settle(&pending) {
                            Settled::Applied(added) => return Ok((before, added)),
                            Settled::NotApplied => return Err(AdjustError::NotApplied(error)),
                            Settled::Unknown => {}
                        }
                    }
                    return Err(AdjustError::Unknown(error, pending));
                }
            }
        }
        Err(AdjustError::NotApplied(anyhow!("{}", tr("the stock kept changing in Odoo, try again"))))
    }

    /// Whether an adjustment Odoo did not answer was made, from its stock
    /// move. Without one, its count still waiting means that Odoo may still
    /// be at it; after a few minutes, it surely is not, and the count is
    /// taken back.
    pub fn settle(&mut self, pending: &Pending) -> Settled {
        let Ok(location) = self.location() else { return Settled::Unknown };
        match self.moved(&pending.reference, location) {
            Ok(Some(added)) => return Settled::Applied(added),
            Ok(None) => {}
            Err(_) => return Settled::Unknown,
        }
        let quant = self.call(
            "stock.quant",
            "search_read",
            json!({ "domain": [["id", "=", pending.quant]], "fields": ["inventory_quantity_set"] }),
        );
        let Ok(quant) = quant else { return Settled::Unknown };
        let waiting = quant.get(0).is_some_and(|q| q["inventory_quantity_set"].as_bool() == Some(true));
        if !waiting {
            return Settled::NotApplied;
        }
        if Entry::now() - pending.since < 180 {
            return Settled::Unknown;
        }
        self.clear_count(pending.quant);
        match self.moved(&pending.reference, location) {
            Ok(Some(added)) => Settled::Applied(added),
            Ok(None) => Settled::NotApplied,
            Err(_) => Settled::Unknown,
        }
    }

    /// What the stock moves of an adjustment added to `location`; none when
    /// it has none.
    fn moved(&self, reference: &str, location: i64) -> anyhow::Result<Option<f64>> {
        let moves = self.call(
            "stock.move",
            "search_read",
            json!({
                "domain": [["inventory_name", "=", reference], ["state", "=", "done"]],
                "fields": ["quantity", "location_dest_id"],
            }),
        )?;
        let moves = moves.as_array().cloned().unwrap_or_default();
        if moves.is_empty() {
            return Ok(None);
        }
        let added = moves
            .iter()
            .map(|m| {
                let quantity = m["quantity"].as_f64().unwrap_or(0.0);
                if m["location_dest_id"].get(0).and_then(Value::as_i64) == Some(location) {
                    quantity
                } else {
                    -quantity
                }
            })
            .sum();
        Ok(Some(added))
    }

    /// The product's quantity in `location`, without lot, package or owner.
    fn quantity_at(&self, product_id: i64, location: i64) -> anyhow::Result<f64> {
        let quants = self.call(
            "stock.quant",
            "search_read",
            json!({
                "domain": [["product_id", "=", product_id], ["location_id", "=", location],
                           ["lot_id", "=", false], ["package_id", "=", false], ["owner_id", "=", false]],
                "fields": ["quantity"],
            }),
        )?;
        Ok(quants.as_array().map(|rows| rows.iter().filter_map(|q| q["quantity"].as_f64()).sum()).unwrap_or(0.0))
    }

    /// Takes back a count left unapplied, so that it does not linger in
    /// Odoo's physical inventory. Best effort.
    fn clear_count(&self, quant: i64) {
        let _ = self.call(
            "stock.quant",
            "action_clear_inventory_quantity",
            json!({ "ids": [quant], "context": { "inventory_mode": true } }),
        );
    }

    fn location(&mut self) -> anyhow::Result<i64> {
        if let Some(id) = self.location {
            return Ok(id);
        }
        let rows = self.call(
            "stock.warehouse",
            "search_read",
            json!({ "domain": [], "fields": ["lot_stock_id"], "order": "id", "limit": 1 }),
        )?;
        let id = rows.get(0).and_then(|w| w["lot_stock_id"].get(0)).and_then(Value::as_i64);
        let id = id.ok_or_else(|| anyhow!("{}", tr("no warehouse in Odoo")))?;
        self.location = Some(id);
        Ok(id)
    }

    fn currency(&mut self, id: i64) -> Option<Currency> {
        if let Some(c) = self.currencies.get(&id) {
            return Some(c.clone());
        }
        let rows = self
            .call("res.currency", "read", json!({ "ids": [id], "fields": ["symbol", "position", "decimal_places"] }))
            .ok()?;
        let row = rows.get(0)?;
        let currency = Currency {
            symbol: row["symbol"].as_str().unwrap_or("€").to_string(),
            before: row["position"].as_str() == Some("before"),
            decimals: row["decimal_places"].as_u64().unwrap_or(2) as usize,
        };
        self.currencies.insert(id, currency.clone());
        Some(currency)
    }
}

fn product(row: &Value, brand: Option<&str>) -> Product {
    // Odoo answers `false` for an empty text field.
    let text = |key: &str| row[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    Product {
        id: row["id"].as_i64().unwrap_or_default(),
        template_id: row["product_tmpl_id"].get(0).and_then(Value::as_i64).unwrap_or_default(),
        name: text("display_name").unwrap_or_default(),
        barcode: text("barcode"),
        default_code: text("default_code"),
        price: row["lst_price"].as_f64().unwrap_or(0.0),
        currency_id: row["currency_id"].get(0).and_then(Value::as_i64),
        on_hand: if row["is_storable"].as_bool() == Some(true) { row["qty_available"].as_f64() } else { None },
        brand: brand.and_then(|field| row[field].get(1)).and_then(Value::as_str).map(str::to_string),
        stamp: row["write_date"].as_str().unwrap_or_default().to_string(),
    }
}

/// The optional criteria whose fields `fields_get` answered.
fn optional_fields(fields: &Value) -> Fields {
    let has = |name: &str| fields.get(name).is_some();
    Fields {
        stock: has("is_storable") && has("qty_available"),
        pos: has("available_in_pos"),
        website: has("is_published"),
        suppliers: has("seller_ids"),
    }
}

/// The brand field `fields_get` answered: a many-to-one.
fn brand_field(fields: &Value) -> Option<String> {
    BRAND_FIELDS.iter().find(|field| fields[**field]["type"] == "many2one").map(|field| field.to_string())
}

/// The brands (or suppliers) of `formatted_read_group` grouped by `field`,
/// the most used first.
fn choices(groups: &Value, field: &str) -> Vec<Choice> {
    let groups = groups.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut brands: Vec<Choice> = groups
        .iter()
        .filter_map(|group| {
            Some(Choice {
                id: group[field].get(0)?.as_i64()?,
                name: group[field].get(1)?.as_str()?.trim().to_string(),
                products: group["__count"].as_u64().unwrap_or_default(),
            })
        })
        .filter(|brand| !brand.name.is_empty())
        .collect();
    brands.sort_by(|a, b| b.products.cmp(&a.products).then_with(|| a.name.cmp(&b.name)));
    brands
}

/// The Odoo domain of `criteria`; `brand`: the products' brand field.
fn domain(criteria: &Criteria, brand: Option<&str>) -> Value {
    let mut domain = Vec::new();
    let brand_name = brand.map(|field| format!("{field}.name"));
    for word in criteria.words.split_whitespace() {
        let mut fields = vec!["name", "default_code", "barcode"];
        fields.extend(brand_name.as_deref());
        // Any of the fields: "|" before all of them but one.
        domain.extend(std::iter::repeat_n(json!("|"), fields.len() - 1));
        domain.extend(fields.iter().map(|field| json!([field, "ilike", word])));
    }
    if let (Some(field), Some(id)) = (brand, criteria.brand_id) {
        domain.push(json!([field, "=", id]));
    } else if let Some(field) = &brand_name
        && !criteria.brand.trim().is_empty()
    {
        domain.push(json!([field, "ilike", criteria.brand.trim()]));
    }
    if !criteria.reference.trim().is_empty() {
        domain.push(json!(["default_code", "ilike", criteria.reference.trim()]));
    }
    if let Some(category) = criteria.category {
        domain.push(json!(["categ_id", "child_of", category]));
    }
    if let Some(price) = criteria.min_price {
        domain.push(json!(["list_price", ">=", price]));
    }
    if let Some(price) = criteria.max_price {
        domain.push(json!(["list_price", "<=", price]));
    }
    if criteria.without_barcode {
        domain.push(json!(["barcode", "=", false]));
    }
    for (field, (from, before)) in [("create_date", &criteria.added), ("write_date", &criteria.updated)] {
        domain.extend(from.iter().map(|time| json!([field, ">=", time])));
        domain.extend(before.iter().map(|time| json!([field, "<", time])));
    }
    let stock = match criteria.stock {
        Stock::Any => None,
        Stock::Some => Some(json!(["qty_available", ">", 0])),
        Stock::Out => Some(json!(["qty_available", "=", 0])),
        Stock::Negative => Some(json!(["qty_available", "<", 0])),
    };
    if let Some(stock) = stock {
        domain.extend([json!(["is_storable", "=", true]), stock]);
    }
    domain.extend(criteria.pos.map(|pos| json!(["available_in_pos", "=", pos])));
    domain.extend(criteria.website.map(|published| json!(["is_published", "=", published])));
    if let Some(id) = criteria.supplier_id {
        domain.push(json!(["seller_ids.partner_id", "=", id]));
    } else if !criteria.supplier.trim().is_empty() {
        domain.push(json!(["seller_ids.partner_id.name", "ilike", criteria.supplier.trim()]));
    }
    match criteria.archived {
        Archived::No => {}
        Archived::Only => domain.push(json!(["active", "=", false])),
        // Odoo's `active_test` off: both.
        Archived::Too => {}
    }
    Value::Array(domain)
}

fn describe_error(status: u16, body: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["message"].as_str().map(str::to_string))
        .filter(|m| !m.is_empty());
    match (status, message) {
        (401 | 403, _) => format!("{} (HTTP {status})", tr("Odoo refused the API key")),
        (404, _) => format!("{} (HTTP 404)", tr("Odoo address or database not found")),
        (_, Some(m)) => format!("{} (HTTP {status}): {m}", tr("Odoo error")),
        (_, None) => format!("{} (HTTP {status})", tr("Odoo error")),
    }
}

/// `1234.5` → (`"1 234,"`, `"50"`): the label prints the cents smaller, like
/// Odoo's `label_price` monetary widget.
fn split_amount(amount: f64, decimals: usize, separator: &str) -> (String, String) {
    let formatted = format!("{:.*}", decimals, amount.abs());
    let (whole, cents) = formatted.split_once('.').unwrap_or((&formatted, ""));
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push('\u{a0}');
        }
        grouped.push(digit);
    }
    if amount < 0.0 {
        grouped.insert(0, '-');
    }
    if !cents.is_empty() {
        grouped.push_str(separator);
    }
    (grouped, cents.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts() {
        assert_eq!(split_amount(12.95, 2, ","), ("12,".into(), "95".into()));
        assert_eq!(split_amount(5.0, 2, ","), ("5,".into(), "00".into()));
        assert_eq!(split_amount(1234.5, 2, ","), ("1\u{a0}234,".into(), "50".into()));
        assert_eq!(split_amount(19.999, 2, "."), ("20.".into(), "00".into()));
        assert_eq!(split_amount(1500.0, 0, ","), ("1\u{a0}500".into(), "".into()));
    }

    #[test]
    fn false_fields_are_empty() {
        let row = json!({
            "display_name": "Doudou lapin", "barcode": false, "default_code": "NAPO-1",
            "lst_price": 24.9, "currency_id": [125, "EUR"], "product_brand_id": [4, "Jollein"],
        });
        let p = product(&row, Some("product_brand_id"));
        assert_eq!(p.name, "Doudou lapin");
        assert_eq!(p.brand.as_deref(), Some("Jollein"));
        assert_eq!(product(&row, None).brand, None);
        assert_eq!(p.barcode, None);
        assert_eq!(p.default_code.as_deref(), Some("NAPO-1"));
        assert_eq!(p.currency_id, Some(125));
    }

    #[test]
    fn more_criteria() {
        let criteria = Criteria {
            added: (Some("2026-12-10 23:00:00".into()), None),
            updated: (Some("2026-12-01 23:00:00".into()), Some("2026-12-02 23:00:00".into())),
            stock: Stock::Negative,
            pos: Some(true),
            website: Some(false),
            supplier: "Jolly".into(),
            archived: Archived::Only,
            ..Criteria::default()
        };
        assert_eq!(
            domain(&criteria, None),
            json!([
                ["create_date", ">=", "2026-12-10 23:00:00"],
                ["write_date", ">=", "2026-12-01 23:00:00"],
                ["write_date", "<", "2026-12-02 23:00:00"],
                ["is_storable", "=", true],
                ["qty_available", "<", 0],
                ["available_in_pos", "=", true],
                ["is_published", "=", false],
                ["seller_ids.partner_id.name", "ilike", "Jolly"],
                ["active", "=", false]
            ])
        );
        let criteria =
            Criteria { supplier: "Jolly".into(), supplier_id: Some(4), archived: Archived::Too, ..Criteria::default() };
        assert_eq!(domain(&criteria, None), json!([["seller_ids.partner_id", "=", 4]]));
        // Each field, where Odoo has it.
        let fields = json!({ "is_storable": {}, "qty_available": {}, "available_in_pos": {} });
        assert_eq!(optional_fields(&fields), Fields { stock: true, pos: true, website: false, suppliers: false });
    }

    #[test]
    fn brand_fields() {
        // A shop's own, the community's, none; a brand in plain text is not one.
        let fields = json!({ "brand_id": { "type": "many2one", "relation": "res.partner" } });
        assert_eq!(brand_field(&fields).as_deref(), Some("brand_id"));
        let fields = json!({ "product_brand_id": { "type": "many2one", "relation": "product.brand" } });
        assert_eq!(brand_field(&fields).as_deref(), Some("product_brand_id"));
        assert_eq!(brand_field(&json!({})), None);
        assert_eq!(brand_field(&json!({ "brand_id": { "type": "char" } })), None);
    }

    #[test]
    fn brands_in_use() {
        let groups = json!([
            { "brand_id": [3, "Jollein"], "__count": 4, "__extra_domain": [] },
            { "brand_id": [9, " Bazou "], "__count": 12 },
            { "brand_id": [5, "Avril"], "__count": 4 },
            { "brand_id": false, "__count": 30 },
        ]);
        let names: Vec<_> = choices(&groups, "brand_id").into_iter().map(|b| (b.id, b.name, b.products)).collect();
        assert_eq!(names, [(9, "Bazou".to_string(), 12), (5, "Avril".to_string(), 4), (3, "Jollein".to_string(), 4)]);
    }

    #[test]
    fn search_domain() {
        let criteria = Criteria {
            words: " bracelet  bazou ".into(),
            category: Some(15),
            max_price: Some(20.0),
            without_barcode: true,
            ..Criteria::default()
        };
        let word = |w: &str| {
            json!([
                "|",
                "|",
                "|",
                ["name", "ilike", w],
                ["default_code", "ilike", w],
                ["barcode", "ilike", w],
                ["brand_id.name", "ilike", w]
            ])
        };
        let mut expected = Vec::new();
        for w in ["bracelet", "bazou"] {
            expected.extend(word(w).as_array().unwrap().clone());
        }
        expected.extend([
            json!(["categ_id", "child_of", 15]),
            json!(["list_price", "<=", 20.0]),
            json!(["barcode", "=", false]),
        ]);
        assert_eq!(domain(&criteria, Some("brand_id")), Value::Array(expected));
        // A brand by its name, or by the one picked.
        let criteria = Criteria { brand: "jol".into(), ..Criteria::default() };
        assert_eq!(domain(&criteria, Some("product_brand_id")), json!([["product_brand_id.name", "ilike", "jol"]]));
        let criteria = Criteria { brand: "Jollein".into(), brand_id: Some(7), ..Criteria::default() };
        assert_eq!(domain(&criteria, Some("product_brand_id")), json!([["product_brand_id", "=", 7]]));
        // Without the brand module, no brand.
        let criteria = Criteria { words: "lapin".into(), brand: "Jollein".into(), ..Criteria::default() };
        assert_eq!(
            domain(&criteria, None),
            json!([
                "|",
                "|",
                ["name", "ilike", "lapin"],
                ["default_code", "ilike", "lapin"],
                ["barcode", "ilike", "lapin"]
            ])
        );
    }

    #[test]
    fn errors_are_readable() {
        assert!(describe_error(401, "").contains("API key"));
        assert_eq!(describe_error(500, r#"{"message": "boom"}"#), "Odoo error (HTTP 500): boom");
    }
}
