//! Product lookup through Odoo's JSON-2 API (`POST /json/2/<model>/<method>`,
//! authenticated by an API key).

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use serde_json::{Value, json};

use crate::config::OdooConfig;
use crate::i18n::tr;
use crate::label::{LabelData, Price};

pub struct Client {
    cfg: OdooConfig,
    agent: ureq::Agent,
    currencies: HashMap<i64, Currency>,
    /// Where added stock goes: the first warehouse's stock location.
    location: Option<i64>,
    /// Whether products have a brand (`brand_id`), once asked.
    brand: Option<bool>,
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
    pub reference: String,
    /// A product category, with its subcategories.
    pub category: Option<i64>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
    pub without_barcode: bool,
}

/// A page of search results, and how many products match in all.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub products: Vec<Product>,
    pub total: u64,
}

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

    fn call(&self, model: &str, method: &str, mut args: Value) -> anyhow::Result<Value> {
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
        let mut response = request.send_json(&args).with_context(|| format!("{} {base}", tr("cannot reach")))?;
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap_or_default();
        if !(200..300).contains(&status) {
            bail!("{}", describe_error(status, &text));
        }
        serde_json::from_str(&text).with_context(|| format!("{} {base}", tr("unexpected answer from")))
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
            let products = self.read_products(json!([[field, "=", code]]), 10)?;
            if !products.is_empty() {
                return Ok(products);
            }
        }
        Ok(Vec::new())
    }

    /// Products matching `criteria`, by name: the first `limit` of them.
    pub fn search(&mut self, criteria: &Criteria, limit: usize) -> anyhow::Result<Found> {
        let domain = domain(criteria, self.has_brand());
        let products = self.read_products(domain.clone(), limit)?;
        let total = if products.len() < limit {
            products.len() as u64
        } else {
            self.call("product.product", "search_count", json!({ "domain": domain }))?.as_u64().unwrap_or_default()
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

    fn read_products(&mut self, domain: Value, limit: usize) -> anyhow::Result<Vec<Product>> {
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
        if self.has_brand() {
            fields.push("brand_id");
        }
        let found = self.call(
            "product.product",
            "search_read",
            json!({
                "domain": domain,
                "fields": fields,
                "limit": limit,
                "order": "name, id",
                // Like the label report: the name without "[reference]".
                "context": { "display_default_code": false },
            }),
        )?;
        Ok(found.as_array().map(|rows| rows.iter().map(product).collect()).unwrap_or_default())
    }

    /// Products have a brand where the brand module is installed.
    pub fn has_brand(&mut self) -> bool {
        if let Some(known) = self.brand {
            return known;
        }
        let fields =
            self.call("product.product", "fields_get", json!({ "allfields": ["brand_id"], "attributes": ["type"] }));
        let Ok(fields) = fields else { return false };
        let known = fields.get("brand_id").is_some();
        self.brand = Some(known);
        known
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

    /// Gives the product a new barcode of the shop's own (with the prefix
    /// "SHOP": "SHOP000842X55"), one no product has yet; answers it.
    pub fn new_barcode(&mut self, product_id: i64, kind: NewBarcode) -> anyhow::Result<String> {
        let prefix = self.cfg.prefix().ok_or_else(|| anyhow!("{}", tr("No barcode prefix in the settings.")))?;
        let mut number = self.highest(&prefix)? + 1;
        let code = loop {
            let code = house_barcode(&prefix, number);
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
    fn highest(&self, prefix: &str) -> anyhow::Result<u64> {
        let mut highest = 0;
        for model in ["product.product", "product.uom"] {
            let rows = self.call(
                model,
                "search_read",
                json!({
                    "domain": [["barcode", "=ilike", format!("{prefix}%")]],
                    "fields": ["barcode"],
                    "context": { "active_test": false },
                }),
            )?;
            for row in rows.as_array().map(Vec::as_slice).unwrap_or_default() {
                if let Some(number) = row["barcode"].as_str().and_then(|code| house_number(prefix, code)) {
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
    /// inventory adjustment named "Krakiteque" in the shop's stock location.
    /// Answers the stock on hand before and after.
    pub fn adjust(&mut self, product_id: i64, delta: f64) -> anyhow::Result<(f64, f64)> {
        let location = self.location()?;
        let before = self.on_hand(product_id)?;
        let quants = self.call(
            "stock.quant",
            "search_read",
            json!({
                "domain": [["product_id", "=", product_id], ["location_id", "=", location],
                           ["lot_id", "=", false], ["package_id", "=", false], ["owner_id", "=", false]],
                "fields": ["quantity"],
            }),
        )?;
        let here: f64 =
            quants.as_array().map(|rows| rows.iter().filter_map(|q| q["quantity"].as_f64()).sum()).unwrap_or(0.0);
        // In "inventory mode", Odoo sets the counted quantity of the matching
        // quant (or a new one) and applies it at once: one stock move.
        self.call(
            "stock.quant",
            "create",
            json!({
                "vals_list": [{ "product_id": product_id, "location_id": location, "inventory_quantity_auto_apply": here + delta }],
                "context": { "inventory_mode": true, "inventory_name": "Krakiteque" },
            }),
        )?;
        let after = self.on_hand(product_id)?;
        if (after - (before + delta)).abs() > 1e-6 {
            bail!("{} ({before} → {after})", tr("Odoo did not apply the adjustment"));
        }
        Ok((before, after))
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

fn product(row: &Value) -> Product {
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
        brand: row["brand_id"].get(1).and_then(Value::as_str).map(str::to_string),
        stamp: row["write_date"].as_str().unwrap_or_default().to_string(),
    }
}

/// The Odoo domain of `criteria`; `brand`: products have a brand.
fn domain(criteria: &Criteria, brand: bool) -> Value {
    let mut domain = Vec::new();
    for word in criteria.words.split_whitespace() {
        let mut fields = vec!["name", "default_code", "barcode"];
        if brand {
            fields.push("brand_id.name");
        }
        // Any of the fields: "|" before all of them but one.
        domain.extend(std::iter::repeat_n(json!("|"), fields.len() - 1));
        domain.extend(fields.iter().map(|field| json!([field, "ilike", word])));
    }
    if brand && !criteria.brand.trim().is_empty() {
        domain.push(json!(["brand_id.name", "ilike", criteria.brand.trim()]));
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
    Value::Array(domain)
}

/// The shop's barcode number `n`: "SHOP000842X55", where the number and the
/// two check digits add up to a multiple of 97.
fn house_barcode(prefix: &str, n: u64) -> String {
    format!("{prefix}{n:06}X{:02}", (97 - n % 97) % 97)
}

/// The number of one of the shop's barcodes, even typed by hand with fewer
/// digits ("SHOP0544X38").
fn house_number(prefix: &str, code: &str) -> Option<u64> {
    let (number, check) = code
        .get(..prefix.len())
        .filter(|p| p.eq_ignore_ascii_case(prefix))
        .and(code.get(prefix.len()..))?
        .split_once('X')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(number) && digits(check) && check.len() == 2).then(|| number.parse().ok()).flatten()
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
            "lst_price": 24.9, "currency_id": [125, "EUR"],
        });
        let p = product(&row);
        assert_eq!(p.name, "Doudou lapin");
        assert_eq!(p.barcode, None);
        assert_eq!(p.default_code.as_deref(), Some("NAPO-1"));
        assert_eq!(p.currency_id, Some(125));
    }

    #[test]
    fn shop_barcodes() {
        // As found in a shop's Odoo.
        assert_eq!(house_barcode("NAPO", 2), "NAPO000002X95");
        assert_eq!(house_barcode("NAPO", 284), "NAPO000284X07");
        assert_eq!(house_barcode("NAPO", 228), "NAPO000228X63");
        assert_eq!(house_barcode("KRAK", 97), "KRAK000097X00");
        assert_eq!(house_number("NAPO", "NAPO000540X42"), Some(540));
        assert_eq!(house_number("NAPO", "NAPO0544X38"), Some(544));
        assert_eq!(house_number("NAPO", "NAPOPL1010"), None);
        assert_eq!(house_number("NAPO", "NAPO§1011"), None);
        assert_eq!(house_number("NAPO", "NAPO12X3"), None);
        assert_eq!(house_number("NAPO", "KRAK000002X95"), None);
        assert_eq!(house_number("NA", "NAPO000002X95"), None);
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
        assert_eq!(domain(&criteria, true), Value::Array(expected));
        // Without the brand module, no brand.
        let criteria = Criteria { words: "lapin".into(), brand: "Jollein".into(), ..Criteria::default() };
        assert_eq!(
            domain(&criteria, false),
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
