//! Removing the document history from LibreOffice and OpenOffice
//! `registrymodifications.xcu`, leaving every other byte as it was.

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use super::EditError;

const HISTORY: &str = "/org.openoffice.Office.Histories/Histories/";

/// Removes every top-level `<item>` whose `oor:path` is under the history.
/// Returns the new text, or `None` when there was none. Files with a
/// document type declaration or that are not well-formed are unrecognised.
pub(super) fn remove_history(text: &str) -> Result<Option<String>, EditError> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = true;
    let mut depth = 0usize;
    let mut saw_root = false;
    let mut open: Option<usize> = None;
    let mut ranges = Vec::new();
    loop {
        let start = offset(reader.buffer_position())?;
        let event = reader.read_event().map_err(|_| EditError::Unrecognized)?;
        let end = offset(reader.buffer_position())?;
        match event {
            Event::DocType(_) => return Err(EditError::Unrecognized),
            Event::Start(tag) => {
                if depth == 1 && is_history(&tag)? {
                    open = Some(start);
                }
                saw_root = true;
                depth += 1;
            }
            Event::Empty(tag) => {
                if depth == 1 && is_history(&tag)? {
                    ranges.push((start, end));
                }
                saw_root = true;
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or(EditError::Unrecognized)?;
                if depth == 1
                    && let Some(open) = open.take()
                {
                    ranges.push((open, end));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 || !saw_root {
        return Err(EditError::Unrecognized);
    }
    if ranges.is_empty() {
        return Ok(None);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, mut end) in ranges {
        // The line break and indentation after a removed item go with it.
        while text[end..].starts_with(|c: char| c.is_ascii_whitespace()) {
            end += 1;
        }
        out.push_str(&text[copied..start]);
        copied = end;
    }
    out.push_str(&text[copied..]);
    Ok(Some(out))
}

fn offset(position: u64) -> Result<usize, EditError> {
    usize::try_from(position).map_err(|_| EditError::Unrecognized)
}

fn is_history(tag: &BytesStart<'_>) -> Result<bool, EditError> {
    if AsRef::<str>::as_ref(&tag.name()) != "item" {
        return Ok(false);
    }
    for attr in tag.attributes() {
        let attr = attr.map_err(|_| EditError::Unrecognized)?;
        if AsRef::<str>::as_ref(&attr.key) == "oor:path" {
            let value = attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|_| EditError::Unrecognized)?;
            return Ok(value.starts_with(HISTORY));
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::remove_history;
    use crate::app_data::EditError;

    const XCU: &str = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n",
        "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"A\"><value>1</value></prop></item>\n",
        "<item oor:path=\"/org.openoffice.Office.Histories/Histories/org.openoffice.Office.Histories:HistoryInfo['PickList']/OrderList\"><node oor:name=\"0\"><prop oor:name=\"HistoryItemRef\"><value>file:///C:/a.odt</value></prop></node></item>\n",
        "<item oor:path=\"/org.openoffice.Office.Histories/Histories/x\"/>\n",
        "<item oor:path=\"/org.openoffice.Office.Writer/Layout\"><prop oor:name=\"B\"><value>2</value></prop></item>\n",
        "</oor:items>\n",
    );

    #[test]
    fn removes_history_items_only() {
        let edited = remove_history(XCU).unwrap().unwrap();
        assert_eq!(
            edited,
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n",
                "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"A\"><value>1</value></prop></item>\n",
                "<item oor:path=\"/org.openoffice.Office.Writer/Layout\"><prop oor:name=\"B\"><value>2</value></prop></item>\n",
                "</oor:items>\n",
            )
        );
        assert_eq!(remove_history(&edited).unwrap(), None);
    }

    #[test]
    fn rejects_doctype_and_broken_files() {
        let doctype = "<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a \"b\">]><oor:items/>";
        assert!(matches!(
            remove_history(doctype),
            Err(EditError::Unrecognized)
        ));
        assert!(matches!(
            remove_history("<oor:items><item>"),
            Err(EditError::Unrecognized)
        ));
        assert!(matches!(
            remove_history("plain text"),
            Err(EditError::Unrecognized)
        ));
    }
}
