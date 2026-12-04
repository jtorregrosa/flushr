//! The CleanerML `os` attribute, evaluated for Windows.

/// Operating system names CleanerML recognizes (`bleachbit/General.py`, `VALID_OS_TOKENS`).
const KNOWN: &[&str] = &[
    "bsd", "darwin", "freebsd", "linux", "macos", "netbsd", "openbsd", "unix", "windows",
];

/// Returns whether an `os` attribute value applies to Windows.
///
/// Follows BleachBit's `os_match`: an empty value matches; the value is a comma list of
/// tokens, each optionally negated with `!`. If any negated token matches, or is not a known
/// operating system, the value does not match (fail closed). Otherwise, if there are positive
/// tokens, at least one must be `windows`. Unknown positive tokens never match.
///
/// ```
/// use flushr_core::rules::os_matches_windows;
///
/// assert!(os_matches_windows(""));
/// assert!(os_matches_windows("linux,windows"));
/// assert!(!os_matches_windows("unix"));
/// assert!(!os_matches_windows("!windows"));
/// assert!(os_matches_windows("!macos"));
/// ```
#[must_use]
pub fn os_matches_windows(os: &str) -> bool {
    let tokens = os.split(',').map(str::trim).filter(|t| !t.is_empty());
    let mut has_positive = false;
    let mut positive_match = false;
    for token in tokens {
        if let Some(negated) = token.strip_prefix('!') {
            if token_matches(negated) != Some(false) {
                return false;
            }
        } else {
            has_positive = true;
            positive_match |= token_matches(token) == Some(true);
        }
    }
    !has_positive || positive_match
}

/// `Some(true|false)` for a known token, `None` for an unknown one.
fn token_matches(token: &str) -> Option<bool> {
    KNOWN.contains(&token).then_some(token == "windows")
}

#[cfg(test)]
mod tests {
    use super::os_matches_windows;

    #[test]
    fn absent_or_blank_matches() {
        assert!(os_matches_windows(""));
        assert!(os_matches_windows(" , "));
    }

    #[test]
    fn single_tokens() {
        assert!(os_matches_windows("windows"));
        assert!(!os_matches_windows("linux"));
        assert!(!os_matches_windows("unix"));
        assert!(!os_matches_windows("macos"));
    }

    #[test]
    fn lists_match_any_positive() {
        assert!(os_matches_windows("linux,windows"));
        assert!(os_matches_windows("windows, macos"));
        assert!(!os_matches_windows("linux,macos"));
    }

    #[test]
    fn negation() {
        assert!(!os_matches_windows("!windows"));
        assert!(os_matches_windows("!macos"));
        assert!(!os_matches_windows("unix,!macos"));
        assert!(!os_matches_windows("windows,!windows"));
    }

    #[test]
    fn unknown_tokens_fail_closed() {
        assert!(!os_matches_windows("amiga"));
        assert!(os_matches_windows("amiga,windows"));
        assert!(!os_matches_windows("!amiga"));
        assert!(
            !os_matches_windows("Windows"),
            "tokens are case-sensitive, as upstream"
        );
    }
}
