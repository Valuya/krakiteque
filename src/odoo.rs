//! Product lookup through Odoo's JSON-2 API (`POST /json/2/<model>/<method>`,
//! authenticated by an API key).

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, anyhow};
use serde_json::{Value, json};

use crate::config::OdooConfig;
use crate::i18n::tr;
use crate::label::{LabelData, Price};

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
    /// Odoo did not answer the call that changes the stock: it may have.
    Unknown(anyhow::Error),
}

impl AdjustError {
    pub fn uncertain(&self) -> bool {
        matches!(self, AdjustError::Unknown(_))
    }

    pub fn message(&self) -> String {
        match self {
            AdjustError::NotApplied(e) | AdjustError::Unknown(e) => format!("{e:#}"),
        }
    }
}

pub struct Client {
    cfg: OdooConfig,
    agent: ureq::Agent,
    currencies: HashMap<i64, Currency>,
    /// Where added stock goes: the first warehouse's stock location.
    location: Option<i64>,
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
        Client { cfg, agent: config.build().into(), currencies: HashMap::new(), location: None }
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

    /// Products matching a scanned code: by barcode, else by internal reference.
    pub fn find(&self, code: &str) -> anyhow::Result<Vec<Product>> {
        for field in ["barcode", "default_code"] {
            let found = self.call(
                "product.product",
                "search_read",
                json!({
                    "domain": [[field, "=", code]],
                    "fields": ["display_name", "barcode", "default_code", "lst_price", "currency_id", "is_storable", "qty_available", "product_tmpl_id"],
                    "limit": 10,
                    // Like the label report: the name without "[reference]".
                    "context": { "display_default_code": false },
                }),
            )?;
            let products: Vec<Product> =
                found.as_array().map(|rows| rows.iter().map(product).collect()).unwrap_or_default();
            if !products.is_empty() {
                return Ok(products);
            }
        }
        Ok(Vec::new())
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
    ///
    /// The stock move is `delta` itself, made by Odoo, not a quantity worked
    /// out here: a sale or another computer changing the stock meanwhile is
    /// neither lost nor overwritten. Odoo applies a count's difference
    /// (`inventory_diff_quantity`) and refuses to when the quantity moved
    /// since it was read; then it is read again and tried again.
    pub fn adjust(&mut self, product_id: i64, delta: f64) -> Result<(f64, f64), AdjustError> {
        let location = self.location().map_err(AdjustError::NotApplied)?;
        let before = self.on_hand(product_id).map_err(AdjustError::NotApplied)?;
        let inventory = json!({ "inventory_mode": true, "inventory_name": "Krakiteque" });
        for _ in 0..3 {
            let here = self.quantity_at(product_id, location).map_err(AdjustError::NotApplied)?;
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
                    let after = self.on_hand(product_id).unwrap_or(before + delta);
                    return Ok((before, after));
                }
                Ok(_) => self.clear_count(quant),
                Err(CallError { answered: true, error }) => {
                    self.clear_count(quant);
                    return Err(AdjustError::NotApplied(error));
                }
                Err(CallError { answered: false, error }) => return Err(AdjustError::Unknown(error)),
            }
        }
        Err(AdjustError::NotApplied(anyhow!("{}", tr("the stock kept changing in Odoo, try again"))))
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
    }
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
    fn errors_are_readable() {
        assert!(describe_error(401, "").contains("API key"));
        assert_eq!(describe_error(500, r#"{"message": "boom"}"#), "Odoo error (HTTP 500): boom");
    }
}
