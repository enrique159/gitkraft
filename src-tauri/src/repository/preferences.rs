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
struct Saved {
    #[serde(default = "remember_by_default")]
    remember_repositories: bool,
    #[serde(default)]
    identity: Identity,
    #[serde(default)]
    repositories: Vec<SavedRepository>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            remember_repositories: true,
            identity: Identity::default(),
            repositories: Vec::new(),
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
        }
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
