//! Small path checks shared by command handlers and archive installers.

use std::path::{Component, Path};

/// Accept a filename, not a path. Check both separator styles because metadata
/// can be received on one OS and installed on another.
pub fn is_safe_filename(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with([' ', '.'])
        || name
            .chars()
            .any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        || name.chars().any(|c| matches!(c, '/' | '\\' | ':'))
        || name.chars().any(char::is_control)
    {
        return false;
    }

    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    }) {
        return false;
    }
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

/// Reject archive paths that are absolute, contain traversal, or use Windows
/// path syntax. Zip entries conventionally use forward slashes.
pub fn is_safe_archive_path(relative: &str) -> bool {
    !relative.is_empty()
        && !relative.starts_with('/')
        && !relative.starts_with('\\')
        && !relative
            .chars()
            .any(|c| c == '\\' || c == ':' || c.is_control())
        && relative.split('/').all(is_safe_filename)
}

/// Confirm that a destination's parent and, if present, the destination
/// itself still resolve beneath the root after directories have been created.
pub fn destination_is_within(root: &Path, destination: &Path) -> bool {
    let Some(parent) = destination.parent() else {
        return false;
    };
    canonical_path_is_within(root, parent)
        && (!destination.exists() || canonical_path_is_within(root, destination))
}

/// True only when an existing path resolves inside an existing root. This
/// follows symlinks and junctions, unlike lexical `Path::starts_with` checks.
pub fn canonical_path_is_within(root: &Path, candidate: &Path) -> bool {
    match (root.canonicalize(), candidate.canonicalize()) {
        (Ok(root), Ok(candidate)) => candidate.starts_with(root),
        _ => false,
    }
}

/// Directory-relative writes use capability-based filesystem operations, so
/// resolving an intermediate component cannot escape the opened directory.
pub fn open_root(root: &Path) -> std::io::Result<cap_std::fs::Dir> {
    cap_std::fs::Dir::open_ambient_dir(root, cap_std::ambient_authority())
}

pub fn portable_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|part| match part {
            Component::Normal(name) => name.to_str().is_some_and(is_safe_filename),
            _ => false,
        })
}

pub struct StagedFile {
    root: cap_std::fs::Dir,
    temp: std::path::PathBuf,
}

impl StagedFile {
    pub fn new(root: &cap_std::fs::Dir) -> std::io::Result<(Self, cap_std::fs::File)> {
        let root = root.try_clone()?;
        let temp = std::path::PathBuf::from(format!(".berry-{}.part", uuid::Uuid::new_v4()));
        let file = root.open_with(
            &temp,
            cap_std::fs::OpenOptions::new().write(true).create_new(true),
        )?;
        Ok((Self { root, temp }, file))
    }

    pub fn commit(self, destination: &Path) -> std::io::Result<()> {
        self.root.rename(&self.temp, &self.root, destination)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = self.root.remove_file(&self.temp);
    }
}

pub fn write_confined(
    root: &cap_std::fs::Dir,
    destination: &Path,
    source: &mut impl std::io::Read,
) -> std::io::Result<()> {
    if !portable_relative(destination) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsafe destination",
        ));
    }
    if let Some(parent) = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        root.create_dir_all(parent)?;
    }
    let (staged, mut file) = StagedFile::new(root)?;
    std::io::copy(source, &mut file)?;
    drop(file);
    staged.commit(destination)
}

pub fn extract_archive(
    archive: &mut zip::ZipArchive<std::fs::File>,
    root: &cap_std::fs::Dir,
    prefixes: &[&str],
) -> crate::error::Result<()> {
    use std::io::Read;

    let mut remaining = 16 * 1024 * 1024 * 1024_u64;
    if archive.len() > 250_000 {
        return Err(crate::error::AetherError::msg(
            "The archive contains too many entries.",
        ));
    }
    for prefix in prefixes {
        for index in 0..archive.len() {
            let entry = archive.by_index(index)?;
            let name = entry.name()?;
            let Some(relative) = name.strip_prefix(prefix) else {
                continue;
            };
            let relative = relative.trim_end_matches('/');
            if entry.is_symlink() || !is_safe_archive_path(relative) {
                continue;
            }
            if relative.split('/').any(is_private_filename) {
                continue;
            }
            let destination = std::path::PathBuf::from(relative);
            if entry.is_dir() {
                root.create_dir_all(destination)?;
                continue;
            }
            let length = entry.size();
            remaining = remaining.checked_sub(length).ok_or_else(|| {
                crate::error::AetherError::msg("The archive expands beyond the extraction limit.")
            })?;
            write_confined(root, &destination, &mut entry.take(length))?;
        }
    }
    Ok(())
}

/// Launcher and developer credential files never travel with packs or imports.
pub fn is_private_filename(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("launcher_accounts")
        || name.starts_with("launcher_profiles")
        || name.starts_with("clientid")
        || name.starts_with(".env")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || matches!(
            name.as_str(),
            "accounts.json" | "auth.json" | "credentials.json" | "tokens.json" | "instance.json"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn archive_cannot_create_directories_through_an_outside_symlink() {
        let world = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), world.path().join("saves")).unwrap();
        let root = open_root(world.path()).unwrap();
        let result = write_confined(&root, Path::new("saves/new/level.dat"), &mut &b"world"[..]);
        assert!(result.is_err());
        assert!(!outside.path().join("new").exists());
    }

    #[test]
    fn archive_paths_must_be_portable_and_relative() {
        assert!(is_safe_archive_path("mods/a.jar"));
        for path in [
            "../a",
            "/a",
            "a/./b",
            "C:/b",
            "a\\b",
            "a/NUL.txt",
            "a /b",
            "a//b",
        ] {
            assert!(!is_safe_archive_path(path), "{path}");
        }
    }
}
