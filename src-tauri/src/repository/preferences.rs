use super::{identity::Identity, visible, Error, Scope, Session};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tokio::sync::Mutex;

const MAX_RECENTS: usize = 10;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBindings {
    pub open_repository: String,
    pub search_history: String,
    pub create_commit: String,
}

impl Default for ShortcutBindings {
    fn default() -> Self {
        Self {
            open_repository: "Mod+O".into(),
            search_history: "Mod+F".into(),
            create_commit: "Mod+Enter".into(),
        }
    }
}

impl ShortcutBindings {
    fn values(&self) -> [&str; 3] {
        [
            &self.open_repository,
            &self.search_history,
            &self.create_commit,
        ]
    }

    fn valid(&self) -> bool {
        let values = self.values();
        values.iter().all(|value| valid_shortcut(value))
            && values[0] != values[1]
            && values[0] != values[2]
            && values[1] != values[2]
    }
}

fn valid_shortcut(value: &str) -> bool {
    let parts = value.split('+').collect::<Vec<_>>();
    if !(2..=4).contains(&parts.len()) || parts[0] != "Mod" {
        return false;
    }
    let mut last_modifier = 0;
    for modifier in &parts[1..parts.len() - 1] {
        let rank = match *modifier {
            "Shift" => 1,
            "Alt" => 2,
            _ => return false,
        };
        if rank <= last_modifier {
            return false;
        }
        last_modifier = rank;
    }
    let key = parts[parts.len() - 1];
    key == "Enter"
        || key == "Space"
        || (key.len() == 1 && key.as_bytes()[0].is_ascii_uppercase())
        || (key.len() == 1 && key.as_bytes()[0].is_ascii_digit())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    #[serde(default = "remember_by_default")]
    remember_repositories: bool,
    #[serde(default)]
    identity: Identity,
    #[serde(default)]
    repositories: Vec<SavedRepository>,
    #[serde(default)]
    shortcuts: ShortcutBindings,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            remember_repositories: true,
            identity: Identity::default(),
            repositories: Vec::new(),
            shortcuts: ShortcutBindings::default(),
        }
    }
}

