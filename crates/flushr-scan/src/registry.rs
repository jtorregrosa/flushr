//! Read-only access to the Windows registry, behind a port so scans can be tested.

use std::collections::HashMap;
use std::fmt;

/// A registry root key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hive {
    /// `HKEY_CURRENT_USER`.
    CurrentUser,
    /// `HKEY_LOCAL_MACHINE`.
    LocalMachine,
    /// `HKEY_CLASSES_ROOT`.
    ClassesRoot,
    /// `HKEY_USERS`.
    Users,
    /// `HKEY_CURRENT_CONFIG`.
    CurrentConfig,
}

impl Hive {
    fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_uppercase().as_str() {
            "HKCU" | "HKEY_CURRENT_USER" => Self::CurrentUser,
            "HKLM" | "HKEY_LOCAL_MACHINE" => Self::LocalMachine,
            "HKCR" | "HKEY_CLASSES_ROOT" => Self::ClassesRoot,
            "HKU" | "HKEY_USERS" => Self::Users,
            "HKCC" | "HKEY_CURRENT_CONFIG" => Self::CurrentConfig,
            _ => return None,
        })
    }

    fn short(self) -> &'static str {
        match self {
            Self::CurrentUser => "HKCU",
            Self::LocalMachine => "HKLM",
            Self::ClassesRoot => "HKCR",
            Self::Users => "HKU",
            Self::CurrentConfig => "HKCC",
        }
    }
}

/// A registry key: hive plus subkey path (backslash-separated, may be empty).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RegKeyPath {
    hive: Hive,
    subkey: String,
}

/// A registry path whose hive flushr does not recognise.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unsupported registry hive in `{0}`")]
pub struct UnsupportedHive(pub String);

impl RegKeyPath {
    /// Parses `HKCU\Software\Foo` (short or long hive names, either slash).
    ///
    /// # Errors
    /// [`UnsupportedHive`] when the first component is not a known hive.
    pub fn parse(path: &str) -> Result<Self, UnsupportedHive> {
        let normalized = path.replace('/', "\\");
        let (hive, subkey) = normalized
            .split_once('\\')
            .unwrap_or((normalized.as_str(), ""));
        let hive = Hive::parse(hive).ok_or_else(|| UnsupportedHive(path.to_owned()))?;
        let subkey = subkey
            .split('\\')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\\");
        Ok(Self { hive, subkey })
    }

    /// The root key.
    #[must_use]
    pub fn hive(&self) -> Hive {
        self.hive
    }

    /// The path below the hive.
    #[must_use]
    pub fn subkey(&self) -> &str {
        &self.subkey
    }

    /// The key as seen by the user with SID `user`: `HKCU\x` becomes `HKU\<SID>\x`. Other
    /// hives, and every key when `user` is `None`, are unchanged.
    #[must_use]
    pub fn for_user(&self, user: Option<&str>) -> Self {
        match (self.hive, user) {
            (Hive::CurrentUser, Some(sid)) => Self {
                hive: Hive::Users,
                subkey: if self.subkey.is_empty() {
                    sid.to_owned()
                } else {
                    format!("{sid}\\{}", self.subkey)
                },
            },
            _ => self.clone(),
        }
    }

    fn lookup_key(&self) -> String {
        self.to_string().to_lowercase()
    }
}

impl fmt::Display for RegKeyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.subkey.is_empty() {
            f.write_str(self.hive.short())
        } else {
            write!(f, "{}\\{}", self.hive.short(), self.subkey)
        }
    }
}

/// Read-only registry queries the scanner needs.
pub trait Registry: Send + Sync + fmt::Debug {
    /// Whether the key exists (a key the user may not open still exists).
    fn key_exists(&self, key: &RegKeyPath) -> bool;
    /// Whether the key has a value with this name (`""` is the default value).
    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool;
    /// A string value (`REG_SZ`, `REG_EXPAND_SZ`), if present.
    fn string_value(&self, key: &RegKeyPath, name: &str) -> Option<String>;
}

/// The registry of this machine, with `HKCU` as the process account's.
#[must_use]
pub fn system_registry() -> Box<dyn Registry> {
    system_registry_for(None)
}

/// The registry of this machine, with `HKCU` mapped to the hive of the user with SID `user`.
#[must_use]
pub fn system_registry_for(user: Option<&str>) -> Box<dyn Registry> {
    #[cfg(windows)]
    {
        Box::new(WinRegistry::for_user(user))
    }
    #[cfg(not(windows))]
    {
        let _ = user;
        Box::new(MemoryRegistry::default())
    }
}

/// The Windows registry, opened with `KEY_READ` only.
#[cfg(windows)]
#[derive(Debug, Clone, Default)]
pub struct WinRegistry {
    /// SID whose hive stands for `HKCU`; `None` for the process account.
    user: Option<String>,
}

#[cfg(windows)]
impl WinRegistry {
    /// `HKCU` mapped to the hive of `user`, or the process account's when `None`.
    #[must_use]
    pub fn for_user(user: Option<&str>) -> Self {
        Self {
            user: user.map(str::to_owned),
        }
    }

