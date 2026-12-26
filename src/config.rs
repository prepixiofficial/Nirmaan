use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub model: ModelConfig,
    #[serde(default)]
    pub search: SearchConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model: ModelConfig {
                provider: "openai-compatible".into(),
                model: String::new(),
                base_url: "http://localhost:11434/v1".into(),
            },
            search: SearchConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub provider: String,
    pub model: String,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchConfig {
    pub provider: String,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            provider: "tavily".into(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> anyhow::Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        Ok(Some(toml::from_str(&std::fs::read_to_string(path)?)?))
    }
}

pub fn init_project(cwd: &Path) -> anyhow::Result<()> {
    let dir = cwd.join(".nirmaan");
    std::fs::create_dir_all(dir.join("memory"))?;
    std::fs::create_dir_all(dir.join("skills"))?;
    let config_path = dir.join("config.toml");
    if !config_path.exists() {
        std::fs::write(&config_path, toml::to_string_pretty(&Config::default())?)?;
    }
    let gitignore = cwd.join(".gitignore");
    let ignore_line = ".nirmaan/memory/\n";
    if gitignore.is_file() {
        let existing = std::fs::read_to_string(&gitignore)?;
        if !existing.lines().any(|line| line == ".nirmaan/memory/") {
            std::fs::write(&gitignore, format!("{existing}{ignore_line}"))?;
        }
    } else {
        std::fs::write(&gitignore, ignore_line)?;
    }
    println!(
        "Initialized Nirmaan configuration at {}",
        config_path.display()
    );
    Ok(())
}

pub fn show_config(cwd: &Path) -> anyhow::Result<()> {
    let path = cwd.join(".nirmaan/config.toml");
    match Config::load(&path)? {
        Some(config) => println!("{}", toml::to_string_pretty(&config)?),
        None => println!("No project config found. Run `nirmaan init`."),
    }
    Ok(())
}

pub fn show_models() -> anyhow::Result<()> {
    println!("Provider: openai-compatible (experimental)");
    println!("Set provider, model, and base_url in .nirmaan/config.toml.");
    println!("Set NIRMAAN_API_KEY in the environment for bearer authentication.");
    println!("This interface does not persist API keys.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn init_creates_project_layout_and_config() {
        let root = tempdir().unwrap();
        init_project(root.path()).unwrap();

        assert!(root.path().join(".nirmaan/config.toml").is_file());
        assert!(root.path().join(".nirmaan/memory").is_dir());
        assert!(root.path().join(".nirmaan/skills").is_dir());
        assert!(std::fs::read_to_string(root.path().join(".gitignore"))
            .unwrap()
            .lines()
            .any(|line| line == ".nirmaan/memory/"));

        let config = Config::load(&root.path().join(".nirmaan/config.toml"))
            .unwrap()
            .unwrap();
        assert_eq!(config.model.provider, "openai-compatible");
    }

    #[test]
    fn missing_config_loads_as_none() {
        let root = tempdir().unwrap();
        assert!(Config::load(&root.path().join("missing.toml"))
            .unwrap()
            .is_none());
    }
}
