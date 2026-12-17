//! CUPS: the label is handed to `lp` as a PDF of the label's size and printed
//! on the printer's default media, scaled to fit if the two differ.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, bail};

use super::{Paper, media};
use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::Artwork;
use crate::pdf;

fn lpstat(arg: &str) -> Option<String> {
    // LC_ALL=C: the answers are parsed.
    let output = Command::new("lpstat").arg(arg).env("LC_ALL", "C").stderr(Stdio::null()).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn list() -> Vec<String> {
    lpstat("-e")
        .map(|out| out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
        .unwrap_or_default()
}

pub fn default_printer() -> Option<String> {
    let out = lpstat("-d")?;
    let name = out.trim().strip_prefix("system default destination:")?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Page sizes of the printer's driver, and whether it takes custom sizes.
fn page_sizes(printer: &str) -> (Vec<String>, bool) {
    let Ok(output) =
        Command::new("lpoptions").args(["-p", printer, "-l"]).env("LC_ALL", "C").stderr(Stdio::null()).output()
    else {
        return (Vec::new(), false);
    };
    let text = String::from_utf8_lossy(&output.stdout);
    // "PageSize/Media Size: w81h252 *w162h90 Custom.WIDTHxHEIGHT"
    let Some(line) = text.lines().find(|l| l.starts_with("PageSize/") || l.starts_with("PageSize:")) else {
        return (Vec::new(), false);
    };
    let values = line.split_once(':').map_or("", |(_, v)| v);
    let mut sizes = Vec::new();
    let mut custom = false;
    for value in values.split_whitespace().map(|v| v.trim_start_matches('*')) {
        if value.starts_with("Custom.") {
            custom = true;
        } else {
            sizes.push(value.to_string());
        }
    }
    (sizes, custom)
}

pub fn papers(printer: &str) -> Vec<(String, (f32, f32))> {
    let (sizes, _) = page_sizes(printer);
    sizes
        .into_iter()
        .filter_map(|s| media::cups_size(&s).filter(|size| super::is_label(*size)).map(|size| (s, size)))
        .collect()
}

pub fn paper(printer: &str, label: &LabelConfig) -> Paper {
    let (sizes, custom) = page_sizes(printer);
    if !label.paper.is_empty() && sizes.contains(&label.paper) {
        return Paper::Label(label.paper.clone());
    }
    let wanted = (label.width_mm, label.height_mm);
    match sizes.into_iter().find(|s| media::cups_size(s).is_some_and(|size| media::same_size(size, wanted))) {
        Some(name) => Paper::Label(name),
        None if custom => Paper::Custom,
        None => Paper::Default,
    }
}

pub fn print(printer: &str, art: &dyn Artwork, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    static JOBS: AtomicU32 = AtomicU32::new(0);
    let bitmap = art.render(label.width_mm, label.height_mm, label.dpi as f32 / 25.4, label.style());
    let document = if label.rotate {
        pdf::single_page(&bitmap.rotated(), label.height_mm, label.width_mm)
    } else {
        pdf::single_page(&bitmap, label.width_mm, label.height_mm)
    };
    let path = std::env::temp_dir().join(format!(
        "krakiteque-{}-{}.pdf",
        std::process::id(),
        JOBS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, document).with_context(|| format!("{}", path.display()))?;

    let mut lp = Command::new("lp");
    lp.args(["-d", printer, "-n", &copies.to_string(), "-t", "Krakiteque", "-o", "fit-to-page"]);
    match paper(printer, label) {
        Paper::Label(name) => {
            lp.arg("-o").arg(format!("PageSize={name}"));
        }
        Paper::Custom => {
            lp.arg("-o").arg(format!("PageSize=Custom.{}x{}mm", label.width_mm, label.height_mm));
        }
        Paper::Default => {}
    }
    super::report(format!("CUPS, {}", lp.get_args().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ")));
    let output = lp.arg("--").arg(&path).output();
    // lp has copied the file into the spool by the time it returns.
    let _ = std::fs::remove_file(&path);
    let output = output.context(tr("cannot run lp (is CUPS installed?)"))?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

pub fn alert() {
    // Best effort: the desktop's error sound, when the tool is there.
    let _ = Command::new("canberra-gtk-play")
        .args(["-i", "dialog-error"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
