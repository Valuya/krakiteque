# Krakiteque — Odoo store product labels, in one scan

A desktop GUI that prints price labels for shops running on Odoo. Scan a
product: its label comes out of the label printer at once, with its barcode,
name, reference and price from Odoo. For Windows and Linux, with Odoo 19 or
later.

## Features

- **Scan → label**: printed at once, no dialog, on the roll's own paper.
- **Stock**: shown on each scan, added for new goods, undone in one click.
- **Stock journal**: every scan and change, by product, with undo.
- **Search**: by name, brand, reference, category or price, with pictures.
- **Barcodes**: one for products that have none, saved in Odoo.
- **Fun labels**: children pick a drawing and add their name.

## Screenshots

| Scan, stock added | Stock journal |
| --- | --- |
| <img src="docs/screens/stock/1-ajout.png" width="400"> | <img src="docs/screens/stock/5-journal.png" width="400"> |
| **Search by name** | **New barcode** |
| <img src="docs/screens/search/1-plusieurs-resultats.png" width="400"> | <img src="docs/screens/search/5-nouveau-code-barres.png" width="400"> |

## Install

### Ubuntu

```sh
curl -fsSL https://raw.githubusercontent.com/Valuya/krakiteque/main/install/install.sh | sh
```

This puts `krakiteque` in `~/.local/bin` and adds "Krakiteque" to the
applications menu. Running it again updates. From a checkout,
`install/install.sh --local` builds and installs that code instead (needs
[Rust](https://rustup.rs)).

### Windows

In PowerShell (no administrator rights needed):

```powershell
irm https://raw.githubusercontent.com/Valuya/krakiteque/main/install/install.ps1 | iex
```

This downloads the program into `%LOCALAPPDATA%\Programs\Krakiteque`, adds an
"Krakiteque" shortcut on the desktop and in the Start menu, and starts
it. Running it again updates. It is one line to paste, so it can be done over
any remote session, or dictated.

Alternatively, download `krakiteque-windows-x86_64.exe` from the
[latest release](https://github.com/Valuya/krakiteque/releases/latest) and
run it from anywhere: it is a single file with nothing to install. Windows may
warn about an unknown publisher (the program is not signed): "More info" → "Run
anyway".

> While the repository is private, the two one-liners cannot download anything.
> Use `gh release download --repo Valuya/krakiteque` instead, or send the
> `.exe` over.

## Set up

1. **The printer.** Install it as usual, with its maker's driver. Krakiteque
   picks the driver's paper of the label's size by itself (for a Dymo
   LabelWriter: "11354 Multi-Purpose", 57 × 32 mm) and says so under the
   printer list; if the driver has none, it prints on the printer's default
   paper, scaled, and says that instead. On Ubuntu, the Dymo driver with that
   paper is `sudo apt install printer-driver-dymo` (CUPS's own generic Dymo
   driver lacks it).
2. **Odoo.** Open *Settings* in the window and fill in:
   - *Odoo address*, e.g. `https://www.example.com`;
   - *API key*: in Odoo, *My profile → Account security → New API key*. The
     user only needs to read products;
   - *Language of the names*, e.g. `fr_BE`, if labels should not be in the
     language of the key's user;
   - *Database* only when the server hosts several.

   *Save and test* answers with the number of products it can see.
3. **Pick the printer** in the list (a printer whose name looks like a label
   printer is preselected) and *Print a test label*.

Then scan. Keep the window in front: the scan field takes the keyboard whenever
nothing else is being typed in.

The settings live in a `config.toml` whose path is shown under *Settings* (and
by `krakiteque --config`); it holds the API key, so it is readable by its
owner only. Things the window does not show can be changed there:

```toml
printer = "DYMO LabelWriter 450"
copies = 1
auto_print = true

[odoo]
url = "https://www.example.com"
database = ""
api_key = "…"
lang = "fr_BE"
barcode_prefix = "045"   # the barcodes Krakiteque makes: see Barcodes

[label]
width_mm = 57.0          # another size keeps the same design, scaled
height_mm = 32.0
dpi = 300                # Linux only; Windows uses the printer's resolution
decimal_separator = ","
```

## Using it

- The window waits for a barcode scanner (it types like a keyboard and ends with
  Enter). The scanned code is looked up in Odoo, by barcode (the product's own
  or one of its extra ones), else by internal reference; else its words are
  searched in the names, and the products found are listed to pick from (see
  [Search](#search)).
- The label is printed straight away on the chosen printer, on the paper size
  that printer is set up for: no print dialog, no PDF to open.
- The label is Odoo's own Dymo product label (57 × 32 mm, Dymo 11354): barcode
  and digits, product name, internal reference, price with small cents. It is
  drawn by the application, so a label takes a fraction of a second.
- *Print automatically* (on by default): off, a scan shows the label first and
  Enter or the *Print* button prints it.
- Printer and number of labels per scan are remembered.
- Each click on *Print* queues one more job: click five times, get five.
- Settings: the roll's paper, picked in a sorted list where typing a number
  finds it (it also sets the label's size); the shop's logo at the bottom left
  of the label, as an option. The last labels are
  listed, each with a button to print it again. An unknown code shows in red
  and beeps.
- The stock in Odoo shows after each scan; for new goods, an option adds it
  too (see [Stock](#stock)), with a journal where each change can be undone.
- A product without its code is found by name, brand, reference, category or
  price, with its picture; a product without a barcode gets one of the shop's
  own (see [Barcodes](#barcodes)).
- One program, Windows and Linux, in French or English after the system.

## How it prints

- **Windows**: through the Windows spooler (GDI), at the printer's own
  resolution, on the driver's paper of the label's size (else the paper of its
  printing preferences). If the driver holds the
  label the other way round, the label is turned; if the printable area is a bit
  smaller than the label, it is shrunk to fit, never enlarged.
- **Linux**: a PDF of exactly the label's size goes to CUPS (`lp -o
  fit-to-page`), on the driver's page size of the label's size (`PageSize=w162h90`
  for a Dymo 11354), else a custom size, else the default media.

Barcodes follow Odoo: EAN-13 / EAN-8 when the check digit is right, Code 128
otherwise. Each bar is a whole number of printer dots wide, so the edges stay
sharp. A product without barcode gets a label without one.

The price is the product's sales price (`lst_price`), as on Odoo's label
printed without a pricelist.

## Fun labels

For the children who come to the shop: the *★ Fun label* button opens a
window where they pick a drawing, may type their first name, and print it.
The label shows the drawing as large as it fits, with the name under it, and
the window shows it exactly as it will come out.

The drawings live in `assets/fun/`, listed in `assets/fun/fun.toml`, and are
built into the program:

```toml
[[drawing]]
file = "dino.png"          # black on white (or transparent); greys are
name_fr = "Dino"           # thresholded, colours turned to grey first
name_en = "Dino"
source = "where it comes from"
license = "own"
```

To add one, drop the PNG there, add its entry, and release. Without
`fun.toml` the button is not shown.

## Stock

After each scan, a band under the result says what the scan did to the stock
in Odoo, as a sum, with the one button that does the opposite:

- *Stock: 3, unchanged* — **+ Add 2 to the stock (3 → 5)**;
- *✔ Stock added: 3 + 2 = 5* — **↩ Undo: take off 2 (5 → 3)**;
- *↩ Addition undone, stock: 5 − 2 = 3* — **↻ Redo the addition: +2 (3 → 5)**.

The *Add to the stock at each scan* box, for new goods, makes every scan add
as many items as labels per scan. It is unticked at each start, on purpose.

Adding starts from 0 when the stock is negative: −3, plus 2 new items, gives 2
(*0 + 2 = 2 (was −3)*); undoing it puts −3 back.

Each change is an inventory adjustment in the first warehouse's stock
location: one stock move, visible in Odoo's moves history, whose reference is
*Krakiteque* and six letters of its own. Odoo makes the move itself, and
refuses it when the stock moved since it was read (then it is tried again), so
two computers adding at once both count. When Odoo does not answer, Krakiteque
looks for the move by its reference until it knows whether it was made: the
line stays amber, without a button, meanwhile. The API key's user needs the
Inventory user right. Products whose
stock Odoo does not track show *stock not tracked* and have no button.

*☰ Stock journal* lists, over a period picked with buttons (1 h, 8 h by
default, 24 h, 7 days, 30 days, all), each product whose stock the period
changed, with what it did (one click also shows the scans that changed
nothing): scanning A, B, then A again shows A with both
scans added up. One button per product undoes what the period added, or adds
what it scanned when it added nothing; *Detail* unfolds each scan. Ten
products a page. The journal is kept next to the settings
(`stock-journal.jsonl`, one JSON line per scan or change), so it outlives the
window, on each computer.

## Search

Typing words in the scan field instead of a code (*cagoule beige*), or
scanning a code no product has, searches the words in the products' names,
references, barcodes and brands: every word must be found. The products found
open in the search window; a click on one does exactly what scanning it would
have done (label shown or printed, stock band, journal line). A reference
shared by several products opens the same list. When nothing is found, the red
*Unknown product* card has a *Search for the product by name* button.

*🔍 Search by name*, next to the scan field, opens the same window empty. Besides
the words: brand (when Odoo has a brand module), reference, category (with
its subcategories), price range, and *Only products without a barcode*. Forty
products at most are listed, with the count of all those found, sorted by name,
newest or last updated first, cheapest or dearest first.

The price range is typed, or set on the slider under it, from 0 to the highest
price of the catalogue: its two handles and the two fields follow each other
(an end left empty: no limit). Letting a handle go searches.

*More criteria* opens the others, with the count of those in use:

- **Added** and **Updated**: the last 1, 3, 7, 31 or 365 days, or from one date
  to another (both included), typed (`17/12/2026`, `17-12-26`, `17/12`) or
  picked in a calendar;
- **Stock**: in stock, out of stock, negative (products whose stock Odoo tracks);
- **At the till** (yes or no), **On the website** (yes or no), **Supplier**
  (suggested as you type, like brands), each only when that Odoo has it: the
  point of sale, the website shop, supplier prices;
- **Archived** products: hidden, only them, or shown too.

The brand field suggests brands as you type, case and accents aside: those the
text starts first, then those with a word it starts, then any holding it. Pick
one with a click, or with ↓ ↑ and Enter: it searches at once; Escape closes the
list. Only brands some product has are suggested. Odoo itself has no brand:
Krakiteque uses the first many-to-one field it finds, `brand_id` (a shop's own
module, such as `valuya_product_brand`, whose brands are contacts) or
`product_brand_id` (the community's `product_brand`), and goes without a brand
field when there is neither.

The pictures are Odoo's small product pictures, fetched in the background
(picking a product never waits for them) and kept on disk until the product
changes, in the cache folder (`~/.cache/krakiteque/thumbnails` on Linux,
`%LOCALAPPDATA%\Valuya\krakiteque\cache\thumbnails` on Windows). Those unused
for two months are removed.

## Barcodes

A product without a barcode shows a warning above its label, with **✚ Generate
a barcode**. A product that has one gets a *✚ New barcode…* button under its
label, to either:

- **add a second barcode**: an extra *unit barcode* in Odoo, so both codes find
  the product (Odoo's own scanning, the till, and Krakiteque);
- **replace the barcode**: the old one no longer finds the product.

The *Barcode prefix* of the settings (*Settings › Odoo*) picks the kind of
barcode made:

- **digits**, `045` by default: a standard EAN-13 of GS1's in-company range,
  the prefix, a number, and the EAN check digit: `0450000001239`. Only 040 and
  045 to 049 are taken (up to six digits, e.g. `0451`): Odoo's default
  nomenclature reads 041 to 044 as cashiers, customers and coupons, 2… as
  weighed or priced goods, and other numbers belong to real brands;
- **letters**, e.g. `SHOP`: the shop's own, printed as Code 128: the prefix, a
  six-digit number, `X`, and two check digits that make the number plus them
  a multiple of 97: `SHOP000123X71`;
- empty: no barcodes made.

The number follows the highest one Odoo already has with that prefix (archived
products and extra barcodes included; for letters, numbers typed by hand with
fewer digits too), and the code is checked as unused before it is written. The
label then shows with the new barcode, ready to print. Making barcodes needs
an API key whose user may edit products.

Some scanners read an EAN-13 starting with 0 as a 12-digit UPC-A: a 12-digit
code that finds nothing is looked up again with a leading 0.

## Command line

```
krakiteque                      open the window
krakiteque --printers           list the printers
krakiteque --sample FILE.png    draw the test label into a picture
krakiteque --print-sample       print the test label
krakiteque --render CODE FILE.png
                                   draw the label of a product, without printing
krakiteque --print CODE         print the label of a product
krakiteque --config             show where the settings are kept
krakiteque --version
```

`--sample` and `--render` also take a `.pdf` name on Linux: the very document
handed to CUPS. On Windows the release build has no console: these print
nothing there, but still do their work.

For trials: `KRAKITEQUE_DRY_RUN=1` does everything but send the label to the
printer; `KRAKITEQUE_LANG=fr` or `en` forces the language;
`KRAKITEQUE_CONFIG=path` uses another settings file. To check the window:
`KRAKITEQUE_SCAN=CODE` scans a code at start-up, `KRAKITEQUE_FUN=2:Zoé` opens
the fun-label window with the second drawing and that name, and
`KRAKITEQUE_SNAPSHOT=file.png` saves a picture of the window after a few
seconds, then quits; `KRAKITEQUE_ADD_STOCK=1` ticks *Add to the stock*,
`KRAKITEQUE_FIX=1` clicks the scan's stock button once, and
`KRAKITEQUE_JOURNAL=1` opens the journal; `KRAKITEQUE_SEARCH=words` opens
the search window on these words (`KRAKITEQUE_BRAND=text` also types that in
the brand field, `KRAKITEQUE_CRITERIA=price:5-25;more:7;calendar` sets those
criteria, opens the first calendar and searches), `KRAKITEQUE_NEW_BARCODE=open` opens the
barcode window on the label scanned with `KRAKITEQUE_SCAN` (`add` or `replace`
also clicks that button: on a test Odoo). At build time, `KRAKITEQUE_FUN_DIR=folder` takes the
drawings from another folder than `assets/fun/`.

## Develop

```sh
cargo test
cargo run
cargo check --target x86_64-pc-windows-msvc   # the Windows code, from Linux
```

`src/label.rs` draws the labels, `src/fun.rs` holds the drawings,
`src/printer/` holds the two ways to print,
`src/odoo.rs` talks to Odoo's JSON-2 API, `src/app.rs` is the window,
`src/app/search.rs` its search window (`src/app/thumbnails.rs` the pictures)
and `src/app/new_barcode.rs` its barcode window (`src/own_barcode.rs` the barcodes it makes).

To release: bump `version` in `Cargo.toml`, tag `vX.Y.Z` and push the tag. The
*Build* workflow publishes the Windows and Linux binaries the installers fetch.

The labels are set in [Lato](assets/fonts/OFL.txt) (SIL Open Font License).
