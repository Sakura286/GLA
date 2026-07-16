use std::{
    collections::HashMap,
    ffi::OsString,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
    pub runtime: Option<PathBuf>,
}

#[derive(Debug, Error)]
pub enum PathError {
    #[error("HOME is unavailable")]
    MissingHome,
    #[error("cannot prepare application directory: {0}")]
    Io(#[from] std::io::Error),
}

impl AppPaths {
    pub fn resolve(home: &Path, environment: &HashMap<String, OsString>) -> Self {
        let xdg = |name: &str| {
            environment
                .get(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        Self {
            config: xdg("XDG_CONFIG_HOME")
                .unwrap_or_else(|| home.join(".config"))
                .join("gla"),
            data: xdg("XDG_DATA_HOME")
                .unwrap_or_else(|| home.join(".local/share"))
                .join("gla"),
            state: xdg("XDG_STATE_HOME")
                .unwrap_or_else(|| home.join(".local/state"))
                .join("gla"),
            cache: xdg("XDG_CACHE_HOME")
                .unwrap_or_else(|| home.join(".cache"))
                .join("gla"),
            runtime: xdg("XDG_RUNTIME_DIR").map(|path| path.join("gla")),
        }
    }

    pub fn current() -> Result<Self, PathError> {
        let environment: HashMap<String, OsString> = [
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
            "XDG_RUNTIME_DIR",
        ]
        .into_iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (name.to_owned(), value)))
        .collect();
        let home = environment
            .get("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or(PathError::MissingHome)?;
        Ok(Self::resolve(&home, &environment))
    }

    pub fn prepare_private(&self) -> Result<(), PathError> {
        for path in [
            Some(&self.config),
            Some(&self.data),
            Some(&self.state),
            Some(&self.cache),
            self.runtime.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            std::fs::create_dir_all(path)?;
            #[cfg(unix)]
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, ffi::OsString, os::unix::fs::PermissionsExt, path::Path};

    use super::AppPaths;

    #[test]
    fn xdg_path_service_uses_overrides_and_standard_fallbacks() {
        let mut environment = HashMap::new();
        environment.insert("XDG_DATA_HOME".into(), OsString::from("/xdg/data"));
        environment.insert("XDG_RUNTIME_DIR".into(), OsString::from("/run/user/1000"));

        let paths = AppPaths::resolve(Path::new("/home/tester"), &environment);

        assert_eq!(paths.config, Path::new("/home/tester/.config/gla"));
        assert_eq!(paths.data, Path::new("/xdg/data/gla"));
        assert_eq!(paths.state, Path::new("/home/tester/.local/state/gla"));
        assert_eq!(paths.cache, Path::new("/home/tester/.cache/gla"));
        assert_eq!(
            paths.runtime.as_deref(),
            Some(Path::new("/run/user/1000/gla"))
        );
    }

    #[test]
    fn application_directories_are_created_with_private_permissions() {
        let directory = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            config: directory.path().join("config"),
            data: directory.path().join("data"),
            state: directory.path().join("state"),
            cache: directory.path().join("cache"),
            runtime: Some(directory.path().join("runtime")),
        };

        paths.prepare_private().unwrap();

        for path in [
            &paths.config,
            &paths.data,
            &paths.state,
            &paths.cache,
            paths.runtime.as_ref().unwrap(),
        ] {
            let mode = path.metadata().unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "unexpected mode for {}", path.display());
        }
    }
}
