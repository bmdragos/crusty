# crusty

A terminal UI for browsing and editing Claude Code configuration.

crusty reads all Claude Code config files — global and project-scoped — and presents them in a two-pane layout: a collapsible tree on the left, detail/edit panel on the right. It also runs as a headless MCP server (`--mcp`) exposing the same operations over JSON-RPC.

## Install

```sh
cargo install --path .
```

Or build from source:

```sh
cargo build --release
./target/release/crusty
```

## Usage

```sh
crusty                             # use cwd as project directory
crusty --project /path/to/project  # explicit project directory
crusty --mcp                       # run as MCP server (stdio JSON-RPC)
crusty --mcp --project /path       # MCP server with explicit project
```

## What it manages

| Section | Scope | Operations |
|---|---|---|
| MCP Servers | Global / Project | add, delete, promote/demote, toggle enable/disable, add from global inventory |
| Permissions | Global / Project | add allow/deny rules, delete |
| Plugins | Global | toggle enable/disable |
| Skills | Global | view (read-only) |
| Hooks | Project | view (read-only) |
| Memory | Project | view (read-only) |
| CLAUDE.md | Global / Project | view with scrolling |
| Settings | Global / Project | view raw JSON |
| Projects | Global | browse all projects, sort, filter, view sessions, switch active project |

## Config files

crusty reads and writes standard Claude Code config files:

| File | Purpose |
|---|---|
| `~/.claude.json` | Global MCP servers, project registry |
| `~/.claude/settings.json` | Enabled plugins, disabled MCP servers |
| `~/.claude/settings.local.json` | Global permission rules, hooks |
| `<project>/.mcp.json` | Project MCP servers |
| `<project>/.claude/settings.json` | Project settings |
| `<project>/.claude/settings.local.json` | Project permission rules, hooks |
| `~/.claude/plugins/installed_plugins.json` | Installed plugin metadata (read-only) |
| `~/.claude/skills/*/SKILL.md` | Skill definitions (read-only) |
| `~/.claude/projects/*/memory/*.md` | Memory files (read-only) |
| `~/CLAUDE.md`, `<project>/CLAUDE.md` | System prompt files (read-only) |

All writes use atomic rename to prevent corruption.

## Key bindings

### Global

| Key | Action |
|---|---|
| `q` | Quit |
| `Tab` | Switch focus between tree and detail pane |

### Tree pane

| Key | Action |
|---|---|
| `j` / `Down` | Next node |
| `k` / `Up` | Previous node |
| `Enter` / `l` | Open / expand |
| `h` / `Left` | Collapse / parent |

### Detail pane

| Key | Context | Action |
|---|---|---|
| `j/k` | All lists | Navigate up/down |
| `h` / `Esc` | All | Back to tree (or back to project list) |
| `d` | MCP (Global) | Demote to project `.mcp.json` |
| `p` | MCP (Project) | Promote to global `~/.claude.json` |
| `t` | MCP / Plugins | Toggle enable/disable |
| `a` | MCP | Add server (or add from inventory on inventory rows) |
| `x` | MCP / Permissions | Delete (with confirmation) |
| `a` | Permissions | Add allow rule |
| `D` | Permissions | Add deny rule |
| `s` | Project list | Cycle sort mode |
| `/` | Project list/detail | Filter |
| `Enter` | Project list | Open project detail |
| `a` / `Enter` | Project detail | Switch to that project |

## MCP server mode

With `--mcp`, crusty runs as a stdio JSON-RPC 2.0 server (protocol version `2024-11-05`) exposing these tools:

| Tool | Description |
|---|---|
| `list_mcp_servers` | List all MCP servers (global + project) |
| `add_mcp_server` | Add a new stdio MCP server |
| `remove_mcp_server` | Remove an MCP server |
| `demote_mcp_server` | Move global server to project |
| `promote_mcp_server` | Move project server to global |
| `list_permissions` | List allow/deny rules |
| `add_permission` | Add a permission rule |
| `remove_permission` | Remove a permission rule |
| `list_plugins` | List plugins with enabled state |
| `toggle_plugin` | Enable/disable a plugin |
| `list_skills` | List installed skills |
| `list_projects` | List all projects with stats |
| `search_transcripts` | Search session first-messages |
| `get_settings` | Get raw settings JSON |

To use crusty as an MCP server in Claude Code, add to your `.mcp.json`:

```json
{
  "mcpServers": {
    "crusty": {
      "type": "stdio",
      "command": "crusty",
      "args": ["--mcp"]
    }
  }
}
```

## Project structure

```
src/
├── main.rs              entry point, event loop, key handlers
├── app.rs               app state, all operations
├── mcp.rs               MCP JSON-RPC server
├── model/
│   └── tree_node.rs     tree navigation
├── config/
│   ├── mod.rs           config loading/saving
│   ├── mcp.rs           MCP server structs
│   ├── settings.rs      settings, permissions, hooks
│   ├── permissions.rs   rule parsing
│   ├── plugins.rs       plugin metadata
│   ├── projects.rs      project/session scanning
│   └── skills.rs        skill scanning
└── ui/
    ├── mod.rs           layout
    ├── tree.rs          tree pane
    ├── detail.rs        detail views
    ├── status_bar.rs    keybinding hints
    └── editor.rs        text input widget
```

## Dependencies

- [ratatui](https://github.com/ratatui/ratatui) — TUI framework
- [crossterm](https://github.com/crossterm-rs/crossterm) — terminal backend
- [serde](https://serde.rs/) / serde_json — JSON serialization
- [dirs](https://github.com/dirs-dev/dirs-rs) — home directory lookup
- [color-eyre](https://github.com/eyre-rs/color-eyre) — error reporting
