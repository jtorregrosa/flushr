//! Generates `OUT_DIR/embedded.rs`: a sorted table of every `cleaners/*.xml` file (vendored
//! BleachBit corpus) and `rules/*.xml` file (authored by flushr), embedded with `include_str!` so
//! nothing is read from disk at runtime.

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// Folders whose `*.xml` files are embedded.
const FOLDERS: [&str; 2] = ["cleaners", "rules"];

/// Vendored BleachBit files flushr does not ship. They stay in `cleaners/` so the upstream
/// sync keeps a clean diff. `deepscan.xml` is replaced by the Projects and Leftover files
/// sources (docs/spikes/developer-cleaners.md §5b).
const RETIRED: [&str; 1] = ["deepscan.xml"];

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR")?);

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for folder in FOLDERS {
        println!("cargo:rerun-if-changed={folder}");
        let dir = manifest.join(folder);
        for entry in fs::read_dir(&dir)? {
            let name = entry?
                .file_name()
                .into_string()
                .map_err(|_| "non UTF-8 file name")?;
            if !Path::new(&name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
                || RETIRED
                    .iter()
                    .any(|retired| retired.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            if files
                .iter()
                .any(|(existing, _)| existing.eq_ignore_ascii_case(&name))
            {
                return Err(format!("rule file `{name}` exists in more than one folder").into());
            }
            let path = dir.join(&name);
            files.push((name, path));
        }
    }
    files.sort();

    let mut out = String::from(
        "/// Embedded rule files as `(file name, contents)`, sorted by name.\n\
         pub(crate) static FILES: &[(&str, &str)] = &[\n",
    );
    for (name, path) in &files {
        let path = path.display().to_string();
        writeln!(out, "    ({name:?}, include_str!({path:?})),")?;
    }
    out.push_str("];\n");

    let dest = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?).join("embedded.rs");
    fs::write(dest, out)?;
    Ok(())
}
