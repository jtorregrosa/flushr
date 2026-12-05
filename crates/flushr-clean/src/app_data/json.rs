//! Removing keys from JSON files by `/`-separated address.

use serde_json::Value;

use super::EditError;

/// Removes the keys at `address` (`*` matches every key at its level).
/// Returns the new text, or `None` when nothing matched.
pub(super) fn remove(text: &str, address: &str) -> Result<Option<String>, EditError> {
    let mut value: Value = serde_json::from_str(text).map_err(|_| EditError::Unrecognized)?;
    let segments: Vec<&str> = address.split('/').filter(|s| !s.is_empty()).collect();
    if !remove_at(&mut value, &segments) {
        return Ok(None);
    }
    serde_json::to_string(&value)
        .map(Some)
        .map_err(|error| EditError::Io(std::io::Error::other(error)))
}

fn remove_at(value: &mut Value, segments: &[&str]) -> bool {
    let Some((first, rest)) = segments.split_first() else {
        return false;
    };
    let Value::Object(map) = value else {
        return false;
    };
    match (*first, rest.is_empty()) {
        ("*", true) => {
            let had = !map.is_empty();
            map.clear();
            had
        }
        (key, true) => map.shift_remove(key).is_some(),
        ("*", false) => map
            .values_mut()
            .fold(false, |changed, child| remove_at(child, rest) | changed),
        (key, false) => map.get_mut(key).is_some_and(|child| remove_at(child, rest)),
    }
}

#[cfg(test)]
mod tests {
    use super::remove;
    use crate::app_data::EditError;

    #[test]
    fn removes_a_nested_key_keeping_order() {
        let text = r#"{"net":{"http_server_properties":{"servers":[1],"version":5}},"a":1}"#;
        let edited = remove(text, "net/http_server_properties/servers").unwrap();
        assert_eq!(
            edited.as_deref(),
            Some(r#"{"net":{"http_server_properties":{"version":5}},"a":1}"#)
        );
    }

    #[test]
    fn wildcard_matches_every_key() {
        let text = r#"{"profile":{"info_cache":{"Default":{"gaia_name":"A","x":1},"Profile 1":{"gaia_name":"B"}}}}"#;
        let edited = remove(text, "profile/info_cache/*/gaia_name").unwrap();
        assert_eq!(
            edited.as_deref(),
            Some(r#"{"profile":{"info_cache":{"Default":{"x":1},"Profile 1":{}}}}"#)
        );
    }

    #[test]
    fn nothing_matched_and_invalid_json() {
        assert_eq!(remove(r#"{"a":1}"#, "b/c").unwrap(), None);
        assert!(matches!(
            remove("{not json", "a"),
            Err(EditError::Unrecognized)
        ));
    }
}