    fn open(&self, key: &RegKeyPath) -> std::io::Result<winreg::RegKey> {
        use winreg::enums::{
            HKEY_CLASSES_ROOT, HKEY_CURRENT_CONFIG, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
            HKEY_USERS, KEY_READ,
        };
        let key = key.for_user(self.user.as_deref());
        let root = winreg::RegKey::predef(match key.hive {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
            Hive::ClassesRoot => HKEY_CLASSES_ROOT,
            Hive::Users => HKEY_USERS,
            Hive::CurrentConfig => HKEY_CURRENT_CONFIG,
        });
        root.open_subkey_with_flags(&key.subkey, KEY_READ)
    }
}

#[cfg(windows)]
impl Registry for WinRegistry {
    fn key_exists(&self, key: &RegKeyPath) -> bool {
        match self.open(key) {
            Ok(_) => true,
            Err(error) => error.kind() == std::io::ErrorKind::PermissionDenied,
        }
    }

    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool {
        self.open(key)
            .is_ok_and(|opened| opened.get_raw_value(name).is_ok())
    }

    fn string_value(&self, key: &RegKeyPath, name: &str) -> Option<String> {
        self.open(key).ok()?.get_value::<String, _>(name).ok()
    }
}

/// An in-memory registry, for tests and non-Windows builds.
#[derive(Debug, Clone, Default)]
pub struct MemoryRegistry {
    /// Lower-cased key path → value name (lower-cased) → string data.
    keys: HashMap<String, HashMap<String, String>>,
}

impl MemoryRegistry {
    /// Adds an empty key. Its parent keys are not added.
    #[must_use]
    pub fn with_key(mut self, key: &str) -> Self {
        if let Ok(key) = RegKeyPath::parse(key) {
            self.keys.entry(key.lookup_key()).or_default();
        }
        self
    }

    /// Adds a string value, creating its key.
    #[must_use]
    pub fn with_value(mut self, key: &str, name: &str, data: &str) -> Self {
        if let Ok(key) = RegKeyPath::parse(key) {
            self.keys
                .entry(key.lookup_key())
                .or_default()
                .insert(name.to_lowercase(), data.to_owned());
        }
        self
    }
}

impl Registry for MemoryRegistry {
    fn key_exists(&self, key: &RegKeyPath) -> bool {
        self.keys.contains_key(&key.lookup_key())
    }

    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool {
        self.string_value(key, name).is_some()
    }

    fn string_value(&self, key: &RegKeyPath, name: &str) -> Option<String> {
        self.keys
            .get(&key.lookup_key())?
            .get(&name.to_lowercase())
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::{Hive, MemoryRegistry, RegKeyPath, Registry, UnsupportedHive};

    #[test]
    fn current_user_maps_to_the_given_hive() {
        let key = RegKeyPath::parse(r"HKCU\Software\Foo").unwrap();
        assert_eq!(key.for_user(None), key);
        let mapped = key.for_user(Some("S-1-5-21-9"));
        assert_eq!(mapped.hive(), Hive::Users);
        assert_eq!(mapped.to_string(), r"HKU\S-1-5-21-9\Software\Foo");
        let root = RegKeyPath::parse("HKCU").unwrap().for_user(Some("S-1"));
        assert_eq!(root.to_string(), r"HKU\S-1");
        let machine = RegKeyPath::parse(r"HKLM\Software").unwrap();
        assert_eq!(machine.for_user(Some("S-1")), machine);
    }

    #[test]
    fn parses_short_and_long_hives() {
        let key = RegKeyPath::parse(r"HKEY_CURRENT_USER\Software\\Foo\").unwrap();
        assert_eq!(key.hive(), Hive::CurrentUser);
        assert_eq!(key.subkey(), r"Software\Foo");
        assert_eq!(key.to_string(), r"HKCU\Software\Foo");
        assert_eq!(
            RegKeyPath::parse("hklm/SOFTWARE").unwrap().to_string(),
            r"HKLM\SOFTWARE"
        );
        assert_eq!(RegKeyPath::parse("HKLM").unwrap().subkey(), "");
    }

    #[test]
    fn rejects_unknown_hive() {
        assert_eq!(
            RegKeyPath::parse(r"HKXX\Software"),
            Err(UnsupportedHive(r"HKXX\Software".to_owned()))
        );
    }

    #[test]
    fn memory_registry_is_case_insensitive() {
        let registry = MemoryRegistry::default().with_value(r"HKCU\Software\Foo", "Path", "C:\\x");
        let key = RegKeyPath::parse(r"hkcu\software\foo").unwrap();
        assert!(registry.key_exists(&key));
        assert!(registry.value_exists(&key, "path"));
        assert_eq!(
            registry.string_value(&key, "PATH").as_deref(),
            Some("C:\\x")
        );
        assert!(!registry.key_exists(&RegKeyPath::parse(r"HKCU\Software\Bar").unwrap()));
    }

    #[cfg(windows)]
    #[test]
    fn windows_registry_reads_a_known_key() {
        let registry = super::WinRegistry::default();
        assert!(registry.key_exists(&RegKeyPath::parse(r"HKLM\SOFTWARE\Microsoft").unwrap()));
        assert!(!registry.key_exists(&RegKeyPath::parse(r"HKCU\Software\flushr-missing").unwrap()));
    }
}
