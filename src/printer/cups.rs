//! CUPS: the label is handed to `lp` as a PDF of the label's size and printed
//! on the printer's default media, scaled to fit if the two differ.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, bail};

use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::{self, LabelData};
use crate::pdf;

fn lpstat(arg: &str) -> Option<String> {
    // LC_ALL=C: the answers are parsed.
    let output = Command::new("lpstat").arg(arg).env("LC_ALL", "C").stderr(Stdio::null()).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn list() -> Vec<String> {
    lpstat("-e").map(|out| out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

pub fn default_printer() -> Option<String> {
    let out = lpstat("-d")?;
    let name = out.trim().strip_prefix("system default destination:")?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub fn print(printer: &str, data: &LabelData, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    static JOBS: AtomicU32 = AtomicU32::new(0);
    let bitmap = label::render(data, label.width_mm, label.height_mm, label.dpi as f32 / 25.4);
    let document = pdf::single_page(&bitmap, label.width_mm, label.height_mm);
    let path = std::env::temp_dir()
        .join(format!("label-station-{}-{}.pdf", std::process::id(), JOBS.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, document).with_context(|| format!("{}", path.display()))?;

    let output = Command::new("lp")
        .args(["-d", printer, "-n", &copies.to_string(), "-t", "Label Station", "-o", "fit-to-page", "--"])
        .arg(&path)
        .output();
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
