pub mod mcp;
pub mod permissions;
pub mod plugins;
pub mod projects;
pub mod settings;
pub mod skills;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Context, Result};
use serde_json::Value;

use mcp::McpServer;
use plugins::InstalledPlugins;
use projects::ProjectInfo;
use settings::{GlobalSettings, SettingsLocal};
use skills::SkillInfo;

/// All resolved config file paths
pub struct ConfigPaths {
    pub project_dir: Option<PathBuf>,

    // Global
    pub global_settings: PathBuf,
    pub global_settings_local: PathBuf,
    pub user_claude_json: PathBuf,
    pub installed_plugins: PathBuf,
    pub skills_dir: PathBuf,

    // Project (only valid if project_dir is Some)
    pub project_settings: Option<PathBuf>,
    pub project_settings_local: Option<PathBuf>,
    pub project_mcp_json: Option<PathBuf>,

    // CLAUDE.md locations
    pub global_claude_md: PathBuf,
    pub project_claude_md: Option<PathBuf>,
    pub project_memory_dir: Option<PathBuf>,
}

impl ConfigPaths {
    pub fn resolve(project_dir: Option<&Path>) -> Result<Self> {
        let home = dirs::home_dir().ok_or_else(|| color_eyre::eyre::eyre!("Cannot find home directory"))?;
        let claude_home = home.join(".claude");

        let project_dir = project_dir.map(|p| p.to_path_buf());

        let project_settings = project_dir
            .as_ref()
            .map(|p| p.join(".claude").join("settings.json"));
        let project_settings_local = project_dir
            .as_ref()
            .map(|p| p.join(".claude").join("settings.local.json"));
        let project_mcp_json = project_dir.as_ref().map(|p| p.join(".mcp.json"));
        let project_claude_md = project_dir.as_ref().map(|p| p.join("CLAUDE.md"));

        let project_memory_dir = project_dir.as_ref().map(|p| {
            let encoded = encode_project_path(p);
            claude_home
                .join("projects")
                .join(encoded)
                .join("memory")
        });

        Ok(ConfigPaths {
            global_settings: claude_home.join("settings.json"),
            global_settings_local: claude_home.join("settings.local.json"),
            user_claude_json: home.join(".claude.json"),
            installed_plugins: claude_home.join("plugins").join("installed_plugins.json"),
            skills_dir: claude_home.join("skills"),
            project_settings,
            project_settings_local,
            project_mcp_json,
            global_claude_md: home.join("CLAUDE.md"),
            project_claude_md,
            project_memory_dir,
            project_dir,
        })
    }
}

fn encode_project_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "-")
        .replace(' ', "-")
        .replace('_', "-")
}

/// A discovered CLAUDE.md or memory file
#[derive(Debug, Clone)]
pub struct ClaudeMdFile {
    pub label: String,
    pub path: PathBuf, // used for future editing support
    pub content: String,
    pub exists: bool,
}

/// All loaded config, unified in one place
pub struct ConfigStore {
    pub paths: ConfigPaths,

    // Settings
    pub global_settings: GlobalSettings,
    pub global_settings_local: SettingsLocal,
    pub project_settings: GlobalSettings,
    pub project_settings_local: SettingsLocal,

    // MCP
    pub user_claude_json: Value,
    pub user_mcp_servers: HashMap<String, McpServer>,
    pub project_mcp_servers: HashMap<String, McpServer>,

    // Plugins
    pub installed_plugins: Option<InstalledPlugins>,

    // Skills
    pub skills: Vec<SkillInfo>,

    // Projects
    pub projects: Vec<ProjectInfo>,

    // CLAUDE.md / Memory
    pub claude_md_files: Vec<ClaudeMdFile>,
    pub memory_files: Vec<ClaudeMdFile>,
}

impl ConfigStore {
    pub fn load(project_dir: Option<&Path>) -> Result<Self> {
        let paths = ConfigPaths::resolve(project_dir)?;

        let global_settings = load_json_or_default(&paths.global_settings)
            .context("loading global settings.json")?;
        let global_settings_local = load_json_or_default(&paths.global_settings_local)
            .context("loading global settings.local.json")?;

        let project_settings = paths
            .project_settings
            .as_ref()
            .map(|p| load_json_or_default(p))
            .transpose()
            .context("loading project settings.json")?
            .unwrap_or_default();
        let project_settings_local = paths
            .project_settings_local
            .as_ref()
            .map(|p| load_json_or_default(p))
            .transpose()
            .context("loading project settings.local.json")?
            .unwrap_or_default();

        // Load ~/.claude.json and extract MCP servers
        let user_claude_json = load_value_or_default(&paths.user_claude_json)
            .context("loading ~/.claude.json")?;
        let user_mcp_servers = mcp::extract_mcp_servers(&user_claude_json);

        // Load .mcp.json
        let project_mcp_servers = paths
            .project_mcp_json
            .as_ref()
            .map(|p| {
                let val = load_value_or_default(p)?;
                Ok::<_, color_eyre::eyre::Report>(mcp::extract_mcp_servers(&val))
            })
            .transpose()?
            .unwrap_or_default();

        // Plugins
        let installed_plugins = if paths.installed_plugins.exists() {
            Some(
                load_json_or_default::<InstalledPlugins>(&paths.installed_plugins)
                    .context("loading installed_plugins.json")?,
            )
        } else {
            None
        };

        // Skills
        let skills = skills::scan_skills(&paths.skills_dir);

        // Projects
        let projects = projects::load_projects(&user_claude_json);

        // CLAUDE.md files
        let mut claude_md_files = Vec::new();
        add_claude_md(&mut claude_md_files, "~/CLAUDE.md", &paths.global_claude_md);
        if let Some(ref p) = paths.project_claude_md {
            add_claude_md(&mut claude_md_files, "./CLAUDE.md", p);
        }

        // Memory files
        let mut memory_files = Vec::new();
        if let Some(ref mem_dir) = paths.project_memory_dir {
            if mem_dir.exists() {
                if let Ok(entries) = std::fs::read_dir(mem_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().is_some_and(|e| e == "md") {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            let content =
                                std::fs::read_to_string(&path).unwrap_or_default();
                            memory_files.push(ClaudeMdFile {
                                label: name,
                                path,
                                content,
                                exists: true,
                            });
                        }
                    }
                }
            }
        }

