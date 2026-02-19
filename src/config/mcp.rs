use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub env: HashMap<String, String>,
    // URL-based servers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Preserve unknown fields
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl McpServer {
    pub fn transport(&self) -> &str {
        if self.url.is_some() {
            "url"
        } else {
            self.r#type.as_deref().unwrap_or("stdio")
        }
    }

    pub fn display_command(&self) -> String {
        if let Some(ref url) = self.url {
            url.clone()
        } else if let Some(ref cmd) = self.command {
            // Show just the binary name
            cmd.rsplit('/').next().unwrap_or(cmd).to_string()
        } else {
            "(no command)".into()
        }
    }
}

/// Extract mcpServers from a JSON value (works for both ~/.claude.json and .mcp.json)
pub fn extract_mcp_servers(val: &Value) -> HashMap<String, McpServer> {
    val.get("mcpServers")
        .and_then(|v| serde_json::from_value::<HashMap<String, McpServer>>(v.clone()).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stdio_server() {
        let json = serde_json::json!({
            "mcpServers": {
                "dgx": {
                    "type": "stdio",
                    "command": "/usr/local/bin/dgx-mcp",
                    "args": ["serve"]
                }
            }
        });
        let servers = extract_mcp_servers(&json);
        assert_eq!(servers.len(), 1);
        let dgx = &servers["dgx"];
        assert_eq!(dgx.transport(), "stdio");
        assert_eq!(dgx.command.as_deref(), Some("/usr/local/bin/dgx-mcp"));
        assert_eq!(dgx.args, vec!["serve"]);
    }

    #[test]
    fn parse_npx_server() {
        let json = serde_json::json!({
            "mcpServers": {
                "XcodeBuildMCP": {
                    "command": "npx",
                    "args": ["-y", "xcodebuildmcp@latest"]
                }
            }
        });
        let servers = extract_mcp_servers(&json);
        let xcode = &servers["XcodeBuildMCP"];
        assert_eq!(xcode.transport(), "stdio");
        assert_eq!(xcode.display_command(), "npx");
    }

    #[test]
    fn parse_url_server() {
        let json = serde_json::json!({
            "mcpServers": {
                "remote": {
                    "url": "https://example.com/mcp"
                }
            }
        });
        let servers = extract_mcp_servers(&json);
        let remote = &servers["remote"];
        assert_eq!(remote.transport(), "url");
        assert_eq!(remote.display_command(), "https://example.com/mcp");
    }

    #[test]
    fn roundtrip_preserves_extra_fields() {
        let json = serde_json::json!({
            "type": "stdio",
            "command": "/usr/bin/foo",
            "customField": true
        });
        let server: McpServer = serde_json::from_value(json).unwrap();
        assert!(server.extra.contains_key("customField"));
        let output = serde_json::to_value(&server).unwrap();
        assert_eq!(output["customField"], true);
    }

    #[test]
    fn empty_mcp_servers() {
        let json = serde_json::json!({"numStartups": 100});
        let servers = extract_mcp_servers(&json);
        assert!(servers.is_empty());
    }
}
