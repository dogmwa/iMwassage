//! Puts the Mac app inside the server when it was built first, so that both always go together.
use std::{env, fs, path::Path};

fn main() {
    let app = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../mac/build/iMwassage.dmg");
    println!("cargo::rerun-if-changed={}", app.display());
    let code = match app.canonicalize() {
        Ok(p) => format!("Some(include_bytes!({:?}))", p.display().to_string()),
        Err(_) => "None".into(),
    };
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("app.rs"), code).unwrap();
}
