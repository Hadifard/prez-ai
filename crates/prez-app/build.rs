// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! - With `PREZ_EMBED_CLI=<path to prez.exe>`, that file is built into the app,
//!   which makes `prez-app.exe` a one-file installer (the release's
//!   PREZ-Setup-*.exe). Without it nothing is embedded.
//! - On Windows: the PREZ icon and version details go into the executable.

use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dst = out.join("prez-cli.bin");
    println!("cargo:rerun-if-env-changed=PREZ_EMBED_CLI");
    match env::var("PREZ_EMBED_CLI") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            fs::copy(&p, &dst).unwrap_or_else(|e| panic!("PREZ_EMBED_CLI={p}: {e}"));
        }
        _ => fs::write(&dst, b"").unwrap(),
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../../assets/prez.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/prez.ico")
            .set("ProductName", "PREZ")
            .set("FileDescription", "PREZ - token-saving output compression for AI coding agents")
            .set("CompanyName", "Hadi Sarhangi Fard")
            .set("LegalCopyright", "Copyright (c) 2026 Hadi Sarhangi Fard. MIT License. github.com/Hadifard/prez-ai");
        res.compile().expect("Windows resources (icon, version)");
    }
}
