//! Curated catalog data: categories, risks and administrator/Expert flags per cleaner.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// The curated data shipped with flushr.
const EMBEDDED: &str = include_str!("catalog.toml");

/// Where a source is listed in the Clean view. Ordered as the groups appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// Windows itself.
    System,
    /// Web browsers.
    Browsers,
    /// Desktop applications.
    Apps,
    /// Developer tools.
    Dev,
    /// Media players and editors.
    Media,
    /// Everything else.
    Other,
}

impl Category {
    /// The name used in the catalog data and the command line.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Browsers => "browsers",
            Self::Apps => "apps",
            Self::Dev => "dev",
            Self::Media => "media",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The consequence of cleaning an option, shown as a tag next to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RiskTag {
    /// Cookies, site data or sync tokens: the user is signed out of sites.
    #[serde(rename = "SIGNS OUT")]
    SignsOut,
    /// Session restore data: open tabs and windows are lost.
    #[serde(rename = "LOSES TABS")]
    LosesTabs,
    /// Offline packages that must be downloaded again.
    #[serde(rename = "LOSES DOWNLOADS")]
    LosesDownloads,
    /// Takes long to run or to rebuild afterwards.
    #[serde(rename = "SLOW")]
    Slow,
    /// Data the user created and cannot get back.
    #[serde(rename = "IRREVERSIBLE")]
    Irreversible,
}

impl RiskTag {
    /// The tag text as shown in the UI.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignsOut => "SIGNS OUT",
            Self::LosesTabs => "LOSES TABS",
            Self::LosesDownloads => "LOSES DOWNLOADS",
            Self::Slow => "SLOW",
            Self::Irreversible => "IRREVERSIBLE",
        }
    }
}

impl fmt::Display for RiskTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How serious a risk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    /// A side effect the user can live with or undo.
    Caution,
    /// Loss of something the user cannot get back.
    Danger,
}

impl RiskLevel {
    /// The level name as used in the catalog data.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Caution => "caution",
            Self::Danger => "danger",
        }
    }
}

impl fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A risk tag with its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Risk {
    /// What happens.
    pub tag: RiskTag,
    /// How serious it is.
    pub level: RiskLevel,
}

/// Curated data for one cleaner.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanerEntry {
    /// Group in the Clean view.
    pub category: Category,
    /// Every option needs administrator rights.
    #[serde(default)]
    pub admin: bool,
    /// The whole source is only shown in Expert mode.
    #[serde(default)]
    pub expert: bool,
    /// Per-option entries, keyed by option id.
    #[serde(default)]
    pub options: BTreeMap<String, OptionEntry>,
}

/// Curated data for one option. An entry without a risk records a reviewed "no tag".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawOption")]
pub struct OptionEntry {
    /// Risk tag and level, if any.
    pub risk: Option<Risk>,
    /// The option needs administrator rights.
    pub admin: bool,
    /// Whether the option is on by default, when the catalog decides it instead of the tag.
    pub default: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOption {
    risk: Option<RiskTag>,
    level: Option<RiskLevel>,
    #[serde(default)]
    admin: bool,
    default: Option<bool>,
}

impl TryFrom<RawOption> for OptionEntry {
    type Error = String;

    fn try_from(raw: RawOption) -> Result<Self, Self::Error> {
        let risk = match (raw.risk, raw.level) {
            (Some(tag), Some(level)) => Some(Risk { tag, level }),
            (None, None) => None,
            _ => return Err("`risk` and `level` must be set together".to_owned()),
        };
        Ok(Self {
            risk,
            admin: raw.admin,
            default: raw.default,
        })
    }
}

/// The curated catalog data, keyed by cleaner id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct CatalogData {
    /// Entries keyed by cleaner id.
    pub cleaners: BTreeMap<String, CleanerEntry>,
}

/// The catalog data could not be parsed.
#[derive(Debug, thiserror::Error)]
#[error("invalid catalog data: {0}")]
pub struct CatalogDataError(#[from] toml::de::Error);

impl CatalogData {
    /// Parses catalog data from TOML text.
    ///
    /// # Errors
    /// Returns an error for invalid TOML, unknown fields, unknown categories, tags or levels,
    /// and a `risk` without a `level` (or the reverse).
    pub fn parse(text: &str) -> Result<Self, CatalogDataError> {
        Ok(toml::from_str(text)?)
    }

    /// The data compiled into flushr.
    ///
    /// # Errors
    /// Only if the embedded file is invalid, which a unit test rules out.
    pub fn embedded() -> Result<Self, CatalogDataError> {
        Self::parse(EMBEDDED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_categories_risks_and_flags() {
        let data = CatalogData::parse(
            r#"
            [google_chrome]
            category = "browsers"
            options.cookies = { risk = "SIGNS OUT", level = "caution" }
            options.passwords = { risk = "IRREVERSIBLE", level = "danger" }
            options.ai = {}

            [windows_defender]
            category = "system"
            admin = true
            "#,
        )
        .unwrap();
        let chrome = &data.cleaners["google_chrome"];
        assert_eq!(chrome.category, Category::Browsers);
        assert_eq!(
            chrome.options["cookies"].risk,
            Some(Risk {
                tag: RiskTag::SignsOut,
                level: RiskLevel::Caution
            })
        );
        assert_eq!(chrome.options["ai"].risk, None);
        assert!(data.cleaners["windows_defender"].admin);
        assert!(!data.cleaners["windows_defender"].expert);
    }

    #[test]
    fn rejects_unknown_fields_and_values() {
        for text in [
            "[x]\ncategory = \"games\"",
            "[x]\ncategory = \"apps\"\ncolour = 1",
            "[x]\ncategory = \"apps\"\noptions.a = { risk = \"SCARY\", level = \"danger\" }",
            "[x]\ncategory = \"apps\"\noptions.a = { risk = \"SLOW\", level = \"high\" }",
            "[x]\ncategory = \"apps\"\noptions.a = { note = \"hi\" }",
            "[x]\noptions.a = {}",
        ] {
            assert!(CatalogData::parse(text).is_err(), "accepted: {text}");
        }
    }

    #[test]
    fn risk_and_level_go_together() {
        let error = CatalogData::parse("[x]\ncategory = \"apps\"\noptions.a = { risk = \"SLOW\" }")
            .unwrap_err();
        assert!(error.to_string().contains("set together"), "{error}");
        assert!(
            CatalogData::parse("[x]\ncategory = \"apps\"\noptions.a = { level = \"danger\" }")
                .is_err()
        );
    }

    #[test]
    fn embedded_data_parses() {
        let data = CatalogData::embedded().unwrap();
        assert!(data.cleaners.contains_key("system"));
    }

    #[test]
    fn categories_are_ordered_as_shown() {
        let mut all = [
            Category::Other,
            Category::Media,
            Category::Dev,
            Category::Apps,
            Category::Browsers,
            Category::System,
        ];
        all.sort();
        assert_eq!(
            all.map(Category::as_str),
            ["system", "browsers", "apps", "dev", "media", "other"]
        );
    }
}
