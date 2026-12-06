//! The environment rule paths are resolved against.

use std::collections::HashMap;

use crate::profile::UserProfile;

/// Environment variables plus the extra names CleanerML rules expect on Windows.
///
/// Lookups of `%Name%` references are case-insensitive. Some names have more than one value
/// (`%WindowsSystem%`), and the built-in cleaner variables `$$ProgramFiles$$`,
/// `$$CommonProgramFiles$$` and `$$WindowsSystem$$` are provided here too.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// Upper-cased name → values.
    vars: HashMap<String, Vec<String>>,
    /// Built-in cleaner variable name (as written in rules) → values.
    builtins: HashMap<String, Vec<String>>,
}

impl Environment {
    /// Reads the process environment and the user's Documents folder.
    #[must_use]
    pub fn from_process() -> Self {
        let mut pairs: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        let has_documents = pairs
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case("Documents"));
        if !has_documents
            && let Some(dirs) = directories::UserDirs::new()
            && let Some(documents) = dirs.document_dir().and_then(|path| path.to_str())
        {
            pairs.push(("Documents".to_owned(), documents.to_owned()));
        }
        Self::from_pairs(pairs)
    }

    /// Builds an environment from explicit `NAME=value` pairs, deriving the extra names.
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut vars: HashMap<String, Vec<String>> = HashMap::new();
        for (key, value) in pairs {
            vars.insert(key.as_ref().to_uppercase(), vec![value.as_ref().to_owned()]);
        }
        let mut env = Self {
            vars,
            builtins: HashMap::new(),
        };
        env.derive();
        env
    }

    /// This environment with the per-user names pointing at `user`'s profile: `UserProfile`,
    /// `AppData`, `LocalAppData`, `LocalAppDataLow`, `Temp`, `Tmp`, `Documents`, `UserName`,
    /// `HomeDrive` and `HomePath`. Machine-wide names are kept.
    #[must_use]
    pub fn for_user(&self, user: &UserProfile) -> Self {
        let mut vars = self.vars.clone();
        let (drive, path) = match user.home.split_once(':') {
            Some((letter, rest)) => (format!("{letter}:"), rest.to_owned()),
            None => (String::new(), user.home.clone()),
        };
        for (name, value) in [
            ("USERPROFILE", user.home.as_str()),
            ("APPDATA", user.app_data.as_str()),
            ("LOCALAPPDATA", user.local_app_data.as_str()),
            ("TEMP", user.temp.as_str()),
            ("TMP", user.temp.as_str()),
            ("DOCUMENTS", user.documents.as_str()),
            ("USERNAME", user.name.as_str()),
            ("HOMEDRIVE", drive.as_str()),
            ("HOMEPATH", path.as_str()),
        ] {
            vars.insert(name.to_owned(), vec![value.to_owned()]);
        }
        vars.remove("LOCALAPPDATALOW");
        let mut env = Self {
            vars,
            builtins: HashMap::new(),
        };
        env.derive();
        env
    }

    fn single(&self, name: &str) -> Option<&str> {
        self.vars
            .get(name)
            .and_then(|values| values.first())
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    fn derive(&mut self) {
        if !self.vars.contains_key("WINDOWSSYSTEM")
            && let Some(windir) = self.single("WINDIR")
        {
            let windir = windir.trim_end_matches(['\\', '/']);
            let values = vec![format!("{windir}\\System32"), format!("{windir}\\SysWOW64")];
            self.vars.insert("WINDOWSSYSTEM".to_owned(), values);
        }
        if !self.vars.contains_key("LOCALAPPDATALOW")
            && let Some(local) = self.single("LOCALAPPDATA")
            && let Some((parent, _)) = local.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/'])
        {
            let value = format!("{parent}\\LocalLow");
            self.vars.insert("LOCALAPPDATALOW".to_owned(), vec![value]);
        }
        if !self.vars.contains_key("COMMONAPPDATA")
            && let Some(data) = self.single("PROGRAMDATA")
        {
            let value = data.to_owned();
            self.vars.insert("COMMONAPPDATA".to_owned(), vec![value]);
        }
        if !self.vars.contains_key("DOCUMENTS")
            && let Some(profile) = self.single("USERPROFILE")
        {
            let value = format!("{}\\Documents", profile.trim_end_matches(['\\', '/']));
            self.vars.insert("DOCUMENTS".to_owned(), vec![value]);
        }

        let program_files = self.unique(&["PROGRAMFILES", "PROGRAMFILES(X86)"]);
        let common_files = self.unique(&["COMMONPROGRAMFILES", "COMMONPROGRAMFILES(X86)"]);
        let system = self.vars.get("WINDOWSSYSTEM").cloned().unwrap_or_default();
        self.builtins
            .insert("ProgramFiles".to_owned(), program_files);
        self.builtins
            .insert("CommonProgramFiles".to_owned(), common_files);
        self.builtins.insert("WindowsSystem".to_owned(), system);
    }

    /// Values of the named variables, without case-insensitive duplicates.
    fn unique(&self, names: &[&str]) -> Vec<String> {
        let mut values: Vec<String> = Vec::new();
        for value in names.iter().filter_map(|name| self.single(name)) {
            if !values.iter().any(|seen| seen.eq_ignore_ascii_case(value)) {
                values.push(value.to_owned());
            }
        }
        values
    }

    /// Values of `%name%`, matched case-insensitively. `None` when undefined.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[String]> {
        self.vars.get(&name.to_uppercase()).map(Vec::as_slice)
    }

    /// Values of the built-in cleaner variable `$$name$$`, if `name` is one.
    #[must_use]
    pub fn builtin(&self, name: &str) -> Option<&[String]> {
        self.builtins.get(name).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;
    use crate::profile::UserProfile;

    fn env() -> Environment {
        Environment::from_pairs([
            ("LOCALAPPDATA", r"C:\Users\a\AppData\Local"),
            ("WINDIR", r"C:\Windows"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("CommonProgramFiles", r"C:\Program Files\Common Files"),
            ("ProgramData", r"C:\ProgramData"),
            ("USERPROFILE", r"C:\Users\a"),
        ])
    }

    #[test]
    fn lookup_is_case_insensitive() {
        assert_eq!(
            env().get("LocalAppData"),
            Some([r"C:\Users\a\AppData\Local".to_owned()].as_slice())
        );
        assert_eq!(env().get("Nope"), None);
    }

    #[test]
    fn derived_names() {
        let env = env();
        assert_eq!(
            env.get("WindowsSystem").map(<[String]>::to_vec),
            Some(vec![
                r"C:\Windows\System32".to_owned(),
                r"C:\Windows\SysWOW64".to_owned()
            ])
        );
        assert_eq!(
            env.get("LocalAppDataLow").map(<[String]>::to_vec),
            Some(vec![r"C:\Users\a\AppData\LocalLow".to_owned()])
        );
        assert_eq!(
            env.get("CommonAppData").map(<[String]>::to_vec),
            Some(vec![r"C:\ProgramData".to_owned()])
        );
        assert_eq!(
            env.get("Documents").map(<[String]>::to_vec),
            Some(vec![r"C:\Users\a\Documents".to_owned()])
        );
    }

    #[test]
    fn builtin_variables() {
        let env = env();
        assert_eq!(
            env.builtin("ProgramFiles").map(<[String]>::to_vec),
            Some(vec![
                r"C:\Program Files".to_owned(),
                r"C:\Program Files (x86)".to_owned()
            ])
        );
        assert_eq!(
            env.builtin("CommonProgramFiles").map(<[String]>::to_vec),
            Some(vec![r"C:\Program Files\Common Files".to_owned()])
        );
        assert_eq!(env.builtin("profile"), None);
    }

    #[test]
    fn per_user_names_follow_the_profile() {
        let user = UserProfile {
            sid: "S-1".to_owned(),
            name: "ana".to_owned(),
            home: r"C:\Users\ana".to_owned(),
            app_data: r"C:\Users\ana\AppData\Roaming".to_owned(),
            local_app_data: r"C:\Users\ana\AppData\Local".to_owned(),
            temp: r"C:\Users\ana\AppData\Local\Temp".to_owned(),
            documents: r"D:\Docs".to_owned(),
            desktop: String::new(),
            music: String::new(),
            pictures: String::new(),
            videos: String::new(),
        };
        let env = env().for_user(&user);
        let one = |name: &str| env.get(name).map(|values| values[0].clone());
        assert_eq!(one("UserProfile").as_deref(), Some(r"C:\Users\ana"));
        assert_eq!(
            one("LocalAppDataLow").as_deref(),
            Some(r"C:\Users\ana\AppData\LocalLow")
        );
        assert_eq!(
            one("Tmp").as_deref(),
            Some(r"C:\Users\ana\AppData\Local\Temp")
        );
        assert_eq!(one("Documents").as_deref(), Some(r"D:\Docs"));
        assert_eq!(one("HomeDrive").as_deref(), Some("C:"));
        assert_eq!(one("HomePath").as_deref(), Some(r"\Users\ana"));
        assert_eq!(one("ProgramData").as_deref(), Some(r"C:\ProgramData"));
        assert!(
            env.builtin("ProgramFiles")
                .is_some_and(|values| values.len() == 2)
        );
    }

    #[test]
    fn explicit_values_win() {
        let env = Environment::from_pairs([("Documents", r"D:\Docs"), ("USERPROFILE", r"C:\U")]);
        assert_eq!(
            env.get("documents").map(<[String]>::to_vec),
            Some(vec![r"D:\Docs".to_owned()])
        );
    }
}
