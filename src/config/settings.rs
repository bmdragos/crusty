use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// ~/.claude/settings.json
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSettings {
    #[serde(default)]
    pub enabled_plugins: HashMap<String, bool>,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_mcpjson_servers: Vec<String>,

    /// Preserve unknown fields for round-tripping
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// settings.local.json (both global and project scope)
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SettingsLocal {
    #[serde(default)]
    pub permissions: Option<Permissions>,

    #[serde(default)]
    pub hooks: Option<HashMap<String, Vec<HookDef>>>,

    /// Preserve unknown fields
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl SettingsLocal {
    pub fn permissions_count(&self) -> usize {
        self.permissions
            .as_ref()
            .map(|p| p.allow.len() + p.deny.len())
            .unwrap_or(0)
    }

    pub fn allow_rules(&self) -> &[String] {
        self.permissions
            .as_ref()
            .map(|p| p.allow.as_slice())
            .unwrap_or(&[])
    }

    pub fn deny_rules(&self) -> &[String] {
        self.permissions
            .as_ref()
            .map(|p| p.deny.as_slice())
            .unwrap_or(&[])
    }

    pub fn ensure_permissions(&mut self) -> &mut Permissions {
        self.permissions.get_or_insert_with(Permissions::default)
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Permissions {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deny: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookDef {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_global_settings() {
        let json = r#"{
            "enabledPlugins": {
                "axiom@axiom-marketplace": false,
                "swift-lsp@claude-plugins-official": true
            }
        }"#;
        let settings: GlobalSettings = serde_json::from_str(json).unwrap();
        assert_eq!(settings.enabled_plugins.len(), 2);
        assert_eq!(
            settings.enabled_plugins["axiom@axiom-marketplace"],
            false
        );
        assert_eq!(
            settings.enabled_plugins["swift-lsp@claude-plugins-official"],
            true
        );
    }

    #[test]
    fn roundtrip_preserves_unknown_fields() {
        let json = r#"{"enabledPlugins":{},"someNewField":"value","nested":{"a":1}}"#;
        let settings: GlobalSettings = serde_json::from_str(json).unwrap();
        assert!(settings.extra.contains_key("someNewField"));
        let output = serde_json::to_string(&settings).unwrap();
        let reparsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(reparsed["someNewField"], "value");
        assert_eq!(reparsed["nested"]["a"], 1);
    }

    #[test]
    fn parse_settings_local_with_permissions() {
        let json = r#"{
            "permissions": {
                "allow": ["Bash(git push:*)","WebSearch"],
                "deny": ["Bash(rm -rf:*)"]
            }
        }"#;
        let settings: SettingsLocal = serde_json::from_str(json).unwrap();
        assert_eq!(settings.allow_rules().len(), 2);
        assert_eq!(settings.deny_rules().len(), 1);
        assert_eq!(settings.permissions_count(), 3);
    }

    #[test]
    fn parse_settings_local_with_hooks() {
        let json = r#"{
            "permissions": {"allow":[]},
            "hooks": {
                "PreToolUse": [{"command":"echo hello","pattern":"Bash"}]
            }
        }"#;
        let settings: SettingsLocal = serde_json::from_str(json).unwrap();
        let hooks = settings.hooks.as_ref().unwrap();
        assert_eq!(hooks["PreToolUse"].len(), 1);
        assert_eq!(hooks["PreToolUse"][0].command, "echo hello");
    }

    #[test]
    fn empty_file_returns_default() {
        let settings: SettingsLocal = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.permissions_count(), 0);
        assert!(settings.hooks.is_none());
    }
}
