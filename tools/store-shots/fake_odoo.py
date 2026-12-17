"""A tiny stand-in for Odoo's JSON-2 API, with a made-up shop, for Store screenshots."""
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

P = [  # id, barcode, ref, price, brand, names en/fr/nl, stock
    (1, "5410000000011", "LMP-OAK", 49.0, "Nordlys", ("Oak table lamp", "Lampe de table en chêne", "Eikenhouten tafellamp"), 3),
    (2, "5410000000028", "MUG-BLU", 14.5, "Terra", ("Blue stoneware mug", "Tasse en grès bleu", "Blauwe stenen mok"), 12),
    (3, "5410000000035", "CUSH-LIN", 32.0, "Linnen & Co", ("Linen cushion, sage", "Coussin en lin, sauge", "Linnen kussen, salie"), 0),
    (4, "5410000000042", "CNDL-FIG", 22.9, "Terra", ("Scented candle, fig", "Bougie parfumée, figue", "Geurkaars, vijg"), 7),
    (5, "5410000000059", "BSK-SEA", 38.0, "Nordlys", ("Seagrass basket", "Panier en jonc de mer", "Mand van zeegras"), 5),
    (6, "5410000000066", "MUG-GRN", 14.5, "Terra", ("Green stoneware mug", "Tasse en grès vert", "Groene stenen mok"), 9),
]
stock = {p[0]: float(p[6]) for p in P}
BRANDS = {name: i + 1 for i, name in enumerate(sorted({p[4] for p in P}))}
LI = {"en": 0, "fr": 1, "nl": 2}

def row(p, lang):
    return {"id": p[0], "display_name": p[5][LI.get(lang, 0)], "barcode": p[1], "default_code": p[2], "lst_price": p[3],
            "currency_id": [1, "EUR"], "is_storable": True, "qty_available": stock[p[0]], "product_tmpl_id": [p[0], ""],
            "write_date": "2026-12-01 10:00:00", "brand_id": [BRANDS[p[4]], p[4]], "uom_id": [1, "Units"], "image_128": False}

def match(p, lang, dom):
    ok = []
    for t in dom:
        if not isinstance(t, list):
            continue
        f, op, v = t
        val = {"barcode": p[1], "default_code": p[2], "name": p[5][LI.get(lang, 0)], "brand_id.name": p[4],
               "brand_id": BRANDS[p[4]]}.get(f)
        if f == "id":
            ok.append(p[0] == v if op == "=" else p[0] in v)
        elif val is None:
            ok.append(False)
        elif op == "=":
            ok.append(val == v)
        else:
            ok.append(str(v).lower() in val.lower())
    if not ok:
        return True
    return any(ok) if "|" in dom else all(ok)

quants = {}
class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_POST(self):
        _, _, _, model, method = self.path.split("/")
        a = json.loads(self.rfile.read(int(self.headers["Content-Length"])) or b"{}")
        lang = ((a.get("context") or {}).get("lang") or LANG)[:2]
        r = None
        if model == "product.product":
            if method == "search_count": r = len(P)
            elif method == "fields_get":
                r = {"brand_id": {"type": "many2one"}, "is_storable": {"type": "boolean"}, "qty_available": {"type": "float"}}
            elif method == "search_read":
                r = [row(p, lang) for p in P if match(p, lang, a.get("domain", []))][: a.get("limit") or 99]
            elif method == "read": r = [row(p, lang) for p in P if p[0] in a["ids"]]
        elif model == "product.uom": r = []
        elif model == "product.category": r = [{"id": 1, "complete_name": "All"}]
        elif model == "res.currency": r = [{"id": 1, "symbol": "€", "position": "after", "decimal_places": 2}]
        elif model == "stock.warehouse": r = [{"lot_stock_id": [8, "WH/Stock"]}]
        elif model == "product.template" and method == "formatted_read_group":
            r = [{"brand_id": [i, name], "__count": sum(p[4] == name for p in P)} for name, i in BRANDS.items()]
        elif model == "product.template" and method == "search_read":
            r = [{"id": 1, "list_price": max(p[3] for p in P)}]
        elif model == "product.template": r = [{"id": i, "write_date": "2026-12-01 10:00:00"} for i in a["ids"]]
        elif model == "stock.quant":
            if method == "search_read":
                dom = a.get("domain", [])
                pid = next((t[2] for t in dom if isinstance(t, list) and t[0] == "product_id"), None)
                r = [{"quantity": stock.get(pid, 0), "inventory_quantity_set": False}]
            elif method == "create":
                v = a["vals_list"][0]; q = len(quants) + 1; quants[q] = [v["product_id"], 0]; r = [q]
            elif method == "write":
                quants[a["ids"][0]][1] = a["vals"].get("inventory_diff_quantity", 0); r = True
            elif method == "action_apply_inventory":
                pid, d = quants[a["ids"][0]]; stock[pid] += d; r = None
        elif model in ("stock.move", "stock.move.line"): r = []
        body = json.dumps(r).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(body)

LANG = sys.argv[2] if len(sys.argv) > 2 else "en"
ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
