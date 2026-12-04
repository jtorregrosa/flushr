//! Expansion of rule path templates into concrete paths.

use std::collections::HashMap;

use flushr_core::rules::{PathTemplate, Segment};

use crate::env::Environment;

/// Values of the cleaner variables in scope, already resolved on this machine.
pub(crate) type VarValues = HashMap<String, Vec<String>>;

/// One concrete result of expanding a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expanded {
    /// The path with every reference substituted, backslash-separated.
    pub(crate) path: String,
    /// The same path as a glob pattern: substituted text is escaped so only the rule's own
    /// text can contain wildcards.
    pub(crate) pattern: String,
}

/// Why a template could not be expanded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ExpandError {
    #[error("environment variable `%{0}%` is not defined")]
    UndefinedEnv(String),
    #[error("`{0}` is not an absolute path")]
    NotAbsolute(String),
}

enum Key<'a> {
    Var(&'a str),
    Env(&'a str),
}

/// Expands a file-system `template` to one path per combination of variable and environment
/// values.
///
/// A cleaner variable with no values yields no paths (and no error). Every result is
/// normalized and must be absolute.
pub(crate) fn expand(
    template: &PathTemplate,
    vars: &VarValues,
    env: &Environment,
) -> Result<Vec<Expanded>, ExpandError> {
    let expanded = expand_text(template, vars, env)?;
    if let Some(relative) = expanded.iter().find(|e| !is_absolute(&e.path)) {
        return Err(ExpandError::NotAbsolute(relative.path.clone()));
    }
    Ok(expanded)
}

/// Like [`expand`] but without requiring absolute results: for variable values (which may be
/// path fragments) and registry key paths.
pub(crate) fn expand_text(
    template: &PathTemplate,
    vars: &VarValues,
    env: &Environment,
) -> Result<Vec<Expanded>, ExpandError> {
    // Distinct references in order of first use, each with its candidate values.
    let mut keys: Vec<(Key<'_>, &[String])> = Vec::new();
    for segment in template.segments() {
        let (key, values) = match segment {
            Segment::Literal(_) => continue,
            Segment::Var(name) => {
                let values = vars
                    .get(name)
                    .map(Vec::as_slice)
                    .or_else(|| env.builtin(name))
                    .unwrap_or_default();
                (Key::Var(name), values)
            }
            Segment::Env(name) => {
                let values = env
                    .get(name)
                    .ok_or_else(|| ExpandError::UndefinedEnv(name.clone()))?;
                (Key::Env(name), values)
            }
        };
        let seen = keys.iter().any(|(existing, _)| match (existing, &key) {
            (Key::Var(a), Key::Var(b)) => a == b,
            (Key::Env(a), Key::Env(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        });
        if !seen {
            keys.push((key, values));
        }
    }
    if keys.iter().any(|(_, values)| values.is_empty()) {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    let mut choice = vec![0usize; keys.len()];
    loop {
        let mut path = String::new();
        let mut pattern = String::new();
        for segment in template.segments() {
            let value = match segment {
                Segment::Literal(text) => {
                    path.push_str(text);
                    pattern.push_str(text);
                    continue;
                }
                Segment::Var(name) => keys
                    .iter()
                    .position(|(key, _)| matches!(key, Key::Var(k) if k == name)),
                Segment::Env(name) => keys.iter().position(
                    |(key, _)| matches!(key, Key::Env(k) if k.eq_ignore_ascii_case(name)),
                ),
            }
            .and_then(|index| keys[index].1.get(choice[index]));
            if let Some(value) = value {
                path.push_str(value);
                pattern.push_str(&glob::Pattern::escape(value));
            }
        }
        results.push(Expanded {
            path: normalize(&path),
            pattern: normalize(&pattern),
        });

        // Advance the odometer; stop after the last combination.
        let mut position = keys.len();
        loop {
            if position == 0 {
                return Ok(results);
            }
            position -= 1;
            choice[position] += 1;
            if choice[position] < keys[position].1.len() {
                break;
            }
            choice[position] = 0;
        }
    }
}

/// Backslash separators, no repeated separators (except a UNC prefix), no trailing one
/// (except a drive root).
pub(crate) fn normalize(path: &str) -> String {
    let path = path.replace('/', "\\");
    let (prefix, rest) = match path.strip_prefix("\\\\") {
        Some(rest) => ("\\\\", rest),
        None => ("", path.as_str()),
    };
    let mut out = String::with_capacity(path.len());
    out.push_str(prefix);
    let mut previous_separator = false;
    for character in rest.chars() {
        if character == '\\' {
            if previous_separator {
                continue;
            }
            previous_separator = true;
        } else {
            previous_separator = false;
        }
        out.push(character);
    }
    let is_drive_root = out.len() == 3 && out.ends_with(":\\");
    if out.ends_with('\\') && !is_drive_root && out.len() > prefix.len() {
        out.pop();
    }
    out
}

/// Starts with a drive (`C:\`) or a UNC prefix (`\\`).
pub(crate) fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with("\\\\")
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\')
}

#[cfg(test)]
mod tests {
    use super::{ExpandError, VarValues, expand, normalize};
    use crate::env::Environment;
    use flushr_core::rules::PathTemplate;

    fn run(raw: &str, vars: &VarValues, env: &Environment) -> Result<Vec<String>, ExpandError> {
        let template = PathTemplate::parse(raw).unwrap();
        Ok(expand(&template, vars, env)?
            .into_iter()
            .map(|e| e.path)
            .collect())
    }

    fn vars(pairs: &[(&str, &[&str])]) -> VarValues {
        pairs
            .iter()
            .map(|(name, values)| {
                (
                    (*name).to_owned(),
                    values.iter().map(|v| (*v).to_owned()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn profile_scenario() {
        let vars = vars(&[
            ("base", &[r"C:\B"]),
            ("profile", &["Default", "Profile 1", "Profile 2"]),
        ]);
        let paths = run(
            r"$$base$$\$$profile$$\Cache",
            &vars,
            &Environment::default(),
        )
        .unwrap();
        assert_eq!(
            paths,
            [
                r"C:\B\Default\Cache",
                r"C:\B\Profile 1\Cache",
                r"C:\B\Profile 2\Cache"
            ]
        );
    }

    #[test]
    fn repeated_variable_uses_one_value_per_combination() {
        let vars = vars(&[("v", &["a", "b"])]);
        let paths = run(r"C:\$$v$$\$$v$$", &vars, &Environment::default()).unwrap();
        assert_eq!(paths, [r"C:\a\a", r"C:\b\b"]);
    }

    #[test]
    fn variable_without_values_yields_nothing() {
        let vars = vars(&[("v", &[])]);
        assert_eq!(
            run(r"C:\$$v$$", &vars, &Environment::default()).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            run(r"C:\$$missing$$", &vars, &Environment::default()).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn environment_lookup_and_multi_values() {
        let env = Environment::from_pairs([
            ("LOCALAPPDATA", r"C:\Users\a\AppData\Local"),
            ("WINDIR", r"C:\Windows"),
        ]);
        let none = VarValues::new();
        assert_eq!(
            run(r"%LocalAppData%\Temp", &none, &env).unwrap(),
            [r"C:\Users\a\AppData\Local\Temp"]
        );
        assert_eq!(
            run(r"%WindowsSystem%\LogFiles", &none, &env).unwrap(),
            [
                r"C:\Windows\System32\LogFiles",
                r"C:\Windows\SysWOW64\LogFiles"
            ]
        );
    }

    #[test]
    fn undefined_environment_and_relative_paths_fail() {
        let none = VarValues::new();
        assert_eq!(
            run(r"%Foo%\Cache", &none, &Environment::default()),
            Err(ExpandError::UndefinedEnv("Foo".to_owned()))
        );
        assert_eq!(
            run(r"Cache\data", &none, &Environment::default()),
            Err(ExpandError::NotAbsolute(r"Cache\data".to_owned()))
        );
    }

    #[test]
    fn substituted_text_is_escaped_in_the_pattern() {
        let vars = vars(&[("base", &[r"C:\Users\[x]"])]);
        let template = PathTemplate::parse(r"$$base$$/*.log").unwrap();
        let expanded = expand(&template, &vars, &Environment::default()).unwrap();
        assert_eq!(expanded[0].path, r"C:\Users\[x]\*.log");
        assert_eq!(expanded[0].pattern, r"C:\Users\[[]x[]]\*.log");
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize("C:/a//b/"), r"C:\a\b");
        assert_eq!(normalize("C:/"), r"C:\");
        assert_eq!(normalize(r"\\server\share\\x"), r"\\server\share\x");
    }
}
