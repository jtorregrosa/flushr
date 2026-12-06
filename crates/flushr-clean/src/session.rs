//! The user flushr cleans for: the signed-in user of the session, also when another account
//! approved the elevation prompt (OpenSpec change `interactive-user-profile`).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use flushr_scan::{
    Environment, ProjectRoots, Registry, UserProfile, system_registry, system_registry_for,
};

use crate::protect::{PROFILE_ANY, UserFolders};
use crate::registry::{RegistryEditor, system_registry_editor_for};
use crate::running::ProcessList;

/// Resolved once per process: whose environment, registry hive and folders rules use.
#[derive(Debug, Clone, Default)]
pub struct Session {
    /// The signed-in user's profile when it is not the process account's.
    user: Option<UserProfile>,
    /// Why the signed-in user could not be used, when it differs and was not resolved.
    note: Option<String>,
}

impl Session {
    /// The session of this process, detected on first use.
    #[must_use]
    pub fn current() -> &'static Self {
        static CURRENT: OnceLock<Session> = OnceLock::new();
        CURRENT.get_or_init(Self::detect)
    }

    /// Rules resolve against the process account.
    #[must_use]
    pub fn process() -> Self {
        Self::default()
    }

    /// Rules resolve against `user`.
    #[must_use]
    pub fn for_user(user: UserProfile) -> Self {
        Self {
            user: Some(user),
            note: None,
        }
    }

    fn detect() -> Self {
        match crate::os::session::other_signed_in_user() {
            Ok(None) => Self::process(),
            Ok(Some(account)) => {
                match UserProfile::read(&account.sid, &account.name, system_registry().as_ref()) {
                    Some(user) => Self::for_user(user),
                    None => Self {
                        user: None,
                        note: Some(format!(
                            "the profile of signed-in user {} could not be read; using the process account",
                            account.name
                        )),
                    },
                }
            }
            Err(error) => Self {
                user: None,
                note: Some(format!(
                    "the signed-in user could not be queried ({error}); using the process account"
                )),
            },
        }
    }

    /// The signed-in user's profile, when rules use it instead of the process account's.
    #[must_use]
    pub fn user(&self) -> Option<&UserProfile> {
        self.user.as_ref()
    }

    /// Why the signed-in user is not used although it differs, if that happened.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    fn sid(&self) -> Option<&str> {
        self.user.as_ref().map(|user| user.sid.as_str())
    }

    /// The environment rule paths resolve against.
    #[must_use]
    pub fn environment(&self) -> Environment {
        let env = Environment::from_process();
        match &self.user {
            Some(user) => env.for_user(user),
            None => env,
        }
    }

    /// The read-only registry scans use, `HKCU` being this user's hive.
    #[must_use]
    pub fn registry(&self) -> Box<dyn Registry> {
        system_registry_for(self.sid())
    }

    /// The registry editor flushes use, `HKCU` being this user's hive.
    #[must_use]
    pub fn registry_editor(&self) -> Box<dyn RegistryEditor> {
        system_registry_editor_for(self.sid())
    }

    /// The running processes, "mine" meaning this user's (for `same_user` detectors).
    #[must_use]
    pub fn processes(&self) -> ProcessList {
        ProcessList::from_system_for(self.sid())
    }

    /// The user folders that are protected from deletion.
    #[must_use]
    pub fn user_folders(&self) -> UserFolders {
        let Some(user) = &self.user else {
            return UserFolders::from_system();
        };
        let path = |value: &str| (!value.is_empty()).then(|| PathBuf::from(value));
        UserFolders {
            documents: path(&user.documents),
            desktop: path(&user.desktop),
            music: path(&user.music),
            pictures: path(&user.pictures),
            videos: path(&user.videos),
        }
    }

    /// The user's profile folder.
    #[must_use]
    pub fn home(&self) -> Option<PathBuf> {
        match &self.user {
            Some(user) => Some(user.home_dir()),
            None => std::env::var_os("USERPROFILE").map(PathBuf::from),
        }
    }
    /// Where developer projects are searched: the configured folders, or else every fixed
    /// drive and the user's profile, skipping system folders, other profiles, app data and the
    /// folders whose contents are protected (synced and media folders).
    #[must_use]
    pub fn project_roots(&self, configured: &[String]) -> ProjectRoots {
        if !configured.is_empty() {
            return ProjectRoots {
                roots: configured.iter().map(PathBuf::from).collect(),
                skip: Vec::new(),
            };
        }
        automatic_project_roots(
            &crate::os::drives::fixed_drives(),
            self.home().as_deref(),
            &self.user_folders(),
        )
    }
}

/// Drive folders that never hold projects worth searching.
const DRIVE_SKIP: [&str; 9] = [
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "$Recycle.Bin",
    "System Volume Information",
    "Recovery",
    "PerfLogs",
    "Users",
];

