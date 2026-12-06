//! Registry deletion, behind a port so flushes can be tested without touching the machine.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::sync::{Mutex, PoisonError};

use flushr_scan::RegKeyPath;

/// The registry operations a flush needs.
pub trait RegistryEditor: Send + Sync + fmt::Debug {
    /// Whether the key exists.
    fn key_exists(&self, key: &RegKeyPath) -> bool;
    /// Whether the key has a value with this name (`""` is the default value).
    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool;
    /// Deletes the key and everything below it.
    ///
    /// # Errors
    /// The operating system error, for example access denied.
    fn delete_key(&self, key: &RegKeyPath) -> io::Result<()>;
    /// Deletes one value of the key.
    ///
    /// # Errors
    /// The operating system error, for example access denied.
    fn delete_value(&self, key: &RegKeyPath, name: &str) -> io::Result<()>;
}

/// The registry editor of this machine, with `HKCU` as the process account's.
#[must_use]
pub fn system_registry_editor() -> Box<dyn RegistryEditor> {
    system_registry_editor_for(None)
}

/// The registry editor of this machine, with `HKCU` mapped to the hive of the user with SID
/// `user`.
#[must_use]
pub fn system_registry_editor_for(user: Option<&str>) -> Box<dyn RegistryEditor> {
    #[cfg(windows)]
    {
        Box::new(WinRegistryEditor::for_user(user))
    }
    #[cfg(not(windows))]
    {
        let _ = user;
        Box::new(MemoryRegistryEditor::default())
    }
}

/// The Windows registry.
#[cfg(windows)]
#[derive(Debug, Clone, Default)]
pub struct WinRegistryEditor {
    /// SID whose hive stands for `HKCU`; `None` for the process account.
    user: Option<String>,
}

#[cfg(windows)]
impl WinRegistryEditor {
    /// `HKCU` mapped to the hive of `user`, or the process account's when `None`.
    #[must_use]
    pub fn for_user(user: Option<&str>) -> Self {
        Self {
            user: user.map(str::to_owned),
        }
    }

    fn root(key: &RegKeyPath) -> winreg::RegKey {
        use flushr_scan::Hive;
        use winreg::enums::{
            HKEY_CLASSES_ROOT, HKEY_CURRENT_CONFIG, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
            HKEY_USERS,
        };
        winreg::RegKey::predef(match key.hive() {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
            Hive::ClassesRoot => HKEY_CLASSES_ROOT,
            Hive::Users => HKEY_USERS,
            Hive::CurrentConfig => HKEY_CURRENT_CONFIG,
        })
    }

    fn open(&self, key: &RegKeyPath, flags: u32) -> io::Result<winreg::RegKey> {
        let key = key.for_user(self.user.as_deref());
        Self::root(&key).open_subkey_with_flags(key.subkey(), flags)
    }
}

#[cfg(windows)]
impl RegistryEditor for WinRegistryEditor {
    fn key_exists(&self, key: &RegKeyPath) -> bool {
        match self.open(key, winreg::enums::KEY_READ) {
            Ok(_) => true,
            Err(error) => error.kind() == io::ErrorKind::PermissionDenied,
        }
    }

    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool {
        self.open(key, winreg::enums::KEY_READ)
            .is_ok_and(|opened| opened.get_raw_value(name).is_ok())
    }

    fn delete_key(&self, key: &RegKeyPath) -> io::Result<()> {
        // Checked before mapping: `HKCU` itself maps to `HKU\<SID>`, which has a leaf.
        if key.subkey().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "refusing to delete a hive",
            ));
        }
        let key = &key.for_user(self.user.as_deref());
        let (parent, leaf) = key.subkey().rsplit_once('\\').unwrap_or(("", key.subkey()));
        let parent = Self::root(key)
            .open_subkey_with_flags(parent, winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)?;
        parent.delete_subkey_all(leaf)
    }

    fn delete_value(&self, key: &RegKeyPath, name: &str) -> io::Result<()> {
        self.open(key, winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)?
            .delete_value(name)
    }
}

