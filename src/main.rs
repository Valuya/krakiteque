//! Krakiteque: scan a product, its label comes out of the label printer.
//!
//! Without arguments it opens the window. The options below do the same work
//! from a terminal, for tests and scripts.

// No console window behind the application on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod barcode;
mod config;
mod fun;
mod i18n;
mod journal;
mod label;
mod odoo;
mod own_barcode;
#[cfg(not(windows))]
mod pdf;
mod printer;
mod station;

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;

use config::Config;

/// The application's icon (assets/icon/krakiteque.svg, drawn at 256 px).
pub const ICON: &[u8] = include_bytes!("../assets/icon/krakiteque.png");
use label::LabelData;
use station::Lookup;

const USAGE: &str = "\
krakiteque                      open the window
krakiteque --printers           list the printers
krakiteque --sample FILE.png    draw the test label into a picture
krakiteque --print-sample       print the test label
krakiteque --render CODE FILE.png
                                   draw the label of a product, without printing
krakiteque --print CODE         print the label of a product
krakiteque --config             show where the settings are kept
krakiteque --icon FILE.png      write the application's icon (for menus)
krakiteque --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("krakiteque: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> anyhow::Result<()> {
    match args {
        [] => app::run(),
        ["--version"] => {
            println!("krakiteque {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--icon", file] => {
            std::fs::write(file, ICON)?;
            Ok(())
        }
        ["--config"] => {
            println!("{}", config::path().display());
            Ok(())
        }
        ["--printers"] => {
            let default = printer::default_printer();
            for name in printer::list() {
                let mark = if Some(&name) == default.as_ref() { " (default)" } else { "" };
                println!("{name}{mark}");
            }
            Ok(())
        }
        ["--sample", file] => {
            let cfg = Config::load()?;
            draw(&LabelData::sample(), &cfg, file)
        }
        ["--print-sample"] => {
            let cfg = Config::load()?;
            printer::print(&cfg.printer, &LabelData::sample(), &cfg.label, 1)
        }
        ["--render", code, file] => {
            let cfg = Config::load()?;
            let mut client = odoo::Client::new(cfg.odoo.clone());
            match station::lookup(&mut client, &cfg, code)? {
                Lookup::Found(data, _) => draw(&data, &cfg, file),
                other => refused(other, code),
            }
        }
        ["--print", code] => {
            let cfg = Config::load()?;
            let mut client = odoo::Client::new(cfg.odoo.clone());
            match station::scan(&mut client, &cfg, code)? {
                Lookup::Found(data, _) => {
                    println!("{} × {}", cfg.copies, data.name);
                    Ok(())
                }
                other => refused(other, code),
            }
        }
        _ => bail!("unknown arguments\n{USAGE}"),
    }
}

/// Writes the label as a picture, or, for a `.pdf` name, as the very document
/// handed to CUPS.
fn draw(data: &LabelData, cfg: &Config, file: &str) -> anyhow::Result<()> {
    let bitmap =
        label::render(data, cfg.label.width_mm, cfg.label.height_mm, cfg.label.dpi as f32 / 25.4, cfg.label.style());
    #[cfg(not(windows))]
    if file.ends_with(".pdf") {
        std::fs::write(file, pdf::single_page(&bitmap, cfg.label.width_mm, cfg.label.height_mm))?;
        return Ok(());
    }
    bitmap.write_png(Path::new(file))
}

fn names(products: &[odoo::Product]) -> String {
    products.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(" · ")
}

fn refused(lookup: Lookup, code: &str) -> anyhow::Result<()> {
    match lookup {
        Lookup::Ambiguous(products) => bail!("several products have the reference {code}: {}", names(&products)),
        Lookup::Candidates(products, _) => bail!("no product has the code {code}; by name: {}", names(&products)),
        _ => bail!("unknown product: {code}"),
    }
}
