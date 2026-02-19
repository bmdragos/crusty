//! MCP (Model Context Protocol) server mode.
//! Runs over stdio, exposing Claude Code config as MCP tools.

use std::io::{self, BufRead, Write};
use std::path::Path;

use color_eyre::eyre::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::ConfigStore;

#[derive(Debug, Deserialize)]
struct Request {
    #[allow(dead_code)]
    jsonrpc: String,
    id: Option<Value>,
    method: String,
    params: Option<Value>,
}

#[derive(Debug, Serialize)]
struct Response {
    jsonrpc: String,
    id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i64,
    message: String,
}

impl Response {
    fn ok(id: Option<Value>, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id,
            result: Some(result),
            error: None,
        }
    }

    fn err(id: Option<Value>, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
            }),
        }
    }

    fn tool_result(id: Option<Value>, text: &str, is_error: bool) -> Self {
        Self::ok(
            id,
            json!({
                "content": [{"type": "text", "text": text}],
                "isError": is_error,
            }),
        )
    }
}

const TOOLS: &str = r#"[
  {
    "name": "list_mcp_servers",
    "description": "List all configured MCP servers across all scopes (global ~/.claude.json and project .mcp.json). Shows server name, scope (global/project), transport type, and command.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "list_plugins",
    "description": "List all installed Claude Code plugins with their enabled/disabled state and version info.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "list_permissions",
    "description": "List all permission rules (allow/deny) from both global and project settings.local.json files.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "scope": {
          "type": "string",
          "enum": ["global", "project", "all"],
          "description": "Which scope to list permissions for. Defaults to 'all'."
        }
      },
      "required": []
    }
  },
  {
    "name": "list_skills",
    "description": "List all installed Claude Code skills with their names and descriptions.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "toggle_plugin",
    "description": "Enable or disable a Claude Code plugin by toggling its state in ~/.claude/settings.json.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "name": {
          "type": "string",
          "description": "The plugin identifier, e.g. 'swift-lsp@claude-plugins-official'"
        },
        "enabled": {
          "type": "boolean",
          "description": "Set to true to enable, false to disable"
        }
      },
      "required": ["name", "enabled"]
    }
  },
  {
    "name": "add_permission",
    "description": "Add a permission rule to settings.local.json. Rules control what tools Claude Code can use without asking.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "rule": {
          "type": "string",
          "description": "The permission rule, e.g. 'Bash(git push:*)' or 'WebSearch'"
        },
        "category": {
          "type": "string",
          "enum": ["allow", "deny"],
          "description": "Whether to allow or deny this rule"
        },
        "scope": {
          "type": "string",
          "enum": ["global", "project"],
          "description": "Which scope to add the rule to. Defaults to 'global'."
        }
      },
      "required": ["rule", "category"]
    }
  },
  {
    "name": "remove_permission",
    "description": "Remove a permission rule from settings.local.json.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "rule": {
          "type": "string",
          "description": "The exact permission rule to remove"
        },
        "scope": {
          "type": "string",
          "enum": ["global", "project"],
          "description": "Which scope to remove from. Defaults to 'global'."
        }
      },
      "required": ["rule"]
    }
  },
  {
    "name": "demote_mcp_server",
    "description": "Move an MCP server from global scope (~/.claude.json) to project scope (.mcp.json). This makes the server only available in the current project instead of globally.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "name": {
          "type": "string",
          "description": "The MCP server name to demote"
        }
      },
      "required": ["name"]
    }
  },
  {
    "name": "promote_mcp_server",
    "description": "Move an MCP server from project scope (.mcp.json) to global scope (~/.claude.json). This makes the server available in all projects.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "name": {
          "type": "string",
          "description": "The MCP server name to promote"
        }
      },
      "required": ["name"]
    }
  },
  {
    "name": "add_mcp_server",
    "description": "Add a new MCP server configuration.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "name": {
          "type": "string",
          "description": "The server name (used as the key in mcpServers)"
        },
        "command": {
          "type": "string",
          "description": "The command to run the server"
        },
        "args": {
          "type": "array",
          "items": { "type": "string" },
          "description": "Command arguments"
        },
        "scope": {
          "type": "string",
          "enum": ["global", "project"],
          "description": "Where to add the server. Defaults to 'global'."
        }
      },
      "required": ["name", "command"]
    }
  },
  {
    "name": "remove_mcp_server",
    "description": "Remove an MCP server configuration.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "name": {
          "type": "string",
          "description": "The server name to remove"
        },
        "scope": {
          "type": "string",
          "enum": ["global", "project"],
          "description": "Which scope to remove from. Defaults to 'global'."
        }
      },
      "required": ["name"]
    }
  },
  {
    "name": "list_projects",
    "description": "List all Claude Code projects with their stats (cost, lines added/removed, session count). Data comes from ~/.claude.json projects map.",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "required": []
    }
  },
  {
    "name": "search_transcripts",
    "description": "Search across all transcript first messages to find conversations matching a query string.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "query": {
          "type": "string",
          "description": "The search query to match against transcript first messages"
        }
      },
      "required": ["query"]
    }
  },
  {
    "name": "get_settings",
    "description": "Get the full contents of a Claude Code settings file as JSON.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "file": {
          "type": "string",
          "enum": ["global_settings", "global_settings_local", "project_settings", "project_settings_local", "claude_json"],
          "description": "Which settings file to read"
        }
      },
      "required": ["file"]
    }
  }
]"#;

