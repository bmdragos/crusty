use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct InstalledPlugins {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub plugins: HashMap<String, Vec<PluginInstall>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstall {
    pub scope: String,
    pub install_path: String,
    pub version: String,
    pub installed_at: String,
    pub last_updated: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit_sha: Option<String>,
}

impl InstalledPlugins {
    /// Get a flat list of (plugin_key, latest_version_info) pairs
    pub fn plugin_list(&self) -> Vec<(&str, &PluginInstall)> {
        self.plugins
            .iter()
            .filter_map(|(name, installs)| installs.first().map(|i| (name.as_str(), i)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_installed_plugins() {
        let json = serde_json::json!({
            "version": 2,
            "plugins": {
                "swift-lsp@claude-plugins-official": [{
                    "scope": "user",
                    "installPath": "/path/to/swift-lsp/1.0.0",
                    "version": "1.0.0",
                    "installedAt": "2025-12-31T01:24:26.736Z",
                    "lastUpdated": "2025-12-31T01:24:26.736Z"
                }],
                "axiom@axiom-marketplace": [{
                    "scope": "user",
                    "installPath": "/path/to/axiom/1.0.4",
                    "version": "1.0.4",
                    "installedAt": "2025-12-31T01:24:26.736Z",
                    "lastUpdated": "2025-12-31T01:24:26.736Z",
                    "gitCommitSha": "636ae6905269f7e7322d85b5b55c287e1edefdd4"
                }]
            }
        });
        let plugins: InstalledPlugins = serde_json::from_value(json).unwrap();
        assert_eq!(plugins.version, 2);
        assert_eq!(plugins.plugins.len(), 2);

        let list = plugins.plugin_list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn roundtrip_plugins() {
        let json = r#"{"version":2,"plugins":{}}"#;
        let plugins: InstalledPlugins = serde_json::from_str(json).unwrap();
        let output = serde_json::to_string(&plugins).unwrap();
        let reparsed: InstalledPlugins = serde_json::from_str(&output).unwrap();
        assert_eq!(reparsed.version, 2);
    }
}
