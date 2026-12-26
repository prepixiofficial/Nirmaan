use crate::permission::{classify_command, CommandRisk};
use anyhow::{Context, Result};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const MAX_FILE_BYTES: usize = 1_000_000;
const MAX_OUTPUT_BYTES: usize = 1_000_000;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    pub fn open(root: &Path) -> Result<Self> {
        let root = fs::canonicalize(root)
            .with_context(|| format!("workspace does not exist: {}", root.display()))?;
        if !root.is_dir() {
            anyhow::bail!("workspace is not a directory: {}", root.display());
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn resolve(&self, path: &Path) -> Result<PathBuf> {
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        let lexical = lexical_normalize(&joined);

        if lexical.starts_with(&self.root) {
            if lexical.exists() {
                let canonical = fs::canonicalize(&lexical)
                    .with_context(|| format!("could not resolve path {}", lexical.display()))?;
                if canonical.starts_with(&self.root) {
                    return Ok(canonical);
                }
            } else {
                let mut ancestor = lexical.as_path();
                let mut suffix = Vec::new();
                while !ancestor.exists() {
                    if let Some(name) = ancestor.file_name() {
                        suffix.push(name.to_os_string());
                    }
                    if let Some(parent) = ancestor.parent() {
                        ancestor = parent;
                    } else {
                        break;
                    }
                }
                if ancestor.exists() {
                    let ancestor = fs::canonicalize(ancestor)?;
                    if ancestor.starts_with(&self.root) {
                        let mut resolved = ancestor;
                        for component in suffix.iter().rev() {
                            resolved.push(component);
                        }
                        return Ok(resolved);
                    }
                }
            }
        }

        anyhow::bail!("path escapes the authorized workspace: {}", path.display())
    }

    pub fn read_file(&self, path: &Path) -> Result<String> {
        let resolved = self.resolve(path)?;
        if !resolved.is_file() {
            anyhow::bail!("not a file: {}", resolved.display());
        }
        let mut file = fs::File::open(&resolved)?;
        let mut data = Vec::new();
        file.by_ref()
            .take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut data)?;
        if data.len() > MAX_FILE_BYTES {
            anyhow::bail!(
                "file exceeds the {} byte read limit: {}",
                MAX_FILE_BYTES,
                resolved.display()
            );
        }
        String::from_utf8(data).context("file is not valid UTF-8")
    }

    #[allow(dead_code)]
    pub fn write_file(&self, path: &Path, content: &str) -> Result<()> {
        if content.len() > MAX_FILE_BYTES {
            anyhow::bail!("content exceeds the {} byte write limit", MAX_FILE_BYTES);
        }
        let resolved = self.resolve(path)?;
        if let Some(parent) = resolved.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = resolved.with_extension("nirmaan.tmp");
        fs::write(&temp, content.as_bytes())?;
        fs::rename(&temp, &resolved)?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn delete_file(&self, path: &Path) -> Result<()> {
        let resolved = self.resolve(path)?;
        if !resolved.is_file() {
            anyhow::bail!("refusing to delete a non-file: {}", resolved.display());
        }
        fs::remove_file(resolved)?;
        Ok(())
    }

    pub fn search(&self, pattern: &str) -> Result<Vec<PathBuf>> {
        if pattern.is_empty() {
            anyhow::bail!("search pattern cannot be empty");
        }
        let mut matches = Vec::new();
        search_directory(&self.root, pattern, &mut matches, 200)?;
        Ok(matches)
    }
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn search_directory(
    directory: &Path,
    pattern: &str,
    matches: &mut Vec<PathBuf>,
    limit: usize,
) -> Result<()> {
    if matches.len() >= limit {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git" || name == "target" || name == ".nirmaan" || name.starts_with(".") {
            continue;
        }
        if path.is_dir() {
            search_directory(&path, pattern, matches, limit)?;
        } else if path.is_file() {
            if let Ok(text) = fs::read_to_string(&path) {
                if text.contains(pattern) {
                    matches.push(path.strip_prefix(directory).unwrap_or(&path).to_path_buf());
                    if matches.len() >= limit {
                        return Ok(());
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn run_command(command: &str, cwd: &Path) -> Result<ToolOutput> {
    match classify_command(command) {
        CommandRisk::PrivilegeEscalation => {
            anyhow::bail!("privilege escalation commands are denied");
        }
        CommandRisk::HighRisk => {
            anyhow::bail!("high-risk command is denied");
        }
        CommandRisk::Routine => {}
    }

    let mut process = if cfg!(windows) {
        let mut shell = Command::new("cmd");
        shell.arg("/C").arg(command);
        shell
    } else {
        let mut shell = Command::new("sh");
        shell.arg("-c").arg(command);
        shell
    };
    process
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = process.spawn().context("could not start command")?;
    let started = Instant::now();
    loop {
        if let Some(exit_status) = child.try_wait()? {
            let mut stdout = String::new();
            if let Some(pipe) = child.stdout.take() {
                pipe.take(MAX_OUTPUT_BYTES as u64 + 1)
                    .read_to_string(&mut stdout)
                    .ok();
            }
            let mut stderr = String::new();
            if let Some(pipe) = child.stderr.take() {
                pipe.take(MAX_OUTPUT_BYTES as u64 + 1)
                    .read_to_string(&mut stderr)
                    .ok();
            }
            return Ok(ToolOutput {
                exit_code: exit_status.code(),
                stdout: truncate_utf8(stdout),
                stderr: truncate_utf8(stderr),
            });
        }
        if started.elapsed() >= COMMAND_TIMEOUT {
            child.kill()?;
            let _ = child.wait();
            anyhow::bail!("command timed out after 30 seconds");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn truncate_utf8(mut value: String) -> String {
    if value.len() <= MAX_OUTPUT_BYTES {
        return value;
    }
    value.truncate(MAX_OUTPUT_BYTES);
    while !value.is_char_boundary(value.len()) {
        value.pop();
    }
    value.push_str("\n[output truncated]");
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn read_and_write_stay_in_workspace() {
        let root = tempdir().unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        assert_eq!(workspace.root(), fs::canonicalize(root.path()).unwrap());
        workspace
            .write_file(Path::new("src/main.rs"), "fn main() {}")
            .unwrap();
        assert_eq!(
            workspace.read_file(Path::new("src/main.rs")).unwrap(),
            "fn main() {}"
        );
    }

    #[test]
    fn delete_only_removes_a_file() {
        let root = tempdir().unwrap();
        fs::write(root.path().join("remove.txt"), "temporary").unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        workspace.delete_file(Path::new("remove.txt")).unwrap();
        assert!(!root.path().join("remove.txt").exists());
    }

    #[test]
    fn traversal_is_rejected() {
        let root = tempdir().unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        assert!(workspace.read_file(Path::new("../outside.txt")).is_err());
    }

    #[test]
    fn symlink_escape_is_rejected() {
        #[cfg(unix)]
        {
            let root = tempdir().unwrap();
            let outside = tempdir().unwrap();
            fs::write(outside.path().join("secret.txt"), "secret").unwrap();
            std::os::unix::fs::symlink(outside.path(), root.path().join("outside")).unwrap();
            let workspace = Workspace::open(root.path()).unwrap();
            assert!(workspace
                .read_file(Path::new("outside/secret.txt"))
                .is_err());
        }
    }

    #[test]
    fn search_excludes_common_generated_paths() {
        let root = tempdir().unwrap();
        fs::create_dir(root.path().join("target")).unwrap();
        fs::write(root.path().join("target/output.txt"), "needle").unwrap();
        fs::write(root.path().join("main.rs"), "needle").unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        let matches = workspace.search("needle").unwrap();
        assert_eq!(matches, vec![PathBuf::from("main.rs")]);
    }

    #[test]
    fn routine_command_reports_output() {
        let root = tempdir().unwrap();
        let command = if cfg!(windows) {
            "echo nirmaan"
        } else {
            "printf nirmaan"
        };
        let output = run_command(command, root.path()).unwrap();
        assert_eq!(output.exit_code, Some(0));
        assert!(output.stdout.trim() == "nirmaan");
        assert!(output.stderr.is_empty());
    }

    #[test]
    fn dangerous_command_is_denied() {
        let root = tempdir().unwrap();
        assert!(run_command("rm -rf /tmp/nirmaan-never", root.path()).is_err());
    }
}
