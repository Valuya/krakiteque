//! Label Station: scan a product, its label comes out of the label printer.
//!
//! Without arguments it opens the window. The options below do the same work
//! from a terminal, for tests and scripts.

// No console window behind the application on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod barcode;
mod config;
mod i18n;
mod label;
mod odoo;
#[cfg(not(windows))]
mod pdf;
mod printer;
mod station;

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;

use config::Config;
use label::LabelData;
use station::Lookup;

const USAGE: &str = "\
label-station                      open the window
label-station --printers           list the printers
label-station --sample FILE.png    draw the test label into a picture
label-station --print-sample       print the test label
label-station --render CODE FILE.png
                                   draw the label of a product, without printing
label-station --print CODE         print the label of a product
label-station --config             show where the settings are kept
label-station --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("label-station: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> anyhow::Result<()> {
    match args {
        [] => app::run(),
        ["--version"] => {
            println!("label-station {}", env!("CARGO_PKG_VERSION"));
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
                Lookup::Found(data) => draw(&data, &cfg, file),
                other => refused(other, code),
            }
        }
        ["--print", code] => {
            let cfg = Config::load()?;
            let mut client = odoo::Client::new(cfg.odoo.clone());
            match station::scan(&mut client, &cfg, code)? {
                Lookup::Found(data) => {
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
    let bitmap = label::render(data, cfg.label.width_mm, cfg.label.height_mm, cfg.label.dpi as f32 / 25.4);
    #[cfg(not(windows))]
    if file.ends_with(".pdf") {
        std::fs::write(file, pdf::single_page(&bitmap, cfg.label.width_mm, cfg.label.height_mm))?;
        return Ok(());
    }
    bitmap.write_png(Path::new(file))
}

fn refused(lookup: Lookup, code: &str) -> anyhow::Result<()> {
    match lookup {
        Lookup::Ambiguous(names) => bail!("several products have the reference {code}: {}", names.join(" · ")),
        _ => bail!("unknown product: {code}"),
    }
}
