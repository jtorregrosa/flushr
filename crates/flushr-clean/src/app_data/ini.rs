//! Removing sections or parameters from INI files, line by line, so
//! comments, other sections and line endings stay as they were.

/// Removes `[section]` entirely, or only its `parameter` lines (matched
/// case-insensitively). Returns the new text, or `None` when nothing matched.
pub(super) fn remove(text: &str, section: &str, parameter: Option<&str>) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = header(trimmed) {
            inside = name == section;
            if inside && parameter.is_none() {
                changed = true;
                continue;
            }
        } else if inside {
            let drop = match parameter {
                None => true,
                Some(parameter) => {
                    key(trimmed).is_some_and(|key| key.eq_ignore_ascii_case(parameter))
                }
            };
            if drop {
                changed = true;
                continue;
            }
        }
        out.push_str(line);
    }
    changed.then_some(out)
}

fn header(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']').map(str::trim)
}

fn key(line: &str) -> Option<&str> {
    if line.starts_with(';') || line.starts_with('#') {
        return None;
    }
    let end = line.find(['=', ':'])?;
    Some(line[..end].trim())
}

#[cfg(test)]
mod tests {
    use super::remove;

    const VLC: &str = "; VLC settings\r\n[General]\r\nfiledialog-path=C:\\Videos\r\nother=1\r\n\r\n[RecentsMRL]\r\nlist=a, b\r\ntimes=0, 0\r\n[OpenDialog]\r\nnetMRL=x\r\n";

    #[test]
    fn removes_one_parameter() {
        let edited = remove(VLC, "General", Some("FileDialog-Path")).unwrap();
        assert_eq!(
            edited,
            "; VLC settings\r\n[General]\r\nother=1\r\n\r\n[RecentsMRL]\r\nlist=a, b\r\ntimes=0, 0\r\n[OpenDialog]\r\nnetMRL=x\r\n"
        );
    }

    #[test]
    fn removes_a_whole_section() {
        let edited = remove(VLC, "RecentsMRL", None).unwrap();
        assert_eq!(
            edited,
            "; VLC settings\r\n[General]\r\nfiledialog-path=C:\\Videos\r\nother=1\r\n\r\n[OpenDialog]\r\nnetMRL=x\r\n"
        );
    }

    #[test]
    fn nothing_matched() {
        assert_eq!(remove(VLC, "Missing", None), None);
        assert_eq!(remove(VLC, "General", Some("nope")), None);
        assert_eq!(remove(VLC, "general", None), None);
    }
}
