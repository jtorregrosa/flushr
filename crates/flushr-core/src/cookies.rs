//! The *cookies to keep* list: the only exclusion list flushr has.
//!
//! Domains are normalized (trimmed, leading dots removed, lower case) and a kept domain
//! also keeps its subdomains: `google.com` keeps `mail.google.com` but not `notgoogle.com`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// A domain that cannot be kept, with the text the user gave.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a domain")]
pub struct InvalidDomain(pub String);

/// Normalizes a domain or cookie host: trims it, removes leading dots and lower-cases it.
///
/// # Errors
///
/// Returns [`InvalidDomain`] when the result is empty or contains whitespace, `/` or `:`.
pub fn normalize_domain(raw: &str) -> Result<String, InvalidDomain> {
    let domain = raw.trim().trim_start_matches('.').to_lowercase();
    let invalid = domain.is_empty()
        || domain
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == ':');
    if invalid {
        Err(InvalidDomain(raw.to_owned()))
    } else {
        Ok(domain)
    }
}

/// The domains whose cookies are kept. Each domain is stored once, sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<String>", into = "Vec<String>")]
pub struct KeepList {
    domains: BTreeSet<String>,
}

impl KeepList {
    /// An empty list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a list from raw domains.
    ///
    /// # Errors
    ///
    /// Returns the first entry that is not a domain.
    pub fn from_domains<I, S>(domains: I) -> Result<Self, InvalidDomain>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut list = Self::new();
        for domain in domains {
            list.insert(domain.as_ref())?;
        }
        Ok(list)
    }

    /// Adds a domain. Returns whether it was new.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidDomain`] when `raw` is not a domain; the list is unchanged.
    pub fn insert(&mut self, raw: &str) -> Result<bool, InvalidDomain> {
        Ok(self.domains.insert(normalize_domain(raw)?))
    }

    /// Removes a domain (normalized like [`insert`](Self::insert)). Returns whether it was listed.
    pub fn remove(&mut self, raw: &str) -> bool {
        normalize_domain(raw).is_ok_and(|domain| self.domains.remove(&domain))
    }

    /// Whether cookies of `host` are kept: the host equals a listed domain or is a subdomain of one.
    #[must_use]
    pub fn keeps(&self, host: &str) -> bool {
        let Ok(host) = normalize_domain(host) else {
            return false;
        };
        let mut rest = host.as_str();
        loop {
            if self.domains.contains(rest) {
                return true;
            }
            match rest.split_once('.') {
                Some((_, parent)) => rest = parent,
                None => return false,
            }
        }
    }

    /// Number of domains.
    #[must_use]
    pub fn len(&self) -> usize {
        self.domains.len()
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
    }

    /// The domains, sorted.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.domains.iter().map(String::as_str)
    }
}

impl TryFrom<Vec<String>> for KeepList {
    type Error = InvalidDomain;

    fn try_from(domains: Vec<String>) -> Result<Self, Self::Error> {
        Self::from_domains(domains)
    }
}

impl From<KeepList> for Vec<String> {
    fn from(list: KeepList) -> Self {
        list.domains.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn domains_are_normalized() {
        assert_eq!(
            normalize_domain(" .Mail.Google.COM "),
            Ok("mail.google.com".to_owned())
        );
        for bad in ["", " ", "...", "https://example.com", "a b", "host:80"] {
            assert!(normalize_domain(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_kept_domain_keeps_its_subdomains() {
        let list = KeepList::from_domains(["google.com"]).unwrap_or_default();
        assert!(list.keeps("google.com"));
        assert!(list.keeps(".google.com"));
        assert!(list.keeps("mail.google.com"));
        assert!(list.keeps("A.MAIL.Google.com"));
        assert!(!list.keeps("notgoogle.com"));
        assert!(!list.keeps("google.com.evil"));
        assert!(!list.keeps("com"));
    }

    #[test]
    fn insert_and_remove() {
        let mut list = KeepList::new();
        assert_eq!(list.insert("GitHub.com"), Ok(true));
        assert_eq!(list.insert(".github.com"), Ok(false));
        assert!(list.insert("a b").is_err());
        assert_eq!(list.len(), 1);
        assert!(list.remove("GITHUB.COM"));
        assert!(!list.remove("github.com"));
        assert!(list.is_empty());
    }

    #[test]
    fn serializes_as_a_sorted_array() {
        let list = KeepList::from_domains(["google.com", "github.com"]).unwrap_or_default();
        let json = serde_json::to_string(&list).unwrap_or_default();
        assert_eq!(json, r#"["github.com","google.com"]"#);
        let back: Result<KeepList, _> = serde_json::from_str(&json);
        assert_eq!(back.ok(), Some(list));
        let bad: Result<KeepList, _> = serde_json::from_str(r#"["a b"]"#);
        assert!(bad.is_err());
    }

    proptest! {
        #[test]
        fn subdomains_of_kept_domains_are_kept(
            domain in "[a-z0-9]{1,10}\\.[a-z]{2,5}",
            sub in "[a-z0-9]{1,10}",
        ) {
            let list = KeepList::from_domains([domain.as_str()]).unwrap_or_default();
            let child = format!("{sub}.{domain}");
            let other = format!("{sub}{domain}x");
            prop_assert!(list.keeps(&child));
            prop_assert!(!list.keeps(&other));
        }
    }
}
