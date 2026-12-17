//! The products' small pictures in the search list. Fetched by a thread of
//! their own, so that picking a product never waits for pictures; kept on
//! disk until the product changes, and in memory while the window is open.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

use eframe::egui;

use crate::config::OdooConfig;
use crate::odoo::{Client, Product};

/// Pictures asked of Odoo at once: the list fills in as they come.
const BATCH: usize = 8;
/// Pictures not shown for this long leave the disk.
const KEEP: Duration = Duration::from_secs(60 * 24 * 3600);

pub struct Thumbnails {
    requests: Sender<(Vec<Want>, OdooConfig)>,
    ready: Receiver<Ready>,
    /// By product: the `stamp` it was fetched for, and its picture (none:
    /// the product has none).
    shown: HashMap<i64, (String, Option<egui::TextureHandle>)>,
    /// Asked for, not back yet.
    pending: HashSet<i64>,
}

pub enum Thumb<'a> {
    Loading,
    Missing,
    Picture(&'a egui::TextureHandle),
}

#[derive(Clone)]
struct Want {
    product_id: i64,
    template_id: i64,
    stamp: String,
}

struct Ready {
    product_id: i64,
    stamp: String,
    image: Option<egui::ColorImage>,
    /// Odoo could not be asked: tried again next time.
    failed: bool,
}

impl Thumbnails {
    pub fn new(ctx: &egui::Context) -> Thumbnails {
        let (requests, wanted) = channel();
        let (sender, ready) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || fetch(wanted, sender, ctx));
        Thumbnails { requests, ready, shown: HashMap::new(), pending: HashSet::new() }
    }

    /// The pictures of these products, in place of those asked before.
    pub fn want(&mut self, products: &[Product], odoo: &OdooConfig) {
        let wants: Vec<Want> = products
            .iter()
            .filter(|p| self.shown.get(&p.id).is_none_or(|(stamp, _)| *stamp != p.stamp))
            .map(|p| Want { product_id: p.id, template_id: p.template_id, stamp: p.stamp.clone() })
            .collect();
        self.pending = wants.iter().map(|w| w.product_id).collect();
        if !wants.is_empty() {
            let _ = self.requests.send((wants, odoo.clone()));
        }
    }

    /// Takes in what the thread fetched.
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(ready) = self.ready.try_recv() {
            self.pending.remove(&ready.product_id);
            if ready.failed {
                continue;
            }
            let texture = ready.image.map(|image| {
                ctx.load_texture(format!("thumbnail-{}", ready.product_id), image, egui::TextureOptions::LINEAR)
            });
            self.shown.insert(ready.product_id, (ready.stamp, texture));
        }
    }

    pub fn get(&self, product_id: i64) -> Thumb<'_> {
        match self.shown.get(&product_id) {
            Some((_, Some(texture))) => Thumb::Picture(texture),
            Some((_, None)) => Thumb::Missing,
            None if self.pending.contains(&product_id) => Thumb::Loading,
            None => Thumb::Missing,
        }
    }

    pub fn loading(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// The thread: the latest list first, from the disk when it can, else from
/// Odoo, a few at a time.
fn fetch(requests: Receiver<(Vec<Want>, OdooConfig)>, ready: Sender<Ready>, ctx: egui::Context) {
    let dir = cache_dir();
    if let Some(dir) = &dir {
        prune(dir);
    }
    let mut client: Option<Client> = None;
    let mut next = None;
    loop {
        let Some(mut request) = next.take().or_else(|| requests.recv().ok()) else { return };
        while let Ok(newer) = requests.try_recv() {
            request = newer;
        }
        let (wants, odoo) = request;
        if client.as_ref().is_none_or(|c| c.config() != &odoo) {
            client = Some(Client::new(odoo));
        }
        let client = client.as_ref().expect("just set");
        let send = |want: &Want, image: Option<egui::ColorImage>, failed: bool| {
            let ready_one = Ready { product_id: want.product_id, stamp: want.stamp.clone(), image, failed };
            ready.send(ready_one).is_ok()
        };
        // A product's picture is its own or its template's: either change
        // makes a new one.
        let mut templates: Vec<i64> = wants.iter().map(|w| w.template_id).collect();
        templates.sort_unstable();
        templates.dedup();
        let stamps = client.template_stamps(&templates).unwrap_or_default();
        let mut missing = Vec::new();
        for want in &wants {
            let template = stamps.get(&want.template_id).map_or("", String::as_str);
            let key = format!("{}-{}", digits(&want.stamp), digits(template));
            let cached = dir.as_ref().and_then(|dir| std::fs::read(file(dir, want.product_id, &key)).ok());
            match cached {
                Some(bytes) => {
                    if !send(want, decode(&bytes), false) {
                        return;
                    }
                }
                None => missing.push((want, key)),
            }
        }
        ctx.request_repaint();
        for batch in missing.chunks(BATCH) {
            if let Ok(newer) = requests.try_recv() {
                next = Some(newer);
                break;
            }
            let ids: Vec<i64> = batch.iter().map(|(want, _)| want.product_id).collect();
            let images: HashMap<i64, Option<Vec<u8>>> = match client.images(&ids) {
                Ok(images) => images.into_iter().collect(),
                Err(_) => {
                    for (want, _) in batch {
                        send(want, None, true);
                    }
                    continue;
                }
            };
            for (want, key) in batch {
                let bytes = images.get(&want.product_id).cloned().flatten();
                if let Some(dir) = &dir {
                    // An empty file: the product has no picture.
                    store(dir, want.product_id, key, bytes.as_deref().unwrap_or_default());
                }
                if !send(want, bytes.as_deref().and_then(decode), false) {
                    return;
                }
            }
            ctx.request_repaint();
        }
    }
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    if bytes.is_empty() {
        return None;
    }
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

fn cache_dir() -> Option<PathBuf> {
    let dir = directories::ProjectDirs::from("be", "Valuya", "krakiteque")?.cache_dir().join("thumbnails");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn file(dir: &Path, product_id: i64, key: &str) -> PathBuf {
    dir.join(format!("{product_id}-{key}"))
}

/// Keeps the picture, in place of the product's older ones.
fn store(dir: &Path, product_id: i64, key: &str, bytes: &[u8]) {
    let start = format!("{product_id}-");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&start) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::write(file(dir, product_id, key), bytes);
}

/// Removes the pictures not fetched for a long time.
fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > KEEP);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// "2026-11-29 11:43:08" → "20261129114308": fit for a file name.
fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_fit_file_names() {
        assert_eq!(digits("2026-11-29 11:43:08"), "20261129114308");
        assert_eq!(digits(""), "");
    }

    #[test]
    fn no_picture_is_none() {
        assert!(decode(&[]).is_none());
        assert!(decode(b"not a picture").is_none());
    }
}