pub fn run_mcp_server(project_dir: Option<&Path>) -> Result<()> {
    let mut config = ConfigStore::load(project_dir)?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) if l.trim().is_empty() => continue,
            Ok(l) => l,
            Err(_) => break,
        };

        let response = match serde_json::from_str::<Request>(&line) {
            Ok(req) => handle_request(req, &mut config),
            Err(_) => Some(Response::err(None, -32700, "Parse error")),
        };

        if let Some(resp) = response {
            let json = serde_json::to_string(&resp).unwrap_or_default();
            writeln!(out, "{json}").unwrap_or(());
            out.flush().unwrap_or(());
        }
    }

    Ok(())
}

fn handle_request(req: Request, config: &mut ConfigStore) -> Option<Response> {
    // Notifications have no id, need no response
    if req.id.is_none() {
        return None;
    }

    let id = req.id;
    let params = req.params.unwrap_or(Value::Null);

    match req.method.as_str() {
        "initialize" => Some(Response::ok(
            id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "crusty",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }),
        )),

        "tools/list" => {
            let tools: Value = serde_json::from_str(TOOLS).unwrap_or(json!([]));
            Some(Response::ok(id, json!({ "tools": tools })))
        }

        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let args = &params["arguments"];
            Some(dispatch_tool(id, name, args, config))
        }

        "ping" => Some(Response::ok(id, json!({}))),

        _ => Some(Response::err(
            id,
            -32601,
            format!("Method not found: {}", req.method),
        )),
    }
}

fn dispatch_tool(
    id: Option<Value>,
    name: &str,
    args: &Value,
    config: &mut ConfigStore,
) -> Response {
    match name {
        "list_mcp_servers" => tool_list_mcp_servers(id, config),
        "list_plugins" => tool_list_plugins(id, config),
        "list_permissions" => tool_list_permissions(id, args, config),
        "list_skills" => tool_list_skills(id, config),
        "toggle_plugin" => tool_toggle_plugin(id, args, config),
        "add_permission" => tool_add_permission(id, args, config),
        "remove_permission" => tool_remove_permission(id, args, config),
        "demote_mcp_server" => tool_demote_mcp(id, args, config),
        "promote_mcp_server" => tool_promote_mcp(id, args, config),
        "add_mcp_server" => tool_add_mcp_server(id, args, config),
        "remove_mcp_server" => tool_remove_mcp_server(id, args, config),
        "list_projects" => tool_list_projects(id, config),
        "search_transcripts" => tool_search_transcripts(id, args, config),
        "get_settings" => tool_get_settings(id, args, config),
        _ => Response::err(id, -32602, format!("Unknown tool: {name}")),
    }
}

// ── Tool implementations ──

