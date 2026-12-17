//! Embeds the fun-label drawings listed in `assets/fun/fun.toml`, so the
//! program stays a single file. No list, no drawings: the button is hidden.
//! KRAKITEQUE_FUN_DIR, at build time, takes the drawings from another folder.

use std::fmt::Write;
use std::path::Path;

/// The icon in the .exe, which Explorer and the shortcuts show.
#[cfg(windows)]
fn windows_icon() {
    println!("cargo:rerun-if-changed=assets/icon/krakiteque.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon/krakiteque.ico");
        resource.compile().expect("the .exe's icon");
    }
}

#[cfg(not(windows))]
fn windows_icon() {}

#[derive(serde::Deserialize)]
struct List {
    #[serde(default)]
    drawing: Vec<Drawing>,
}

#[derive(serde::Deserialize)]
struct Drawing {
    file: String,
    name_fr: String,
    name_en: String,
    #[serde(default)]
    name_nl: String,
}

fn main() {
    windows_icon();
    println!("cargo:rerun-if-changed=assets/fun");
    println!("cargo:rerun-if-env-changed=KRAKITEQUE_FUN_DIR");
    let dir = match std::env::var_os("KRAKITEQUE_FUN_DIR") {
        Some(dir) => dir.into(),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fun"),
    };
    let list = dir.join("fun.toml");
    println!("cargo:rerun-if-changed={}", list.display());
    let drawings = match std::fs::read_to_string(&list) {
        Ok(text) => toml::from_str::<List>(&text).unwrap_or_else(|e| panic!("{}: {e}", list.display())).drawing,
        Err(_) => Vec::new(),
    };
    let mut code = String::from("pub static DRAWINGS: &[Drawing] = &[\n");
    for d in drawings {
        let file = dir.join(&d.file);
        assert!(file.is_file(), "{} lists {}, which is missing", list.display(), file.display());
        println!("cargo:rerun-if-changed={}", file.display());
        writeln!(
            code,
            "    Drawing {{ name_fr: {:?}, name_en: {:?}, name_nl: {:?}, png: include_bytes!({:?}) }},",
            d.name_fr,
            d.name_en,
            if d.name_nl.is_empty() { &d.name_en } else { &d.name_nl },
            file.display().to_string()
        )
        .unwrap();
    }
    code.push_str("];\n");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("fun.rs");
    std::fs::write(out, code).unwrap();
}