fn remember_by_default() -> bool {
    true
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedRepository {
    root: String,
    git_dir: String,
    common_dir: String,
    #[serde(default)]
    trusted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentRepository {
    pub id: usize,
    pub name: String,
    pub root: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub remember_repositories: bool,
    pub repositories: Vec<RecentRepository>,
    pub identity: Identity,
    pub shortcuts: ShortcutBindings,
}

pub struct Preferences {
    path: PathBuf,
    saved: Mutex<Saved>,
}

impl Preferences {
    pub fn load(path: PathBuf) -> Self {
        let mut saved: Saved = fs::metadata(&path)
            .ok()
            .filter(|metadata| metadata.len() <= 64 * 1024)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        saved.repositories.truncate(MAX_RECENTS);
        if !saved.shortcuts.valid() {
            saved.shortcuts = ShortcutBindings::default();
        }
        Self {
            path,
            saved: Mutex::new(saved),
        }
    }

    pub async fn settings(&self) -> AppSettings {
        let saved = self.saved.lock().await;
        AppSettings {
            remember_repositories: saved.remember_repositories,
            repositories: saved
                .repositories
                .iter()
                .enumerate()
                .filter_map(|(id, entry)| {
                    let root = decode_path(&entry.root).ok()?;
                    let name = root.file_name().unwrap_or(root.as_os_str());
                    Some(RecentRepository {
                        id,
                        name: visible(Path::new(name)),
                        root: visible(&root),
                    })
                })
                .collect(),
            identity: saved.identity.clone(),
            shortcuts: saved.shortcuts.clone(),
        }
    }

    pub async fn set_shortcut(
        &self,
        action: String,
        shortcut: String,
    ) -> Result<AppSettings, Error> {
        if !valid_shortcut(&shortcut) {
            return Err(Error::InvalidRequest);
        }
        let mut saved = self.saved.lock().await;
        let mut next = saved.shortcuts.clone();
        match action.as_str() {
            "openRepository" => next.open_repository = shortcut,
            "searchHistory" => next.search_history = shortcut,
            "createCommit" => next.create_commit = shortcut,
            _ => return Err(Error::InvalidRequest),
        }
        if !next.valid() {
            return Err(Error::InvalidRequest);
        }
        saved.shortcuts = next;
        self.persist(&saved)?;
        drop(saved);
        Ok(self.settings().await)
    }

    pub async fn set_identity(&self, name: String, email: String) -> Result<AppSettings, Error> {
        let identity = Identity::new(name, email)?;
        let mut saved = self.saved.lock().await;
        saved.identity = identity;
        self.persist(&saved)?;
        drop(saved);
        Ok(self.settings().await)
    }

    pub async fn scope(&self, id: usize) -> Result<Scope, Error> {
        let saved = self.saved.lock().await;
        let entry = saved.repositories.get(id).ok_or(Error::InvalidRequest)?;
        let expected = Scope {
            selected: decode_path(&entry.root)?,
            root: decode_path(&entry.root)?,
            git_dir: decode_path(&entry.git_dir)?,
            common_dir: decode_path(&entry.common_dir)?,
        };
        drop(saved);
        let actual = Scope::inspect(expected.root.clone())?;
        if actual.root != expected.root
            || actual.git_dir != expected.git_dir
            || actual.common_dir != expected.common_dir
        {
            return Err(Error::ScopeChanged);
        }
        Ok(actual)
    }

    pub async fn is_trusted(&self, scope: &Scope) -> bool {
        let root = encode_path(&scope.root);
        let git_dir = encode_path(&scope.git_dir);
        let common_dir = encode_path(&scope.common_dir);
        self.saved.lock().await.repositories.iter().any(|entry| {
            entry.trusted
                && entry.root == root
                && entry.git_dir == git_dir
                && entry.common_dir == common_dir
        })
    }

    pub async fn set_remember(
        &self,
        remember: bool,
        session: Option<&Session>,
    ) -> Result<(), Error> {
        let mut saved = self.saved.lock().await;
        saved.remember_repositories = remember;
        if !remember {
            saved.repositories.clear();
        } else if let Some(session) = session {
            remember_scope(&mut saved.repositories, &session.scope);
        }
        self.persist(&saved)
    }

    pub async fn identity(&self) -> Identity {
        self.saved.lock().await.identity.clone()
    }

    pub async fn remember(&self, session: &Session) -> Result<(), Error> {
        let mut saved = self.saved.lock().await;
        if saved.remember_repositories {
            remember_scope(&mut saved.repositories, &session.scope);
            self.persist(&saved)?;
        }
        Ok(())
    }

    pub async fn remove(&self, id: usize) -> Result<(), Error> {
        let mut saved = self.saved.lock().await;
        if id >= saved.repositories.len() {
            return Err(Error::InvalidRequest);
        }
        saved.repositories.remove(id);
        self.persist(&saved)
    }

    pub async fn clear(&self) -> Result<(), Error> {
        let mut saved = self.saved.lock().await;
        saved.repositories.clear();
        self.persist(&saved)
    }

    fn persist(&self, saved: &Saved) -> Result<(), Error> {
        let parent = self.path.parent().ok_or(Error::RepositoryUnavailable)?;
        fs::create_dir_all(parent).map_err(|_| Error::RepositoryUnavailable)?;
        let bytes = serde_json::to_vec(saved).map_err(|_| Error::RepositoryUnavailable)?;
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, bytes).map_err(|_| Error::RepositoryUnavailable)?;
        fs::rename(temporary, &self.path).map_err(|_| Error::RepositoryUnavailable)
    }
}

fn remember_scope(repositories: &mut Vec<SavedRepository>, scope: &Scope) {
    let saved = SavedRepository {
        root: encode_path(&scope.root),
        git_dir: encode_path(&scope.git_dir),
        common_dir: encode_path(&scope.common_dir),
        trusted: true,
    };
    repositories.retain(|entry| entry.root != saved.root);
    repositories.insert(0, saved);
    repositories.truncate(MAX_RECENTS);
}

fn encode_path(path: &Path) -> String {
    let mut encoded = String::new();
    for byte in path.as_os_str().as_encoded_bytes() {
        use std::fmt::Write;
        let _ = write!(encoded, "{byte:02x}");
    }
    encoded
}

fn decode_path(value: &str) -> Result<PathBuf, Error> {
    if value.len() > 32 * 1024
        || !value.len().is_multiple_of(2)
        || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(Error::RepositoryUnavailable);
    }
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(Error::RepositoryUnavailable);
    }
    let bytes = pairs
        .iter()
        .map(|pair| {
            let pair = std::str::from_utf8(pair).map_err(|_| Error::RepositoryUnavailable)?;
            u8::from_str_radix(pair, 16).map_err(|_| Error::RepositoryUnavailable)
        })
        .collect::<Result<Vec<_>, _>>()?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        if !bytes.len().is_multiple_of(2) {
            return Err(Error::RepositoryUnavailable);
        }
        let (pairs, remainder) = bytes.as_chunks::<2>();
        if !remainder.is_empty() {
            return Err(Error::RepositoryUnavailable);
        }
        let wide = pairs
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&wide)))
    }
}

#[cfg(test)]
mod tests {
    use super::{valid_shortcut, Preferences};
    use std::{fs, time::SystemTime};

    #[test]
    fn accepts_only_supported_canonical_shortcuts() {
        for shortcut in [
            "Mod+O",
            "Mod+Shift+Alt+P",
            "Mod+8",
            "Mod+Enter",
            "Mod+Space",
        ] {
            assert!(valid_shortcut(shortcut), "{shortcut}");
        }
        for shortcut in [
            "O",
            "Ctrl+O",
            "Mod+Alt+Shift+P",
            "Mod+Mod+O",
            "Mod+Escape",
            "Mod+O+P",
        ] {
            assert!(!valid_shortcut(shortcut), "{shortcut}");
        }
    }

    #[test]
    fn shortcut_changes_persist_and_reject_conflicts() {
        tauri::async_runtime::block_on(async {
            let stamp = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let directory = std::env::temp_dir().join(format!(
                "gitkraft-preferences-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir(&directory).unwrap();
            let path = directory.join("preferences.json");
            let preferences = Preferences::load(path.clone());
            let updated = preferences
                .set_shortcut("searchHistory".into(), "Mod+Shift+F".into())
                .await
                .unwrap();
            assert_eq!(updated.shortcuts.search_history, "Mod+Shift+F");
            assert!(preferences
                .set_shortcut("createCommit".into(), "Mod+Shift+F".into())
                .await
                .is_err());
            let loaded = Preferences::load(path).settings().await;
            assert_eq!(loaded.shortcuts.search_history, "Mod+Shift+F");
            assert_eq!(loaded.shortcuts.create_commit, "Mod+Enter");
            fs::remove_dir_all(directory).unwrap();
        });
    }
}
