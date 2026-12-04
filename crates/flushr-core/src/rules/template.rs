//! Unexpanded CleanerML path templates.

use std::fmt;

/// One piece of a [`PathTemplate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Text copied as is.
    Literal(String),
    /// A CleanerML variable, written `$$name$$`.
    Var(String),
    /// A Windows environment variable, written `%Name%`.
    Env(String),
}

/// A path as written in a rule, with `$$var$$` and `%Env%` references left unexpanded.
///
/// Expansion needs the file system, the registry and the environment, so it belongs to the
/// scan engine. Parsing is pure and lets the loader check variable references up front.
///
/// ```
/// use flushr_core::rules::{PathTemplate, Segment};
///
/// let t = PathTemplate::parse("$$profile$$/Temp/").unwrap();
/// assert_eq!(t.segments()[0], Segment::Var("profile".into()));
/// assert_eq!(t.raw(), "$$profile$$/Temp/");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathTemplate {
    raw: String,
    segments: Vec<Segment>,
}

/// Why a path template could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// A `$$` opens a variable that is never closed or has an invalid name.
    UnterminatedVar {
        /// Byte offset of the opening `$$`.
        offset: usize,
    },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnterminatedVar { offset } => {
                write!(f, "unterminated `$$` variable at byte {offset}")
            }
        }
    }
}

impl std::error::Error for TemplateError {}

fn is_var_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn is_env_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')')
}

impl PathTemplate {
    /// Parses a template.
    ///
    /// `$$name$$` is a variable (`name` is ASCII letters, digits, `_` or `-`); a `$$` that does
    /// not close that way is an error. `%Name%` is an environment variable; a `%` that does not
    /// form one (such as `%gconf.xml`) is literal text.
    ///
    /// # Errors
    ///
    /// Returns [`TemplateError::UnterminatedVar`] for a `$$` without a valid closing `$$`.
    pub fn parse(raw: &str) -> Result<Self, TemplateError> {
        let mut segments = Vec::new();
        let mut literal = String::new();
        let mut rest = raw;
        let mut offset = 0;
        while let Some(c) = rest.chars().next() {
            if let Some(after) = rest.strip_prefix("$$") {
                let end = after
                    .find("$$")
                    .ok_or(TemplateError::UnterminatedVar { offset })?;
                let name = &after[..end];
                if name.is_empty() || !name.chars().all(is_var_char) {
                    return Err(TemplateError::UnterminatedVar { offset });
                }
                flush(&mut literal, &mut segments);
                segments.push(Segment::Var(name.to_owned()));
                let used = 2 + end + 2;
                rest = &rest[used..];
                offset += used;
                continue;
            }
            if c == '%'
                && let Some(end) = rest[1..].find('%')
                && end > 0
                && rest[1..=end].chars().all(is_env_char)
            {
                flush(&mut literal, &mut segments);
                segments.push(Segment::Env(rest[1..=end].to_owned()));
                let used = end + 2;
                rest = &rest[used..];
                offset += used;
                continue;
            }
            literal.push(c);
            rest = &rest[c.len_utf8()..];
            offset += c.len_utf8();
        }
        flush(&mut literal, &mut segments);
        Ok(Self {
            raw: raw.to_owned(),
            segments,
        })
    }

    /// The template exactly as written in the rule.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// The parsed pieces, in order.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Names of the `$$variables$$` the template uses, in order of appearance.
    pub fn referenced_vars(&self) -> impl Iterator<Item = &str> {
        self.segments.iter().filter_map(|s| match s {
            Segment::Var(name) => Some(name.as_str()),
            _ => None,
        })
    }
}

fn flush(literal: &mut String, segments: &mut Vec<Segment>) {
    if !literal.is_empty() {
        segments.push(Segment::Literal(std::mem::take(literal)));
    }
}

impl fmt::Display for PathTemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

#[cfg(test)]
mod tests {
    use super::{PathTemplate, Segment, TemplateError};
    use proptest::prelude::*;

    fn lit(s: &str) -> Segment {
        Segment::Literal(s.into())
    }

    #[test]
    fn variable_then_literal() {
        let t = PathTemplate::parse("$$profile$$/Temp/").unwrap();
        assert_eq!(
            t.segments(),
            [Segment::Var("profile".into()), lit("/Temp/")]
        );
        assert_eq!(t.referenced_vars().collect::<Vec<_>>(), ["profile"]);
    }

    #[test]
    fn environment_variable() {
        let t = PathTemplate::parse(r"%LocalAppData%\Google").unwrap();
        assert_eq!(
            t.segments(),
            [Segment::Env("LocalAppData".into()), lit(r"\Google")]
        );
        assert_eq!(t.referenced_vars().count(), 0);
    }

    #[test]
    fn mixed() {
        let t = PathTemplate::parse("%AppData%/$$Cache-Profile$$/x/$$base$$").unwrap();
        assert_eq!(
            t.segments(),
            [
                Segment::Env("AppData".into()),
                lit("/"),
                Segment::Var("Cache-Profile".into()),
                lit("/x/"),
                Segment::Var("base".into()),
            ]
        );
        assert_eq!(
            t.referenced_vars().collect::<Vec<_>>(),
            ["Cache-Profile", "base"]
        );
    }

    #[test]
    fn stray_percent_is_literal() {
        let t = PathTemplate::parse("~/.gconf/%gconf.xml").unwrap();
        assert_eq!(t.segments(), [lit("~/.gconf/%gconf.xml")]);
        let t = PathTemplate::parse("100%% done").unwrap();
        assert_eq!(t.segments(), [lit("100%% done")]);
    }

    #[test]
    fn unterminated_variable_is_an_error() {
        assert_eq!(
            PathTemplate::parse("C:/$$x").unwrap_err(),
            TemplateError::UnterminatedVar { offset: 3 }
        );
        assert!(PathTemplate::parse("$$a b$$").is_err());
        assert!(PathTemplate::parse("$$$$").is_err());
    }

    proptest! {
        #[test]
        fn raw_round_trips(s in "[a-zA-Z0-9 %$/\\\\._-]{0,40}") {
            if let Ok(t) = PathTemplate::parse(&s) {
                prop_assert_eq!(t.raw(), s.as_str());
                let rebuilt: String = t.segments().iter().map(|seg| match seg {
                    Segment::Literal(l) => l.clone(),
                    Segment::Var(v) => format!("$${v}$$"),
                    Segment::Env(e) => format!("%{e}%"),
                }).collect();
                prop_assert_eq!(rebuilt, s);
            }
        }
    }
}
