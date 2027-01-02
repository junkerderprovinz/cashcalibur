//! Hands the locked versions of the crates the app names to the code.

use std::{env, fs, path::Path};

fn main() {
    let lock = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    println!("cargo:rerun-if-changed=build.rs");
    let text = fs::read_to_string(&lock).expect("read Cargo.lock").replace("\r\n", "\n");
    for (crate_name, variable) in [("argon2", "ARGON2"), ("aws-lc-rs", "AWS_LC_RS"), ("chacha20poly1305", "CHACHA20POLY1305")] {
        let begins = format!("name = \"{crate_name}\"\nversion = \"");
        let version = text.split_once(&begins).and_then(|(_, rest)| rest.split_once('"')).expect("find the crate in Cargo.lock").0;
        println!("cargo:rustc-env={variable}_VERSION={version}");
    }
}