/// An in-memory registry editor, for tests and non-Windows builds.
#[derive(Debug, Default)]
pub struct MemoryRegistryEditor {
    /// Lower-cased key path → lower-cased value names.
    keys: Mutex<HashMap<String, Vec<String>>>,
}

impl MemoryRegistryEditor {
    /// Adds an empty key. Its parent keys are not added.
    #[must_use]
    pub fn with_key(self, key: &str) -> Self {
        if let Ok(key) = RegKeyPath::parse(key) {
            self.lock().entry(lookup(&key)).or_default();
        }
        self
    }

    /// Adds a value, creating its key.
    #[must_use]
    pub fn with_value(self, key: &str, name: &str) -> Self {
        if let Ok(key) = RegKeyPath::parse(key) {
            self.lock()
                .entry(lookup(&key))
                .or_default()
                .push(name.to_lowercase());
        }
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<String>>> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn lookup(key: &RegKeyPath) -> String {
    key.to_string().to_lowercase()
}

fn not_found() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

impl RegistryEditor for MemoryRegistryEditor {
    fn key_exists(&self, key: &RegKeyPath) -> bool {
        self.lock().contains_key(&lookup(key))
    }

    fn value_exists(&self, key: &RegKeyPath, name: &str) -> bool {
        self.lock()
            .get(&lookup(key))
            .is_some_and(|values| values.contains(&name.to_lowercase()))
    }

    fn delete_key(&self, key: &RegKeyPath) -> io::Result<()> {
        let target = lookup(key);
        let below = format!("{target}\\");
        let mut keys = self.lock();
        if !keys.contains_key(&target) {
            return Err(not_found());
        }
        keys.retain(|path, _| *path != target && !path.starts_with(&below));
        Ok(())
    }

    fn delete_value(&self, key: &RegKeyPath, name: &str) -> io::Result<()> {
        let mut keys = self.lock();
        let values = keys.get_mut(&lookup(key)).ok_or_else(not_found)?;
        let name = name.to_lowercase();
        let before = values.len();
        values.retain(|value| *value != name);
        if values.len() == before {
            return Err(not_found());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryRegistryEditor, RegistryEditor};
    use flushr_scan::RegKeyPath;

    fn key(path: &str) -> RegKeyPath {
        RegKeyPath::parse(path).unwrap()
    }

    #[test]
    fn memory_editor_deletes_values_alone() {
        let editor = MemoryRegistryEditor::default()
            .with_value(r"HKCU\Software\Demo", "Last")
            .with_value(r"HKCU\Software\Demo", "Keep");
        editor
            .delete_value(&key(r"hkcu\software\demo"), "LAST")
            .unwrap();
        assert!(!editor.value_exists(&key(r"HKCU\Software\Demo"), "Last"));
        assert!(editor.value_exists(&key(r"HKCU\Software\Demo"), "Keep"));
        assert!(
            editor
                .delete_value(&key(r"HKCU\Software\Demo"), "Last")
                .is_err()
        );
    }

    #[test]
    fn memory_editor_deletes_keys_with_subkeys() {
        let editor = MemoryRegistryEditor::default()
            .with_key(r"HKCU\Software\Demo\MRU")
            .with_key(r"HKCU\Software\Demo\MRU\Sub")
            .with_key(r"HKCU\Software\Demo\MRU2");
        editor.delete_key(&key(r"HKCU\Software\Demo\MRU")).unwrap();
        assert!(!editor.key_exists(&key(r"HKCU\Software\Demo\MRU\Sub")));
        assert!(editor.key_exists(&key(r"HKCU\Software\Demo\MRU2")));
        assert!(editor.delete_key(&key(r"HKCU\Software\Demo\MRU")).is_err());
    }
}
