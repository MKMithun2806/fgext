use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};
use zip::ZipArchive;

use crate::error::{FgextError, io_at};

pub fn extract(archive: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination).map_err(|e| io_at(destination, e))?;
    if archive
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        let file = fs::File::open(archive).map_err(|e| io_at(archive, e))?;
        let mut zip = ZipArchive::new(file).context("read zip archive")?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).context("read zip entry")?;
            let relative = safe_relative(Path::new(entry.name()))?;
            let target = destination.join(relative);
            if entry.is_dir() {
                fs::create_dir_all(&target).map_err(|e| io_at(&target, e))?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| io_at(parent, e))?;
            }
            let mut out = fs::File::create(&target).map_err(|e| io_at(&target, e))?;
            io::copy(&mut entry, &mut out).map_err(|e| io_at(&target, e))?;
        }
        return Ok(());
    }

    let output = Command::new("7z")
        .arg("x")
        .arg("-y")
        .arg(format!("-o{}", destination.display()))
        .arg(archive)
        .output();
    match output {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(FgextError::CommandFailed {
            program: "7z".into(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().into(),
        }
        .into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(anyhow::anyhow!(
            "{}; install p7zip/7z to extract this archive format",
            FgextError::UnsupportedArchive(archive.into())
        )),
        Err(e) => Err(io_at("7z", e).into()),
    }
}

pub fn inspect(archive: &Path) -> Result<()> {
    let temp = temp_dir("inspect");
    extract(archive, &temp)?;
    let files = files_recursively(&temp)?;
    println!("archive: {}", archive.display());
    println!("extracted entries: {}", files.len());
    for path in files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
    {
        println!(
            "installer/executable: {}",
            path.strip_prefix(&temp).unwrap_or(path).display()
        );
    }
    let _ = fs::remove_dir_all(&temp);
    Ok(())
}

pub fn files_recursively(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| io_at(&dir, e))? {
            let entry = entry.map_err(|e| io_at(&dir, e))?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    Ok(files)
}

pub fn temp_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "fgext-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ))
}

fn safe_relative(path: &Path) -> Result<PathBuf> {
    if path
        .components()
        .any(|c| matches!(c, Component::RootDir | Component::Prefix(_)))
    {
        return Err(FgextError::InvalidArchivePath(path.display().to_string()).into());
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => result.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(FgextError::InvalidArchivePath(path.display().to_string()).into());
            }
            _ => unreachable!(),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::safe_relative;
    use std::path::Path;

    #[test]
    fn rejects_archive_traversal() {
        assert!(safe_relative(Path::new("../../outside.exe")).is_err());
        assert!(safe_relative(Path::new("/outside.exe")).is_err());
        assert!(safe_relative(Path::new("game/setup.exe")).is_ok());
    }
}
