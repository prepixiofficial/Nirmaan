use anyhow::{Context, Result};
use std::{fs, path::Path, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMemory {
    pub path: PathBuf,
    pub content: String,
}

pub fn read(root: &Path) -> Result<Option<ProjectMemory>> {
    let path = root.join(".nirmaan/memory/project.md");
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(ProjectMemory {
        path,
        content: fs::read_to_string(root.join(".nirmaan/memory/project.md"))
            .context("could not read project memory")?,
    }))
}

pub fn write(root: &Path, content: &str) -> Result<PathBuf> {
    if looks_sensitive(content) {
        anyhow::bail!("memory content contains a likely credential or secret and was not saved");
    }
    let directory = root.join(".nirmaan/memory");
    fs::create_dir_all(&directory)?;
    let path = directory.join("project.md");
    let temporary = directory.join("project.md.nirmaan.tmp");
    fs::write(&temporary, content)?;
    fs::rename(&temporary, &path)?;
    Ok(path)
}

pub fn clear(root: &Path) -> Result<()> {
    let path = root.join(".nirmaan/memory/project.md");
    if path.is_file() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn looks_sensitive(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();
    [
        "api_key=",
        "api-key=",
        "password=",
        "access_token=",
        "ghp_",
        "github_pat_",
        "sk-",
        "bearer ",
    ]
    .iter()
    .any(|marker| lowered.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn memory_round_trip_is_local() {
        let root = tempdir().unwrap();
        let path = write(root.path(), "Use Rust 2021 and Cargo.").unwrap();
        assert!(path.is_file());
        let memory = read(root.path()).unwrap().unwrap();
        assert_eq!(memory.content, "Use Rust 2021 and Cargo.");
        clear(root.path()).unwrap();
        assert!(read(root.path()).unwrap().is_none());
    }

    #[test]
    fn likely_secrets_are_rejected() {
        let root = tempdir().unwrap();
        assert!(write(root.path(), "api_key=ghp_example").is_err());
        assert!(write(root.path(), "bearer secret").is_err());
    }
}