fn automatic_project_roots(
    drives: &[char],
    home: Option<&Path>,
    folders: &UserFolders,
) -> ProjectRoots {
    let mut roots = Vec::new();
    let mut skip = Vec::new();
    for drive in drives {
        let root = PathBuf::from(format!(r"{drive}:\"));
        skip.extend(DRIVE_SKIP.iter().map(|name| root.join(name)));
        roots.push(root);
    }
    if let Some(home) = home {
        roots.push(home.to_path_buf());
        skip.push(home.join("AppData"));
        // Scoop installs applications under the profile.
        skip.push(home.join("scoop"));
        skip.extend(PROFILE_ANY.iter().map(|name| home.join(name)));
    }
    skip.extend(
        [
            &folders.desktop,
            &folders.music,
            &folders.pictures,
            &folders.videos,
        ]
        .into_iter()
        .flatten()
        .cloned(),
    );
    ProjectRoots { roots, skip }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn automatic_project_roots_are_the_drives_and_the_profile() {
        let folders = UserFolders {
            desktop: Some(PathBuf::from(r"C:\Users\ana\Desktop")),
            ..UserFolders::default()
        };
        let roots =
            automatic_project_roots(&['C', 'D'], Some(Path::new(r"C:\Users\ana")), &folders);
        assert_eq!(
            roots.roots,
            [r"C:\", r"D:\", r"C:\Users\ana"].map(PathBuf::from)
        );
        for skipped in [
            r"C:\Windows",
            r"D:\Program Files",
            r"C:\Users",
            r"C:\Users\ana\AppData",
            r"C:\Users\ana\scoop",
            r"C:\Users\ana\OneDrive",
            r"C:\Users\ana\Desktop",
        ] {
            assert!(roots.skip.contains(&PathBuf::from(skipped)), "{skipped}");
        }
    }

    #[test]
    fn configured_project_roots_replace_the_automatic_ones() {
        let roots = Session::process().project_roots(&[r"D:\Code".to_owned()]);
        assert_eq!(roots.roots, [PathBuf::from(r"D:\Code")]);
        assert_eq!(roots.skip, Vec::<PathBuf>::new());
    }

    fn ana() -> UserProfile {
        UserProfile {
            sid: "S-1-5-21-1".to_owned(),
            name: "ana".to_owned(),
            home: r"C:\Users\ana".to_owned(),
            app_data: r"C:\Users\ana\AppData\Roaming".to_owned(),
            local_app_data: r"C:\Users\ana\AppData\Local".to_owned(),
            temp: r"C:\Users\ana\AppData\Local\Temp".to_owned(),
            documents: r"C:\Users\ana\Documents".to_owned(),
            desktop: r"C:\Users\ana\Desktop".to_owned(),
            music: String::new(),
            pictures: r"C:\Users\ana\Pictures".to_owned(),
            videos: r"C:\Users\ana\Videos".to_owned(),
        }
    }

    #[test]
    fn another_user_drives_paths_and_protected_folders() {
        let session = Session::for_user(ana());
        let env = session.environment();
        assert_eq!(
            env.get("LocalAppData").map(<[String]>::to_vec),
            Some(vec![r"C:\Users\ana\AppData\Local".to_owned()])
        );
        let folders = session.user_folders();
        assert_eq!(
            folders.documents,
            Some(PathBuf::from(r"C:\Users\ana\Documents"))
        );
        assert_eq!(folders.music, None);
        assert_eq!(session.home(), Some(PathBuf::from(r"C:\Users\ana")));
    }

    #[test]
    fn protected_paths_cover_the_signed_in_users_documents() {
        let session = Session::for_user(ana());
        let protected =
            crate::ProtectedPaths::for_windows(&session.environment(), &session.user_folders());
        assert!(protected.is_protected(std::path::Path::new(r"C:\Users\ana\Documents\notes.txt")));
    }

    #[cfg(windows)]
    #[test]
    fn own_profile_reads_like_the_process_environment() {
        // Reading the signed-in user's profile from the registry, as done for another account,
        // gives the folders the process environment has for that same user.
        let Ok(Some(account)) = crate::os::session::signed_in_user() else {
            return;
        };
        let Some(user) = UserProfile::read(&account.sid, &account.name, system_registry().as_ref())
        else {
            panic!("own profile not readable");
        };
        let same = |name: &str, value: &str| {
            if let Some(expected) = std::env::var_os(name) {
                assert!(
                    expected.to_string_lossy().eq_ignore_ascii_case(value),
                    "{name}: {expected:?} vs {value}"
                );
            }
        };
        same("USERPROFILE", &user.home);
        same("APPDATA", &user.app_data);
        same("LOCALAPPDATA", &user.local_app_data);
    }

    #[cfg(windows)]
    #[test]
    fn processes_of_the_session_user_count_as_mine() {
        // This test process belongs to the signed-in user, so it is "mine" for that SID.
        let Ok(sid) = crate::os::session::process_user_sid() else {
            return;
        };
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().into_owned();
        let user = UserProfile { sid, ..ana() };
        let list = Session::for_user(user).processes();
        assert!(list.runs_for_test(&name, true));
        let other = Session::for_user(ana()).processes();
        assert!(!other.runs_for_test(&name, true));
        assert!(other.runs_for_test(&name, false));
    }

    #[test]
    fn the_process_session_keeps_the_process_environment() {
        let session = Session::process();
        assert!(session.user().is_none());
        assert_eq!(
            session.environment().get("Path").is_some(),
            std::env::var_os("PATH").is_some()
        );
    }
}
