//! Local login state in the platform configuration directory.

use crate::error::{NeteaseError, Result};
use serde::{Deserialize, Serialize};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

/// A session for a single music account. Only persist verified sessions.
#[derive(Serialize, Deserialize, Default)]
pub struct Session {
    #[serde(rename = "MUSIC_U")]
    pub music_u: Option<String>,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("logged_in", &self.is_logged_in())
            .finish_non_exhaustive()
    }
}

impl Session {
    pub fn load() -> Result<Self> {
        match fs::read(Self::path()?) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
                NeteaseError::Other("无法读取本机登录状态，请运行 login --refresh 重新授权".into())
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Replace the previous session only once the new file has been fully written.
    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::path()?)
    }

    fn save_to(&self, path: &Path) -> Result<()> {
        if !self.is_logged_in() {
            return Err(NeteaseError::NotLoggedIn);
        }
        let dir = path
            .parent()
            .ok_or_else(|| NeteaseError::Other("invalid session path".into()))?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(tmp.as_file_mut(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn clear() -> Result<()> {
        match fs::remove_file(Self::path()?) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    pub fn cookie_header(&self) -> Option<String> {
        self.valid_value()
            .map(|v| format!("os=pc; __remember_me=true; MUSIC_U={v}"))
    }

    pub fn is_logged_in(&self) -> bool {
        self.valid_value().is_some()
    }

    fn valid_value(&self) -> Option<&str> {
        self.music_u
            .as_deref()
            .filter(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_graphic() && c != b';'))
    }

    pub fn path() -> Result<PathBuf> {
        let config = dirs::config_dir()
            .ok_or_else(|| NeteaseError::Other("cannot determine config directory".into()))?;
        Ok(config.join("ncmdump").join("session.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_atomic_update_preserves_the_previous_login_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ncmdump/session.json");
        let valid = Session {
            music_u: Some("example-value".into()),
        };
        valid.save_to(&path).unwrap();
        assert!(!format!("{valid:?}").contains("example-value"));
        for s in ["", "bad;key=value", "not\nvalid"] {
            assert!(
                Session {
                    music_u: Some(s.into())
                }
                .save_to(&path)
                .is_err()
            );
        }
        let value: Session = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(value.music_u, valid.music_u);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
        Session {
            music_u: Some("replacement".into()),
        }
        .save_to(&path)
        .unwrap();
        let value: Session = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(value.music_u.as_deref(), Some("replacement"));
    }
}
