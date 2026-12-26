use anyhow::Result;
use std::{fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub origin: String,
    pub body: String,
}

pub fn parse_skill(markdown: &str, origin: &str) -> Option<Skill> {
    let mut name = None;
    let mut description = None;
    let mut body = markdown;
    if let Some(stripped) = markdown.strip_prefix("---\n") {
        if let Some(end) = stripped.find("\n---") {
            let frontmatter = &stripped[..end];
            body = stripped[end + 4..].trim_start();
            for line in frontmatter.lines() {
                let (key, value) = line.split_once(':')?;
                match key.trim() {
                    "name" => name = Some(value.trim().trim_matches('"').to_string()),
                    "description" => description = Some(value.trim().trim_matches('"').to_string()),
                    _ => {}
                }
            }
        }
    }
    Some(Skill {
        name: name.unwrap_or_else(|| "unnamed".into()),
        description: description.unwrap_or_default(),
        origin: origin.into(),
        body: body.trim().to_string(),
    })
}

pub fn list_skills(root: &Path) -> Vec<Skill> {
    let mut skills = Vec::new();
    skills.extend(built_in_skills());

    if let Some(home) = dirs::home_dir() {
        scan_directory(&home.join(".nirmaan/skills"), "user", &mut skills);
    }
    scan_directory(&root.join(".nirmaan/skills"), "project", &mut skills);
    skills
}

fn built_in_skills() -> Vec<Skill> {
    [
        (
            "code-review",
            "Review changes for correctness, maintainability, and regressions.",
            "Inspect the diff and tests before proposing changes. Do not modify files.",
        ),
        (
            "debugging",
            "Diagnose failures and verify root causes.",
            "Reproduce the issue, isolate the smallest failing case, and verify the fix.",
        ),
        (
            "testing",
            "Design and run focused automated tests.",
            "Use the repository test runner and keep tests deterministic.",
        ),
    ]
    .iter()
    .map(|(name, description, body)| Skill {
        name: (*name).into(),
        description: (*description).into(),
        origin: "built-in".into(),
        body: (*body).into(),
    })
    .collect()
}

fn scan_directory(directory: &Path, origin: &str, skills: &mut Vec<Skill>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let skill_file = if path.join("SKILL.md").is_file() {
            path.join("SKILL.md")
        } else if path.is_file() && path.extension().is_some_and(|extension| extension == "md") {
            path
        } else {
            continue;
        };
        if let Ok(markdown) = fs::read_to_string(&skill_file) {
            if let Some(skill) = parse_skill(&markdown, origin) {
                if let Some(existing) = skills.iter_mut().find(|item| item.name == skill.name) {
                    *existing = skill;
                } else {
                    skills.push(skill);
                }
            }
        }
    }
}

pub fn show_skills(root: &Path) -> Result<()> {
    let skills = list_skills(root);
    println!("Skills");
    for skill in skills {
        println!(
            "- {} [{}] — {}",
            skill.name,
            skill.origin,
            if skill.description.is_empty() {
                "No description"
            } else {
                &skill.description
            }
        );
    }
    println!("Third-party skills are instructions, not executable installers.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_skill_frontmatter() {
        let markdown =
            "---\nname: rust-review\ndescription: Review Rust code.\n---\nInspect the diff.";
        let skill = parse_skill(markdown, "project").unwrap();
        assert_eq!(skill.name, "rust-review");
        assert_eq!(skill.description, "Review Rust code.");
        assert_eq!(skill.body, "Inspect the diff.");
    }

    #[test]
    fn project_skill_overrides_builtin_by_name() {
        let root = tempdir().unwrap();
        let dir = root.path().join(".nirmaan/skills/debugging");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            "---\nname: debugging\ndescription: Project-specific debugging.\n---\nUse local fixtures.",
        )
        .unwrap();
        let skills = list_skills(root.path());
        let skill = skills
            .iter()
            .find(|skill| skill.name == "debugging")
            .unwrap();
        assert_eq!(skill.origin, "project");
        assert_eq!(skill.description, "Project-specific debugging.");
    }
}