fn tool_list_mcp_servers(id: Option<Value>, config: &ConfigStore) -> Response {
    let mut lines = Vec::new();
    lines.push("# MCP Servers\n".to_string());

    if !config.user_mcp_servers.is_empty() {
        lines.push("## Global (~/.claude.json)\n".to_string());
        let mut names: Vec<&String> = config.user_mcp_servers.keys().collect();
        names.sort();
        for name in names {
            let server = &config.user_mcp_servers[name];
            lines.push(format!(
                "- **{}**: {} `{}`",
                name,
                server.transport(),
                server.display_command()
            ));
        }
    }

    if !config.project_mcp_servers.is_empty() {
        lines.push("\n## Project (.mcp.json)\n".to_string());
        let mut names: Vec<&String> = config.project_mcp_servers.keys().collect();
        names.sort();
        for name in names {
            let server = &config.project_mcp_servers[name];
            lines.push(format!(
                "- **{}**: {} `{}`",
                name,
                server.transport(),
                server.display_command()
            ));
        }
    }

    if config.user_mcp_servers.is_empty() && config.project_mcp_servers.is_empty() {
        lines.push("No MCP servers configured.".to_string());
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_list_plugins(id: Option<Value>, config: &ConfigStore) -> Response {
    let states = config.plugin_enabled_states();
    if states.is_empty() {
        return Response::tool_result(id, "No plugins installed.", false);
    }

    let mut lines = vec!["# Plugins\n".to_string()];
    for (name, enabled) in &states {
        let status = if *enabled { "enabled" } else { "disabled" };
        lines.push(format!("- **{name}**: {status}"));
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_list_permissions(id: Option<Value>, args: &Value, config: &ConfigStore) -> Response {
    let scope = args["scope"].as_str().unwrap_or("all");
    let mut lines = vec!["# Permissions\n".to_string()];

    let show_global = scope == "all" || scope == "global";
    let show_project = scope == "all" || scope == "project";

    if show_global {
        lines.push("## Global\n".to_string());
        let allow = config.global_settings_local.allow_rules();
        let deny = config.global_settings_local.deny_rules();
        if allow.is_empty() && deny.is_empty() {
            lines.push("(no rules)\n".to_string());
        }
        if !allow.is_empty() {
            lines.push("### Allow".to_string());
            for r in allow {
                lines.push(format!("- `{r}`"));
            }
        }
        if !deny.is_empty() {
            lines.push("\n### Deny".to_string());
            for r in deny {
                lines.push(format!("- `{r}`"));
            }
        }
    }

    if show_project {
        lines.push("\n## Project\n".to_string());
        let allow = config.project_settings_local.allow_rules();
        let deny = config.project_settings_local.deny_rules();
        if allow.is_empty() && deny.is_empty() {
            lines.push("(no rules)".to_string());
        }
        if !allow.is_empty() {
            lines.push("### Allow".to_string());
            for r in allow {
                lines.push(format!("- `{r}`"));
            }
        }
        if !deny.is_empty() {
            lines.push("\n### Deny".to_string());
            for r in deny {
                lines.push(format!("- `{r}`"));
            }
        }
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_list_skills(id: Option<Value>, config: &ConfigStore) -> Response {
    if config.skills.is_empty() {
        return Response::tool_result(id, "No skills installed.", false);
    }

    let mut lines = vec![format!("# Skills ({})\n", config.skills.len())];
    for skill in &config.skills {
        if skill.description.is_empty() {
            lines.push(format!("- **{}**", skill.name));
        } else {
            lines.push(format!("- **{}**: {}", skill.name, skill.description));
        }
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_toggle_plugin(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(name) = args["name"].as_str() else {
        return Response::tool_result(id, "Error: 'name' parameter required", true);
    };
    let Some(enabled) = args["enabled"].as_bool() else {
        return Response::tool_result(id, "Error: 'enabled' parameter required (boolean)", true);
    };

    config
        .global_settings
        .enabled_plugins
        .insert(name.to_string(), enabled);

    if let Err(e) = config.save_global_settings() {
        return Response::tool_result(id, &format!("Error saving: {e}"), true);
    }

    let state = if enabled { "enabled" } else { "disabled" };
    Response::tool_result(id, &format!("Plugin '{name}' {state}."), false)
}

fn tool_add_permission(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(rule) = args["rule"].as_str() else {
        return Response::tool_result(id, "Error: 'rule' parameter required", true);
    };
    let Some(category) = args["category"].as_str() else {
        return Response::tool_result(id, "Error: 'category' parameter required", true);
    };
    let scope = args["scope"].as_str().unwrap_or("global");

    let settings = match scope {
        "project" => &mut config.project_settings_local,
        _ => &mut config.global_settings_local,
    };

    let perms = settings.ensure_permissions();
    match category {
        "allow" => {
            if !perms.allow.contains(&rule.to_string()) {
                perms.allow.push(rule.to_string());
            }
        }
        "deny" => {
            if !perms.deny.contains(&rule.to_string()) {
                perms.deny.push(rule.to_string());
            }
        }
        _ => return Response::tool_result(id, "Error: category must be 'allow' or 'deny'", true),
    }

    let save_result = match scope {
        "project" => config.save_project_settings_local(),
        _ => config.save_global_settings_local(),
    };

    if let Err(e) = save_result {
        return Response::tool_result(id, &format!("Error saving: {e}"), true);
    }

    Response::tool_result(
        id,
        &format!("Added {category} rule: `{rule}` ({scope} scope)"),
        false,
    )
}

fn tool_remove_permission(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(rule) = args["rule"].as_str() else {
        return Response::tool_result(id, "Error: 'rule' parameter required", true);
    };
    let scope = args["scope"].as_str().unwrap_or("global");

    let settings = match scope {
        "project" => &mut config.project_settings_local,
        _ => &mut config.global_settings_local,
    };

    let perms = settings.ensure_permissions();
    let removed_allow = perms.allow.iter().position(|r| r == rule).map(|i| perms.allow.remove(i));
    let removed_deny = perms.deny.iter().position(|r| r == rule).map(|i| perms.deny.remove(i));

    if removed_allow.is_none() && removed_deny.is_none() {
        return Response::tool_result(id, &format!("Rule '{rule}' not found in {scope} scope"), true);
    }

    let save_result = match scope {
        "project" => config.save_project_settings_local(),
        _ => config.save_global_settings_local(),
    };

    if let Err(e) = save_result {
        return Response::tool_result(id, &format!("Error saving: {e}"), true);
    }

    Response::tool_result(id, &format!("Removed rule: `{rule}` from {scope} scope"), false)
}

fn tool_demote_mcp(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(name) = args["name"].as_str() else {
        return Response::tool_result(id, "Error: 'name' parameter required", true);
    };

    let Some(server) = config.user_mcp_servers.remove(name) else {
        return Response::tool_result(
            id,
            &format!("MCP server '{name}' not found in global scope"),
            true,
        );
    };

    config
        .project_mcp_servers
        .insert(name.to_string(), server);

    if let Err(e) = config.save_user_claude_json() {
        return Response::tool_result(id, &format!("Error saving ~/.claude.json: {e}"), true);
    }
    if let Err(e) = config.save_project_mcp() {
        return Response::tool_result(id, &format!("Error saving .mcp.json: {e}"), true);
    }

    Response::tool_result(
        id,
        &format!("Demoted '{name}' from global (~/.claude.json) to project (.mcp.json)"),
        false,
    )
}

fn tool_promote_mcp(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(name) = args["name"].as_str() else {
        return Response::tool_result(id, "Error: 'name' parameter required", true);
    };

    let Some(server) = config.project_mcp_servers.remove(name) else {
        return Response::tool_result(
            id,
            &format!("MCP server '{name}' not found in project scope"),
            true,
        );
    };

    config.user_mcp_servers.insert(name.to_string(), server);

    if let Err(e) = config.save_user_claude_json() {
        return Response::tool_result(id, &format!("Error saving ~/.claude.json: {e}"), true);
    }
    if let Err(e) = config.save_project_mcp() {
        return Response::tool_result(id, &format!("Error saving .mcp.json: {e}"), true);
    }

    Response::tool_result(
        id,
        &format!("Promoted '{name}' from project (.mcp.json) to global (~/.claude.json)"),
        false,
    )
}

fn tool_add_mcp_server(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(name) = args["name"].as_str() else {
        return Response::tool_result(id, "Error: 'name' parameter required", true);
    };
    let Some(command) = args["command"].as_str() else {
        return Response::tool_result(id, "Error: 'command' parameter required", true);
    };
    let scope = args["scope"].as_str().unwrap_or("global");

    let cmd_args: Vec<String> = args["args"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let server = crate::config::mcp::McpServer {
        r#type: Some("stdio".into()),
        command: Some(command.into()),
        args: cmd_args,
        env: std::collections::HashMap::new(),
        url: None,
        extra: std::collections::HashMap::new(),
    };

    let save_result = match scope {
        "project" => {
            config
                .project_mcp_servers
                .insert(name.to_string(), server);
            config.save_project_mcp()
        }
        _ => {
            config.user_mcp_servers.insert(name.to_string(), server);
            config.save_user_claude_json()
        }
    };

    if let Err(e) = save_result {
        return Response::tool_result(id, &format!("Error saving: {e}"), true);
    }

    Response::tool_result(
        id,
        &format!("Added MCP server '{name}' to {scope} scope"),
        false,
    )
}

fn tool_remove_mcp_server(id: Option<Value>, args: &Value, config: &mut ConfigStore) -> Response {
    let Some(name) = args["name"].as_str() else {
        return Response::tool_result(id, "Error: 'name' parameter required", true);
    };
    let scope = args["scope"].as_str().unwrap_or("global");

    let (removed, save_result) = match scope {
        "project" => {
            let r = config.project_mcp_servers.remove(name);
            (r.is_some(), config.save_project_mcp())
        }
        _ => {
            let r = config.user_mcp_servers.remove(name);
            (r.is_some(), config.save_user_claude_json())
        }
    };

    if !removed {
        return Response::tool_result(
            id,
            &format!("MCP server '{name}' not found in {scope} scope"),
            true,
        );
    }

    if let Err(e) = save_result {
        return Response::tool_result(id, &format!("Error saving: {e}"), true);
    }

    Response::tool_result(
        id,
        &format!("Removed MCP server '{name}' from {scope} scope"),
        false,
    )
}

fn tool_list_projects(id: Option<Value>, config: &ConfigStore) -> Response {
    if config.projects.is_empty() {
        return Response::tool_result(id, "No projects found.", false);
    }

    let mut lines = vec![format!("# Projects ({})\n", config.projects.len())];

    for p in &config.projects {
        let session_count = p.sessions.len();
        lines.push(format!(
            "- **{}** — ${:.2}, +{}/−{} lines, {} sessions",
            p.name, p.cost, p.lines_added, p.lines_removed, session_count
        ));
        lines.push(format!("  Path: `{}`", p.path));
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_search_transcripts(id: Option<Value>, args: &Value, config: &ConfigStore) -> Response {
    let Some(query) = args["query"].as_str() else {
        return Response::tool_result(id, "Error: 'query' parameter required", true);
    };

    let lower = query.to_lowercase();
    let mut matches = Vec::new();

    for p in &config.projects {
        for s in &p.sessions {
            if s.first_message.to_lowercase().contains(&lower) {
                matches.push((p, s));
            }
        }
    }

    if matches.is_empty() {
        return Response::tool_result(
            id,
            &format!("No transcripts matching '{query}'"),
            false,
        );
    }

    let mut lines = vec![format!(
        "# Transcript Search: '{}' ({} matches)\n",
        query,
        matches.len()
    )];
    for (project, session) in &matches {
        lines.push(format!(
            "- **{}** ({})",
            project.name, session.session_id
        ));
        lines.push(format!("  {}", session.first_message));
        lines.push(format!("  Path: `{}`", project.path));
    }

    Response::tool_result(id, &lines.join("\n"), false)
}

fn tool_get_settings(id: Option<Value>, args: &Value, config: &ConfigStore) -> Response {
    let Some(file) = args["file"].as_str() else {
        return Response::tool_result(id, "Error: 'file' parameter required", true);
    };

    let json_str = match file {
        "global_settings" => serde_json::to_string_pretty(&config.global_settings).ok(),
        "global_settings_local" => serde_json::to_string_pretty(&config.global_settings_local).ok(),
        "project_settings" => serde_json::to_string_pretty(&config.project_settings).ok(),
        "project_settings_local" => {
            serde_json::to_string_pretty(&config.project_settings_local).ok()
        }
        "claude_json" => serde_json::to_string_pretty(&config.user_claude_json).ok(),
        _ => {
            return Response::tool_result(
                id,
                &format!("Unknown file: {file}. Use: global_settings, global_settings_local, project_settings, project_settings_local, claude_json"),
                true,
            )
        }
    };

    match json_str {
        Some(s) => Response::tool_result(id, &format!("```json\n{s}\n```"), false),
        None => Response::tool_result(id, "Error serializing settings", true),
    }
}
