use std::path::Path;

#[derive(Debug, Clone)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
}

/// Scan skill directories and parse SKILL.md frontmatter
pub fn scan_skills(skills_dir: &Path) -> Vec<SkillInfo> {
    let mut skills = Vec::new();

    let Ok(entries) = std::fs::read_dir(skills_dir) else {
        return skills;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let skill_md = path.join("SKILL.md");
        if !skill_md.exists() {
            continue;
        }

        let dir_name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if let Some(info) = parse_skill_frontmatter(&skill_md, &dir_name) {
            skills.push(info);
        }
    }

    skills.sort_by(|a, b| a.name.cmp(&b.name));
    skills
}

/// Parse YAML frontmatter from SKILL.md without a YAML dependency.
/// Expects `---\nname: ...\ndescription: ...\n---` at the top.
fn parse_skill_frontmatter(path: &Path, dir_name: &str) -> Option<SkillInfo> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut lines = content.lines();

    // First line must be ---
    if lines.next()?.trim() != "---" {
        return Some(SkillInfo {
            name: dir_name.to_string(),
            description: String::new(),
        });
    }

    let mut name = None;
    let mut description = None;

    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            break;
        }

        if let Some(val) = trimmed.strip_prefix("name:") {
            name = Some(val.trim().to_string());
        } else if let Some(val) = trimmed.strip_prefix("description:") {
            description = Some(val.trim().to_string());
        }
    }

    Some(SkillInfo {
        name: name.unwrap_or_else(|| dir_name.to_string()),
        description: description.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parse_valid_frontmatter() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("myskill");
        std::fs::create_dir(&skill_dir).unwrap();
        let skill_md = skill_dir.join("SKILL.md");
        let mut f = std::fs::File::create(&skill_md).unwrap();
        writeln!(f, "---").unwrap();
        writeln!(f, "name: my-skill").unwrap();
        writeln!(f, "description: Does cool things with code").unwrap();
        writeln!(f, "---").unwrap();
        writeln!(f, "# My Skill").unwrap();

        let info = parse_skill_frontmatter(&skill_md, "myskill").unwrap();
        assert_eq!(info.name, "my-skill");
        assert_eq!(info.description, "Does cool things with code");
    }

    #[test]
    fn parse_missing_frontmatter() {
        let dir = tempfile::tempdir().unwrap();
        let skill_md = dir.path().join("SKILL.md");
        std::fs::write(&skill_md, "# No frontmatter here").unwrap();

        let info = parse_skill_frontmatter(&skill_md, "fallback").unwrap();
        assert_eq!(info.name, "fallback");
    }

    #[test]
    fn scan_skills_dir() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["alpha", "beta"] {
            let skill_dir = dir.path().join(name);
            std::fs::create_dir(&skill_dir).unwrap();
            std::fs::write(
                skill_dir.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: {name} skill\n---\n"),
            )
            .unwrap();
        }

        let skills = scan_skills(dir.path());
        assert_eq!(skills.len(), 2);
        assert_eq!(skills[0].name, "alpha");
        assert_eq!(skills[1].name, "beta");
    }
}
