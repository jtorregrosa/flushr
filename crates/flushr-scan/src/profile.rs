//! The profile of a user other than the process account, read from the registry.
//!
//! When another account approves flushr's elevation prompt, the process environment and
//! `HKEY_CURRENT_USER` belong to that account. The signed-in user's folders are read from the
//! profile list and from their loaded hive instead.

use std::path::PathBuf;

use crate::registry::{RegKeyPath, Registry};

const PROFILE_LIST: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const SHELL_FOLDERS: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";

/// Folders of one user's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserProfile {
    /// Security identifier, as a string (`S-1-5-21-…`).
    pub sid: String,
    /// Account name, without the domain.
    pub name: String,
    /// The profile folder (`C:\Users\name`).
    pub home: String,
    /// Roaming app data.
    pub app_data: String,
    /// Local app data.
    pub local_app_data: String,
    /// The user's temp folder.
    pub temp: String,
    /// Documents.
    pub documents: String,
    /// Desktop.
    pub desktop: String,
    /// Music.
    pub music: String,
    /// Pictures.
    pub pictures: String,
    /// Videos.
    pub videos: String,
}

impl UserProfile {
    /// Reads the profile of `sid` (account `name`) from the registry.
    ///
    /// `None` when the profile list has no folder for the SID. Known folders fall back to
    /// their default place under the profile when the user's hive does not name them, or names
    /// them with references other than `%USERPROFILE%`.
    #[must_use]
    pub fn read(sid: &str, name: &str, registry: &dyn Registry) -> Option<Self> {
        let list = RegKeyPath::parse(&format!(r"{PROFILE_LIST}\{sid}")).ok()?;
        let home = registry
            .string_value(&list, "ProfileImagePath")
            .map(|value| value.trim_end_matches(['\\', '/']).to_owned())
            .filter(|value| !value.is_empty() && !value.contains('%'))?;

        let user_key = |subkey: &str| RegKeyPath::parse(&format!(r"HKU\{sid}\{subkey}")).ok();
        let shell = user_key(SHELL_FOLDERS);
        let folder = |value: &str, default: &str| -> String {
            shell
                .as_ref()
                .and_then(|key| registry.string_value(key, value))
                .and_then(|raw| expand_profile(&raw, &home))
                .unwrap_or_else(|| format!(r"{home}\{default}"))
        };
        let app_data = folder("AppData", r"AppData\Roaming");
        let local_app_data = folder("Local AppData", r"AppData\Local");
        let temp = user_key("Environment")
            .and_then(|key| registry.string_value(&key, "TEMP"))
            .and_then(|raw| expand_profile(&raw, &home))
            .unwrap_or_else(|| format!(r"{local_app_data}\Temp"));
        Some(Self {
            sid: sid.to_owned(),
            name: name.to_owned(),
            app_data,
            local_app_data,
            temp,
            documents: folder("Personal", "Documents"),
            desktop: folder("Desktop", "Desktop"),
            music: folder("My Music", "Music"),
            pictures: folder("My Pictures", "Pictures"),
            videos: folder("My Video", "Videos"),
            home,
        })
    }

    /// The profile folder as a path.
    #[must_use]
    pub fn home_dir(&self) -> PathBuf {
        PathBuf::from(&self.home)
    }
}

/// Replaces `%USERPROFILE%` (any case) with `home`. `None` when another reference remains or
/// the result is empty.
fn expand_profile(raw: &str, home: &str) -> Option<String> {
    const NAME: &str = "%USERPROFILE%";
    let mut out = String::with_capacity(raw.len() + home.len());
    let mut rest = raw;
    while let Some(index) = rest.to_ascii_uppercase().find(NAME) {
        out.push_str(&rest[..index]);
        out.push_str(home);
        rest = &rest[index + NAME.len()..];
    }
    out.push_str(rest);
    let out = out.trim_end_matches(['\\', '/']).to_owned();
    (!out.is_empty() && !out.contains('%')).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::MemoryRegistry;

    const SID: &str = "S-1-5-21-1-2-3-1001";

    fn base() -> MemoryRegistry {
        MemoryRegistry::default().with_value(
            &format!(r"{PROFILE_LIST}\{SID}"),
            "ProfileImagePath",
            r"C:\Users\ana",
        )
    }

    #[test]
    fn defaults_without_a_hive() {
        let profile = UserProfile::read(SID, "ana", &base()).unwrap();
        assert_eq!(profile.home, r"C:\Users\ana");
        assert_eq!(profile.app_data, r"C:\Users\ana\AppData\Roaming");
        assert_eq!(profile.local_app_data, r"C:\Users\ana\AppData\Local");
        assert_eq!(profile.temp, r"C:\Users\ana\AppData\Local\Temp");
        assert_eq!(profile.documents, r"C:\Users\ana\Documents");
        assert_eq!(profile.videos, r"C:\Users\ana\Videos");
    }

    #[test]
    fn shell_folders_and_temp_from_the_hive() {
        let shell = format!(r"HKU\{SID}\{SHELL_FOLDERS}");
        let registry = base()
            .with_value(&shell, "Local AppData", r"%USERPROFILE%\AppData\Local")
            .with_value(&shell, "Personal", r"D:\Docs\")
            .with_value(&shell, "AppData", r"%SomethingElse%\Roaming")
            .with_value(
                &format!(r"HKU\{SID}\Environment"),
                "TEMP",
                r"%userprofile%\Tmp",
            );
        let profile = UserProfile::read(SID, "ana", &registry).unwrap();
        assert_eq!(profile.local_app_data, r"C:\Users\ana\AppData\Local");
        assert_eq!(profile.documents, r"D:\Docs");
        assert_eq!(profile.app_data, r"C:\Users\ana\AppData\Roaming");
        assert_eq!(profile.temp, r"C:\Users\ana\Tmp");
    }

    #[test]
    fn no_profile_folder_no_profile() {
        assert_eq!(
            UserProfile::read(SID, "ana", &MemoryRegistry::default()),
            None
        );
        let unexpanded = MemoryRegistry::default().with_value(
            &format!(r"{PROFILE_LIST}\{SID}"),
            "ProfileImagePath",
            r"%SystemDrive%\Users\ana",
        );
        assert_eq!(UserProfile::read(SID, "ana", &unexpanded), None);
    }
}