        Ok(ConfigStore {
            paths,
            global_settings,
            global_settings_local,
            project_settings,
            project_settings_local,
            user_claude_json,
            user_mcp_servers,
            project_mcp_servers,
            installed_plugins,
            skills,
            projects,
            claude_md_files,
            memory_files,
        })
    }

    pub fn plugin_count(&self) -> usize {
        self.installed_plugins
            .as_ref()
            .map(|p| p.plugins.len())
            .unwrap_or(0)
    }

    /// Get the enabled state of all plugins
    pub fn plugin_enabled_states(&self) -> Vec<(String, bool)> {
        let Some(ref installed) = self.installed_plugins else {
            return vec![];
        };
        installed
            .plugins
            .keys()
            .map(|name| {
                let enabled = self
                    .global_settings
                    .enabled_plugins
                    .get(name)
                    .copied()
                    .unwrap_or(true);
                (name.clone(), enabled)
            })
            .collect()
    }

    /// Save global settings.json
    pub fn save_global_settings(&self) -> Result<()> {
        save_json(&self.paths.global_settings, &self.global_settings)
    }

    /// Save global settings.local.json
    pub fn save_global_settings_local(&self) -> Result<()> {
        save_json(&self.paths.global_settings_local, &self.global_settings_local)
    }

    /// Save project settings.local.json
    pub fn save_project_settings_local(&self) -> Result<()> {
        if let Some(ref path) = self.paths.project_settings_local {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            save_json(path, &self.project_settings_local)?;
        }
        Ok(())
    }

    /// Save ~/.claude.json (preserves all non-MCP fields)
    pub fn save_user_claude_json(&self) -> Result<()> {
        let mut val = self.user_claude_json.clone();
        if let Some(obj) = val.as_object_mut() {
            let servers: serde_json::Map<String, Value> = self
                .user_mcp_servers
                .iter()
                .map(|(k, v)| (k.clone(), serde_json::to_value(v).unwrap_or_default()))
                .collect();
            obj.insert("mcpServers".into(), Value::Object(servers));
        }
        save_value(&self.paths.user_claude_json, &val)
    }

    /// Save .mcp.json
    pub fn save_project_mcp(&self) -> Result<()> {
        if let Some(ref path) = self.paths.project_mcp_json {
            let servers: serde_json::Map<String, Value> = self
                .project_mcp_servers
                .iter()
                .map(|(k, v)| (k.clone(), serde_json::to_value(v).unwrap_or_default()))
                .collect();
            let mut obj = serde_json::Map::new();
            obj.insert("mcpServers".into(), Value::Object(servers));
            save_value(path, &Value::Object(obj))?;
        }
        Ok(())
    }
}

fn add_claude_md(files: &mut Vec<ClaudeMdFile>, label: &str, path: &Path) {
    let exists = path.exists();
    let content = if exists {
        std::fs::read_to_string(path).unwrap_or_default()
    } else {
        String::new()
    };
    files.push(ClaudeMdFile {
        label: label.to_string(),
        path: path.to_path_buf(),
        content,
        exists,
    });
}

fn load_json_or_default<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let content = std::fs::read_to_string(path)?;
    if content.trim().is_empty() {
        return Ok(T::default());
    }
    let val = serde_json::from_str(&content)?;
    Ok(val)
}

fn load_value_or_default(path: &Path) -> Result<Value> {
    if !path.exists() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    let content = std::fs::read_to_string(path)?;
    if content.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    let val = serde_json::from_str(&content)?;
    Ok(val)
}

fn save_json<T: serde::Serialize>(path: &Path, data: &T) -> Result<()> {
    let content = serde_json::to_string_pretty(data)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &content)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn save_value(path: &Path, data: &Value) -> Result<()> {
    let content = serde_json::to_string_pretty(data)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
