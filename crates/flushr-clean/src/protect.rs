//! Locations flushr refuses to touch, whatever a rule says.

use std::path::{Path, PathBuf};

use flushr_scan::{Environment, RegKeyPath};

/// Version-control folders: protected with all their contents wherever they are.
const VERSION_CONTROL: [&str; 4] = [".git", ".hg", ".svn", ".bzr"];

/// Profile entries (relative to `%UserProfile%`) protected with all their contents.
pub(crate) const PROFILE_ANY: [&str; 21] = [
    "Box",
    "Creative Cloud Files",
    "Dropbox",
    "Favorites",
    "Google Drive",
    "Links",
    "My Virtual Machines",
    "OneDrive",
    "Saved Games",
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".gcloud",
    ".ansible",
    ".idea",
    ".git-credentials",
    ".netrc",
    ".env",
    "Searches",
];

/// How far below a protected location the protection reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Only the location itself.
    Exact,
    /// The location and its direct children.
    Children,
    /// The location and everything below it.
    Any,
}

/// One protected location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protected {
    /// Normalized (lower-case, backslash-separated) path.
    path: String,
    /// How far the protection reaches.
    depth: Depth,
}

/// The user's known folders, as reported by the shell.
#[derive(Debug, Clone, Default)]
pub struct UserFolders {
    /// Documents.
    pub documents: Option<PathBuf>,
    /// Desktop.
    pub desktop: Option<PathBuf>,
    /// Music.
    pub music: Option<PathBuf>,
    /// Pictures.
    pub pictures: Option<PathBuf>,
    /// Videos.
    pub videos: Option<PathBuf>,
}

impl UserFolders {
    /// Reads the known folders of the current user.
    #[must_use]
    pub fn from_system() -> Self {
        let Some(dirs) = directories::UserDirs::new() else {
            return Self::default();
        };
        Self {
            documents: dirs.document_dir().map(Path::to_path_buf),
            desktop: dirs.desktop_dir().map(Path::to_path_buf),
            music: dirs.audio_dir().map(Path::to_path_buf),
            pictures: dirs.picture_dir().map(Path::to_path_buf),
            videos: dirs.video_dir().map(Path::to_path_buf),
        }
    }
}

/// The protected location list. Checks are case-insensitive.
#[derive(Debug, Clone, Default)]
pub struct ProtectedPaths {
    entries: Vec<Protected>,
}

impl ProtectedPaths {
    /// An empty list; version-control folders are still protected.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a location.
    #[must_use]
    pub fn with(mut self, path: impl AsRef<Path>, depth: Depth) -> Self {
        self.add(path.as_ref(), depth);
        self
    }

    fn add(&mut self, path: &Path, depth: Depth) {
        let path = normalize(path);
        if !path.is_empty() {
            self.entries.push(Protected { path, depth });
        }
    }

    /// The Windows list built from the environment and the user's known folders.
    #[must_use]
    pub fn for_windows(env: &Environment, folders: &UserFolders) -> Self {
        let mut list = Self::new();
        let var = |name: &str| -> Vec<PathBuf> {
            env.get(name)
                .map(|values| values.iter().map(PathBuf::from).collect())
                .unwrap_or_default()
        };
        let builtin = |name: &str| -> Vec<PathBuf> {
            env.builtin(name)
                .map(|values| values.iter().map(PathBuf::from).collect())
                .unwrap_or_default()
        };

        for drive in var("SystemDrive").into_iter().chain(var("HomeDrive")) {
            let root = PathBuf::from(format!(
                "{}\\",
                drive.display().to_string().trim_end_matches('\\')
            ));
            list.add(&root, Depth::Exact);
            for file in ["pagefile.sys", "hiberfil.sys", "swapfile.sys"] {
                list.add(&root.join(file), Depth::Exact);
            }
            list.add(&root.join("Users"), Depth::Children);
            list.add(&root.join("Boot"), Depth::Children);
            list.add(&root.join("Recovery"), Depth::Children);
        }
        for windows in var("WinDir").into_iter().chain(var("SystemRoot")) {
            list.add(&windows, Depth::Exact);
            list.add(&windows.join("System32"), Depth::Children);
        }
        for name in ["LocalAppData"] {
            for path in var(name) {
                list.add(&path, Depth::Exact);
            }
        }
        for name in ["AppData", "ProgramData", "LocalAppDataLow", "Public"] {
            for path in var(name) {
                list.add(&path, Depth::Children);
            }
        }
        for name in ["ProgramFiles", "CommonProgramFiles"] {
            for path in builtin(name) {
                list.add(&path, Depth::Children);
            }
        }
        for name in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            for path in var(name) {
                list.add(&path, Depth::Any);
            }
        }
        for profile in var("UserProfile") {
            list.add(&profile, Depth::Exact);
            for entry in PROFILE_ANY {
                list.add(&profile.join(entry), Depth::Any);
            }
        }
        if let Some(documents) = &folders.documents {
            list.add(documents, Depth::Children);
        }
        for folder in [
            &folders.desktop,
            &folders.music,
            &folders.pictures,
            &folders.videos,
        ]
        .into_iter()
        .flatten()
        {
            list.add(folder, Depth::Any);
        }
        list
    }

    /// Why `path` is protected, or `None` when it may be touched.
    #[must_use]
    pub fn check(&self, path: &Path) -> Option<String> {
        let normalized = normalize(path);
        if let Some(component) = normalized
            .split('\\')
            .find(|component| VERSION_CONTROL.contains(component))
        {
            return Some(format!("inside a `{component}` folder"));
        }
        self.entries.iter().find_map(|entry| {
            let hit = match entry.depth {
                Depth::Exact => normalized == entry.path,
                Depth::Children => {
                    normalized == entry.path
                        || parent(&normalized).is_some_and(|parent| parent == entry.path)
                }
                Depth::Any => normalized == entry.path || is_below(&normalized, &entry.path),
            };
            hit.then(|| format!("protected location `{}`", entry.path))
        })
    }

    /// Whether `path` is protected.
    #[must_use]
    pub fn is_protected(&self, path: &Path) -> bool {
        self.check(path).is_some()
    }
}

