use super::{native_path, Error};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, PartialEq, Eq)]
pub struct Scope {
    pub selected: PathBuf,
    pub root: PathBuf,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

impl Scope {
    // Look for trust boundaries without loading Git configuration or running Git.
    // rev-parse verifies the resulting locations after explicit approval.
    pub fn inspect(selected: PathBuf) -> Result<Self, Error> {
        let selected = selected
            .canonicalize()
            .map_err(|_| Error::RepositoryUnavailable)?;
        if !selected.is_dir() {
            return Err(Error::RepositoryUnavailable);
        }
        for root in selected.ancestors() {
            let marker = root.join(".git");
            let git_dir = match fs::symlink_metadata(&marker) {
                Ok(_) if marker.is_dir() => canonical_dir(&marker)?,
                Ok(_) => {
                    let pointer = small_file(&marker, 65_536)?;
                    let path = pointer
                        .strip_prefix(b"gitdir: ")
                        .ok_or(Error::RepositoryUnavailable)?;
                    canonical_dir(&root.join(native_path(trim_newline(path))?))?
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if root.join("HEAD").is_file()
                        && root.join("objects").is_dir()
                        && root.join("refs").is_dir()
                    {
                        return Err(Error::BareRepository);
                    }
                    continue;
                }
                Err(_) => return Err(Error::RepositoryUnavailable),
            };
            let common = git_dir.join("commondir");
            let common_dir = match fs::symlink_metadata(&common) {
                Ok(_) => {
                    let pointer = small_file(&common, 65_536)?;
                    canonical_dir(&git_dir.join(native_path(trim_newline(&pointer))?))?
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => git_dir.clone(),
                Err(_) => return Err(Error::RepositoryUnavailable),
            };
            return Ok(Self {
                root: root.to_owned(),
                selected,
                git_dir,
                common_dir,
            });
        }
        Err(Error::NotRepository)
    }

    pub fn validate(&self) -> Result<(), Error> {
        if Self::inspect(self.selected.clone()).as_ref() == Ok(self) {
            Ok(())
        } else {
            Err(Error::ScopeChanged)
        }
    }
}

pub fn trim_newline(bytes: &[u8]) -> &[u8] {
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    bytes.strip_suffix(b"\r").unwrap_or(bytes)
}

pub fn small_file(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    if !path.is_file() {
        return Err(Error::RepositoryUnavailable);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::RepositoryUnavailable)?;
    if bytes.len() > limit {
        return Err(Error::LimitReached);
    }
    Ok(bytes)
}

fn canonical_dir(path: &Path) -> Result<PathBuf, Error> {
    path.canonicalize()
        .ok()
        .filter(|path| path.is_dir())
        .ok_or(Error::RepositoryUnavailable)
}
