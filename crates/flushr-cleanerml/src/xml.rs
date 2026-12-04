//! A minimal element tree on top of quick-xml's event reader.
//!
//! CleanerML files are small (the largest is a few KB), so reading each into a tree first keeps
//! the validation code simple. The reader refuses document type declarations and any entity
//! reference other than the five predefined ones and character references, so nothing can be
//! expanded from inside a rule file.

use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::report::IssueReason;

/// An XML element with its attributes, direct text and children.
#[derive(Debug, Default)]
pub(crate) struct Elem {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) text: String,
    pub(crate) children: Vec<Elem>,
    /// 1-based line of the element's start tag.
    pub(crate) line: usize,
}

impl Elem {
    /// The value of an attribute, if present.
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The element's direct text with surrounding whitespace removed.
    pub(crate) fn trimmed_text(&self) -> &str {
        self.text.trim()
    }
}

/// A file-level failure: where it happened and why.
#[derive(Debug)]
pub(crate) struct ParseFailure {
    pub(crate) line: usize,
    pub(crate) reason: IssueReason,
}

/// Maps byte offsets to 1-based line numbers.
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn new(src: &str) -> Self {
        let starts = std::iter::once(0)
            .chain(src.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self { starts }
    }

    fn line_of(&self, offset: usize) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    }
}

/// Parses `src` into its root element.
pub(crate) fn parse(src: &str) -> Result<Elem, ParseFailure> {
    let lines = Lines::new(src);
    let mut reader = Reader::from_str(src);
    reader.config_mut().check_end_names = true;

    let mut stack: Vec<Elem> = Vec::new();
    let mut root: Option<Elem> = None;

    loop {
        let start = offset(reader.buffer_position());
        let line = lines.line_of(start);
        let fail = |reason: IssueReason| ParseFailure { line, reason };

        let event = reader.read_event().map_err(|e| ParseFailure {
            line: lines.line_of(offset(reader.error_position())),
            reason: IssueReason::MalformedXml {
                error: e.to_string(),
            },
        })?;

        match event {
            Event::Start(tag) => {
                stack.push(start_elem(&tag, line).map_err(fail)?);
            }
            Event::Empty(tag) => {
                let elem = start_elem(&tag, line).map_err(fail)?;
                attach(elem, &mut stack, &mut root).map_err(fail)?;
            }
            Event::End(_) => {
                let Some(elem) = stack.pop() else {
                    return Err(fail(malformed("unexpected end tag")));
                };
                attach(elem, &mut stack, &mut root).map_err(fail)?;
            }
            Event::Text(text) => {
                push_text(&mut stack, &text.xml10_content()).map_err(fail)?;
            }
            Event::CData(data) => {
                push_text(&mut stack, &data.xml10_content()).map_err(fail)?;
            }
            Event::GeneralRef(reference) => {
                let resolved = if reference.is_char_ref() {
                    match reference.resolve_char_ref() {
                        Ok(Some(c)) => c.to_string(),
                        Ok(None) | Err(_) => {
                            return Err(fail(malformed("invalid character reference")));
                        }
                    }
                } else {
                    let name = reference.xml10_content();
                    match resolve_predefined_entity(&name) {
                        Some(s) => s.to_owned(),
                        None => {
                            return Err(fail(IssueReason::UnexpectedEntity {
                                name: name.into_owned(),
                            }));
                        }
                    }
                };
                push_text(&mut stack, &resolved).map_err(fail)?;
            }
            Event::DocType(_) => return Err(fail(IssueReason::DocType)),
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
            Event::Eof => break,
        }
    }

    if !stack.is_empty() {
        return Err(ParseFailure {
            line: lines.line_of(src.len()),
            reason: malformed("unexpected end of file"),
        });
    }
    root.ok_or(ParseFailure {
        line: 1,
        reason: malformed("no root element"),
    })
}

fn offset(position: u64) -> usize {
    usize::try_from(position).unwrap_or(usize::MAX)
}

fn malformed(error: &str) -> IssueReason {
    IssueReason::MalformedXml {
        error: error.to_owned(),
    }
}

fn start_elem(tag: &BytesStart<'_>, line: usize) -> Result<Elem, IssueReason> {
    let name = AsRef::<str>::as_ref(&tag.name()).to_owned();
    let mut attrs = Vec::new();
    for attr in tag.attributes() {
        let attr = attr.map_err(|e| malformed(&e.to_string()))?;
        let key = AsRef::<str>::as_ref(&attr.key).to_owned();
        let value =
            attr.normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| match e {
                    quick_xml::Error::Escape(
                        quick_xml::escape::EscapeError::UnrecognizedEntity(_, name),
                    ) => IssueReason::UnexpectedEntity { name },
                    other => malformed(&other.to_string()),
                })?;
        attrs.push((key, value.into_owned()));
    }
    Ok(Elem {
        name,
        attrs,
        line,
        ..Elem::default()
    })
}

fn attach(elem: Elem, stack: &mut [Elem], root: &mut Option<Elem>) -> Result<(), IssueReason> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(elem);
        Ok(())
    } else if root.is_none() {
        *root = Some(elem);
        Ok(())
    } else {
        Err(malformed("more than one root element"))
    }
}

fn push_text(stack: &mut [Elem], text: &str) -> Result<(), IssueReason> {
    match stack.last_mut() {
        Some(elem) => {
            elem.text.push_str(text);
            Ok(())
        }
        None if text.trim().is_empty() => Ok(()),
        None => Err(malformed("text outside the root element")),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::report::IssueReason;

    #[test]
    fn builds_tree_with_lines() {
        let root =
            parse("<?xml version=\"1.0\"?>\n<a x=\"1\">\n  <b>hi &amp; bye</b>\n  <c/>\n</a>\n")
                .unwrap();
        assert_eq!(root.name, "a");
        assert_eq!(root.line, 2);
        assert_eq!(root.attr("x"), Some("1"));
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].trimmed_text(), "hi & bye");
        assert_eq!(root.children[0].line, 3);
        assert_eq!(root.children[1].line, 4);
    }

    #[test]
    fn rejects_doctype() {
        let err = parse("<!DOCTYPE a [<!ENTITY x \"boom\">]>\n<a>&x;</a>").unwrap_err();
        assert!(matches!(err.reason, IssueReason::DocType));
        assert_eq!(err.line, 1);
    }

    #[test]
    fn rejects_unknown_entity() {
        let err = parse("<a>\n&x;</a>").unwrap_err();
        assert!(matches!(err.reason, IssueReason::UnexpectedEntity { .. }));
    }

    #[test]
    fn reports_malformed_xml() {
        let err = parse("<a>\n<b></a>").unwrap_err();
        assert!(matches!(err.reason, IssueReason::MalformedXml { .. }));
    }
}
