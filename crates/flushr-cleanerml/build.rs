//! Generates `OUT_DIR/embedded.rs`: a sorted table of every `cleaners/*.xml` file, embedded
//! with `include_str!` so nothing is read from disk at runtime.

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR")?);
    let dir = manifest.join("cleaners");
    println!("cargo:rerun-if-changed=cleaners");

    let mut names = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| "non UTF-8 file name")?;
        if Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        {
            names.push(name);
        }
    }
    names.sort();

    let mut out = String::from(
        "/// Embedded rule files as `(file name, contents)`, sorted by name.\n\
         pub(crate) static FILES: &[(&str, &str)] = &[\n",
    );
    for name in &names {
        let path = dir.join(name).display().to_string();
        writeln!(out, "    ({name:?}, include_str!({path:?})),")?;
    }
    out.push_str("];\n");

    let dest = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?).join("embedded.rs");
    fs::write(dest, out)?;
    Ok(())
}
