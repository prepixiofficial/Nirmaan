use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProjectContext {
    pub file_count: usize,
    pub languages: BTreeMap<String, usize>,
    pub important_files: Vec<String>,
}

pub fn discover(root: &Path) -> ProjectContext {
    let mut languages = BTreeMap::new();
    let mut important_files = Vec::new();
    let mut file_count = 0;
    discover_directory(
        root,
        root,
        &mut file_count,
        &mut languages,
        &mut important_files,
        500,
    );
    ProjectContext {
        file_count,
        languages,
        important_files,
    }
}

fn discover_directory(
    directory: &Path,
    root: &Path,
    file_count: &mut usize,
    languages: &mut BTreeMap<String, usize>,
    important_files: &mut Vec<String>,
    limit: usize,
) {
    if *file_count >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if *file_count >= limit {
            break;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git"
            || name == "target"
            || name == "node_modules"
            || name == ".nirmaan"
            || name.starts_with('.')
        {
            continue;
        }
        if path.is_dir() {
            discover_directory(&path, root, file_count, languages, important_files, limit);
        } else if path.is_file() {
            *file_count += 1;
            if let Some(language) = language_for(&path) {
                *languages.entry(language).or_insert(0) += 1;
            }
            if is_important(&name) {
                if let Ok(relative) = path.strip_prefix(root) {
                    important_files.push(relative.display().to_string());
                }
            }
        }
    }
}

fn language_for(path: &Path) -> Option<String> {
    match path.extension()?.to_str()? {
        "rs" => Some("Rust".into()),
        "ts" | "tsx" => Some("TypeScript".into()),
        "js" | "jsx" => Some("JavaScript".into()),
        "py" => Some("Python".into()),
        "go" => Some("Go".into()),
        "java" => Some("Java".into()),
        "kt" | "kts" => Some("Kotlin".into()),
        "swift" => Some("Swift".into()),
        "c" | "h" => Some("C".into()),
        "cpp" | "cc" | "cxx" | "hpp" => Some("C++".into()),
        "cs" => Some("C#".into()),
        "rb" => Some("Ruby".into()),
        "toml" => Some("TOML".into()),
        "json" => Some("JSON".into()),
        "yaml" | "yml" => Some("YAML".into()),
        "md" => Some("Markdown".into()),
        _ => None,
    }
}

fn is_important(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "readme.md"
            | "cargo.toml"
            | "package.json"
            | "pyproject.toml"
            | "go.mod"
            | "build.gradle"
            | "build.gradle.kts"
            | "makefile"
    )
}

pub fn relevant_files(root: &Path, limit: usize) -> Vec<PathBuf> {
    let context = discover(root);
    let mut files = context
        .important_files
        .into_iter()
        .map(|path| root.join(path))
        .collect::<Vec<_>>();
    collect_root_files(root, &mut files, limit);
    files.truncate(limit);
    files
}

fn collect_root_files(root: &Path, files: &mut Vec<PathBuf>, limit: usize) {
    if files.len() >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= limit {
            break;
        }
        let path = entry.path();
        if path.is_file()
            && !files.contains(&path)
            && !entry.file_name().to_string_lossy().starts_with('.')
        {
            files.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn discovers_languages_and_important_files() {
        let root = tempdir().unwrap();
        fs::create_dir(root.path().join("src")).unwrap();
        fs::write(root.path().join("Cargo.toml"), "[package]").unwrap();
        fs::write(root.path().join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(root.path().join("src/skip.txt"), "text").unwrap();

        let context = discover(root.path());
        assert_eq!(context.file_count, 3);
        assert_eq!(context.languages.get("Rust"), Some(&1));
        assert_eq!(context.languages.get("TOML"), Some(&1));
        assert!(context
            .important_files
            .iter()
            .any(|file| file == "Cargo.toml"));
    }

    #[test]
    fn excludes_generated_and_hidden_directories() {
        let root = tempdir().unwrap();
        fs::create_dir(root.path().join("target")).unwrap();
        fs::create_dir(root.path().join(".git")).unwrap();
        fs::write(root.path().join("target/out.rs"), "ignored").unwrap();
        fs::write(root.path().join(".git/config"), "ignored").unwrap();
        fs::write(root.path().join("main.rs"), "kept").unwrap();

        let context = discover(root.path());
        assert_eq!(context.file_count, 1);
    }
}