/// Why a registry key may not be touched, or `None` when it may.
///
/// Keys with fewer than three components (e.g. `HKCU\Software`) and keys of
/// unknown hives are protected.
#[must_use]
pub fn check_registry_key(key: &str) -> Option<String> {
    match RegKeyPath::parse(key) {
        Err(error) => Some(error.to_string()),
        Ok(path) => {
            let depth = 1 + path
                .subkey()
                .split('\\')
                .filter(|part| !part.is_empty())
                .count();
            (depth < 3).then(|| format!("registry key `{path}` is too close to the root"))
        }
    }
}

/// Lower-case, backslash-separated, without a trailing separator (drive roots keep it).
pub(crate) fn normalize(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    while text.ends_with('\\') && !is_drive_root(&text) && text.len() > 1 {
        text.pop();
    }
    if text.len() == 2 && text.ends_with(':') {
        text.push('\\');
    }
    text
}

fn is_drive_root(text: &str) -> bool {
    text.len() == 3 && text.as_bytes()[1] == b':'
}

fn parent(path: &str) -> Option<String> {
    let index = path.rfind('\\')?;
    let parent = &path[..index];
    if parent.len() == 2 && parent.ends_with(':') {
        Some(format!("{parent}\\"))
    } else if parent.is_empty() {
        None
    } else {
        Some(parent.to_owned())
    }
}

fn is_below(path: &str, ancestor: &str) -> bool {
    if ancestor.ends_with('\\') {
        path.len() > ancestor.len() && path.starts_with(ancestor)
    } else {
        path.len() > ancestor.len()
            && path.starts_with(ancestor)
            && path.as_bytes()[ancestor.len()] == b'\\'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> ProtectedPaths {
        let env = Environment::from_pairs([
            ("SystemDrive", "C:"),
            ("WinDir", r"C:\Windows"),
            ("UserProfile", r"C:\Users\ana"),
            ("LocalAppData", r"C:\Users\ana\AppData\Local"),
            ("AppData", r"C:\Users\ana\AppData\Roaming"),
            ("ProgramData", r"C:\ProgramData"),
            ("ProgramFiles", r"C:\Program Files"),
        ]);
        let folders = UserFolders {
            documents: Some(PathBuf::from(r"C:\Users\ana\Documents")),
            pictures: Some(PathBuf::from(r"C:\Users\ana\Pictures")),
            ..UserFolders::default()
        };
        ProtectedPaths::for_windows(&env, &folders)
    }

    #[test]
    fn exact_protects_only_the_location() {
        let list = windows();
        assert!(list.is_protected(Path::new(r"C:\Users\ana\AppData\Local")));
        assert!(list.is_protected(Path::new(r"c:\users\ANA\appdata\local\")));
        assert!(!list.is_protected(Path::new(r"C:\Users\ana\AppData\Local\Temp\a.tmp")));
        assert!(!list.is_protected(Path::new(r"C:\Users\ana\AppData\Local\Temp")));
        assert!(list.is_protected(Path::new(r"C:\")));
        assert!(list.is_protected(Path::new("C:")));
        assert!(list.is_protected(Path::new(r"C:\pagefile.sys")));
        assert!(list.is_protected(Path::new(r"C:\Windows")));
        assert!(!list.is_protected(Path::new(r"C:\Windows\Temp\x.log")));
    }

    #[test]
    fn children_protects_the_first_level() {
        let list = windows();
        assert!(list.is_protected(Path::new(r"C:\Users\ana\AppData\Roaming\Mozilla")));
        assert!(!list.is_protected(Path::new(r"C:\Users\ana\AppData\Roaming\Mozilla\cache2")));
        assert!(list.is_protected(Path::new(r"C:\Program Files\App")));
        assert!(list.is_protected(Path::new(r"C:\Windows\System32\drivers")));
        assert!(list.is_protected(Path::new(r"C:\Users\bob")));
        assert!(list.is_protected(Path::new(r"C:\Users\ana\Documents\report.docx")));
        assert!(!list.is_protected(Path::new(r"C:\Users\ana\Documents\App\cache.tmp")));
    }

    #[test]
    fn any_protects_everything_below() {
        let list = windows();
        assert!(list.is_protected(Path::new(r"C:\Users\ana\Pictures\2024\a.jpg")));
        assert!(list.is_protected(Path::new(r"C:\Users\ana\.ssh\id_ed25519")));
        assert!(list.is_protected(Path::new(r"C:\Users\ana\OneDrive\x\y.txt")));
        assert!(!list.is_protected(Path::new(r"C:\Users\ana\PicturesOld\a.jpg")));
    }

    #[test]
    fn version_control_data_is_protected_anywhere() {
        let list = ProtectedPaths::new();
        assert!(list.is_protected(Path::new(r"C:\work\app\.git\index")));
        assert!(list.is_protected(Path::new(r"D:\x\.SVN")));
        assert!(!list.is_protected(Path::new(r"C:\work\app\.github\ci.yml")));
    }

    #[test]
    fn shallow_registry_keys_are_protected() {
        assert!(check_registry_key(r"HKCU\Software").is_some());
        assert!(check_registry_key("HKEY_CURRENT_USER").is_some());
        assert!(check_registry_key(r"HKXX\Software\Demo").is_some());
        assert!(check_registry_key(r"HKCU\Software\Demo").is_none());
    }
}
