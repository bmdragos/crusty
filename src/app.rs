use std::path::Path;
use std::time::Instant;

use color_eyre::eyre::Result;

use crate::config::ConfigStore;
use crate::model::tree_node::{NodeType, Scope, TreeState};
use crate::ui::editor::InputState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSortMode {
    CostDesc,
    RecentActivity,
    LinesAdded,
    NameAsc,
}

impl ProjectSortMode {
    pub fn next(self) -> Self {
        match self {
            Self::CostDesc => Self::RecentActivity,
            Self::RecentActivity => Self::LinesAdded,
            Self::LinesAdded => Self::NameAsc,
            Self::NameAsc => Self::CostDesc,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CostDesc => "cost ▼",
            Self::RecentActivity => "recent ▼",
            Self::LinesAdded => "lines ▼",
            Self::NameAsc => "name A-Z",
        }
    }
}

#[derive(Debug, Clone)]
pub enum DetailView {
    Empty,
    McpServerList {
        scope: Scope,
        selected: usize,
    },
    PermissionList {
        scope: Scope,
        selected: usize,
    },
    PluginList {
        selected: usize,
    },
    SkillList {
        selected: usize,
    },
    SettingsView {
        scope: Scope,
    },
    ClaudeMdView {
        index: usize,
        scroll: u16,
    },
    MemoryList {
        selected: usize,
    },
    HooksList {
        scope: Scope,
        selected: usize,
    },
    InputPrompt {
        prompt: String,
        input: InputState,
        on_confirm: InputAction,
    },
    Confirm {
        message: String,
        on_yes: ConfirmAction,
    },
    ProjectList {
        selected: usize,
        sort_mode: ProjectSortMode,
        filter: String,
        filtering: bool,
    },
    ProjectDetail {
        project_idx: usize,
        selected: usize,
        filter: String,
        filtering: bool,
    },
}

#[derive(Debug, Clone)]
pub enum InputAction {
    AddPermissionAllow { scope: Scope },
    AddPermissionDeny { scope: Scope },
    AddMcpServerName { scope: Scope },
    AddMcpServerCommand { scope: Scope, name: String },
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeletePermission {
        scope: Scope,
        index: usize,
        is_allow: bool,
    },
    DeleteMcpServer {
        scope: Scope,
        name: String,
    },
}

pub struct App {
    pub config: ConfigStore,
    pub tree: TreeState,
    pub focus: Focus,
    pub detail: DetailView,
    pub should_quit: bool,
    pub status_message: Option<String>,
    pub status_time: Option<Instant>,
}

impl App {
    pub fn new(config: ConfigStore) -> Self {
        let tree = TreeState::build(&config);
        App {
            config,
            tree,
            focus: Focus::Tree,
            detail: DetailView::Empty,
            should_quit: false,
            status_message: None,
            status_time: None,
        }
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.status_message = Some(msg.into());
        self.status_time = Some(Instant::now());
    }

    pub fn tick(&mut self) {
        // Clear flash messages after 3 seconds
        if let Some(time) = self.status_time {
            if time.elapsed().as_secs() >= 3 {
                self.status_message = None;
                self.status_time = None;
            }
        }
    }

    /// Open the detail view for the currently selected tree node
    pub fn open_selected(&mut self) {
        let Some(node) = self.tree.selected_node() else {
            return;
        };

        match &node.node_type {
            NodeType::GlobalRoot | NodeType::ProjectRoot | NodeType::ClaudeMdRoot => {
                self.tree.toggle_expand();
            }
            NodeType::Settings { scope } => {
                self.detail = DetailView::SettingsView { scope: *scope };
                self.focus = Focus::Detail;
            }
            NodeType::Permissions { scope } => {
                self.detail = DetailView::PermissionList {
                    scope: *scope,
                    selected: 0,
                };
                self.focus = Focus::Detail;
            }
            NodeType::McpServers { scope } => {
                self.detail = DetailView::McpServerList {
                    scope: *scope,
                    selected: 0,
                };
                self.focus = Focus::Detail;
            }
            NodeType::Plugins => {
                self.detail = DetailView::PluginList { selected: 0 };
                self.focus = Focus::Detail;
            }
            NodeType::Skills => {
                self.detail = DetailView::SkillList { selected: 0 };
                self.focus = Focus::Detail;
            }
            NodeType::Hooks { scope } => {
                self.detail = DetailView::HooksList {
                    scope: *scope,
                    selected: 0,
                };
                self.focus = Focus::Detail;
            }
            NodeType::Memory => {
                self.detail = DetailView::MemoryList { selected: 0 };
                self.focus = Focus::Detail;
            }
            NodeType::ClaudeMdFile { index } => {
                self.detail = DetailView::ClaudeMdView {
                    index: *index,
                    scroll: 0,
                };
                self.focus = Focus::Detail;
            }
            NodeType::AllProjectsRoot => {
                self.detail = DetailView::ProjectList {
                    selected: 0,
                    sort_mode: ProjectSortMode::CostDesc,
                    filter: String::new(),
                    filtering: false,
                };
                self.focus = Focus::Detail;
            }
        }
    }

    // ── Detail navigation ──

    pub fn detail_item_count(&self) -> usize {
        match &self.detail {
            DetailView::McpServerList { scope, .. } => match scope {
                Scope::Global => self.config.user_mcp_servers.len(),
                Scope::Project => {
                    let project_count = self.config.project_mcp_servers.len();
                    let inventory_count = self.available_mcp_inventory().len();
                    // active header + project servers + inventory header + inventory items
                    2 + project_count + inventory_count
                }
            },
            DetailView::PermissionList { scope, .. } => {
                let s = match scope {
                    Scope::Global => &self.config.global_settings_local,
                    Scope::Project => &self.config.project_settings_local,
                };
                // +1 for each section header
                let allow_len = s.allow_rules().len();
                let deny_len = s.deny_rules().len();
                let headers = (if allow_len > 0 { 1 } else { 0 }) + (if deny_len > 0 { 1 } else { 0 });
                allow_len + deny_len + headers
            }
            DetailView::PluginList { .. } => self.config.plugin_enabled_states().len(),
            DetailView::SkillList { .. } => self.config.skills.len(),
            DetailView::MemoryList { .. } => self.config.memory_files.len(),
            DetailView::ProjectList {
                sort_mode, filter, ..
            } => self.compute_project_indices(*sort_mode, filter).len(),
            DetailView::ProjectDetail {
                project_idx, filter, ..
            } => self.project_session_count(*project_idx, filter),
            _ => 0,
        }
    }

    pub fn detail_move_down(&mut self) {
        let count = self.detail_item_count();
        match &mut self.detail {
            DetailView::McpServerList { selected, .. }
            | DetailView::PermissionList { selected, .. }
            | DetailView::PluginList { selected }
            | DetailView::SkillList { selected }
            | DetailView::MemoryList { selected }
            | DetailView::HooksList { selected, .. }
            | DetailView::ProjectList { selected, .. }
            | DetailView::ProjectDetail { selected, .. } => {
                if count > 0 && *selected + 1 < count {
                    *selected += 1;
                }
            }
            DetailView::ClaudeMdView { scroll, .. } => {
                *scroll = scroll.saturating_add(1);
            }
            _ => {}
        }
    }

    pub fn detail_move_up(&mut self) {
        match &mut self.detail {
            DetailView::McpServerList { selected, .. }
            | DetailView::PermissionList { selected, .. }
            | DetailView::PluginList { selected }
            | DetailView::SkillList { selected }
            | DetailView::MemoryList { selected }
            | DetailView::HooksList { selected, .. }
            | DetailView::ProjectList { selected, .. }
            | DetailView::ProjectDetail { selected, .. } => {
                if *selected > 0 {
                    *selected -= 1;
                }
            }
            DetailView::ClaudeMdView { scroll, .. } => {
                *scroll = scroll.saturating_sub(1);
            }
            _ => {}
        }
    }

    // ── MCP operations ──

    fn sorted_mcp_names(&self, scope: Scope) -> Vec<String> {
        let servers = match scope {
            Scope::Global => &self.config.user_mcp_servers,
            Scope::Project => &self.config.project_mcp_servers,
        };
        let mut names: Vec<String> = servers.keys().cloned().collect();
        names.sort();
        names
    }

    /// Global server names not already in the project, sorted.
    pub fn available_mcp_inventory(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .config
            .user_mcp_servers
            .keys()
            .filter(|name| !self.config.project_mcp_servers.contains_key(*name))
            .cloned()
            .collect();
        names.sort();
        names
    }

    /// Map the visual selected index to an active server name.
    /// For Global scope, selected maps directly. For Project scope, accounts for Active header.
    fn active_mcp_name_at(&self, scope: Scope, selected: usize) -> Option<String> {
        let names = self.sorted_mcp_names(scope);
        match scope {
            Scope::Global => names.get(selected).cloned(),
            Scope::Project => {
                if selected == 0 {
                    return None;
                } // Active header
                names.get(selected - 1).cloned()
            }
        }
    }

    /// Returns the inventory server name if the cursor is on an inventory row.
    pub fn mcp_selected_inventory_name(&self) -> Option<String> {
        let DetailView::McpServerList { scope, selected } = self.detail else {
            return None;
        };
        if scope != Scope::Project {
            return None;
        }
        let project_count = self.config.project_mcp_servers.len();
        let inv_start = project_count + 2;
        if selected < inv_start {
            return None;
        }
        let inv_idx = selected - inv_start;
        self.available_mcp_inventory().get(inv_idx).cloned()
    }

    /// Copy a global server into the project .mcp.json.
    pub fn add_mcp_from_inventory(&mut self, name: &str) -> Result<()> {
        let Some(server) = self.config.user_mcp_servers.get(name).cloned() else {
            return Ok(());
        };
        self.config
            .project_mcp_servers
            .insert(name.to_string(), server);
        self.config.save_project_mcp()?;
        self.flash(format!("Added '{name}' to project from global inventory"));
        if let DetailView::McpServerList { selected, .. } = &mut self.detail {
            *selected = 0;
        }
        self.rebuild_tree();
        Ok(())
    }

    /// Demote: move global MCP → project .mcp.json
    pub fn demote_mcp(&mut self) -> Result<()> {
        let DetailView::McpServerList { scope, selected } = self.detail else {
            return Ok(());
        };
        if scope != Scope::Global {
            self.flash("Can only demote global MCP servers");
            return Ok(());
        }

        let names = self.sorted_mcp_names(Scope::Global);
        let Some(name) = names.get(selected).cloned() else {
            return Ok(());
        };

        let Some(server) = self.config.user_mcp_servers.remove(&name) else {
            return Ok(());
        };

        self.config.project_mcp_servers.insert(name.clone(), server);
        self.config.save_user_claude_json()?;
        self.config.save_project_mcp()?;

        self.flash(format!("Demoted '{name}' to project .mcp.json"));
        // Adjust selection
        if let DetailView::McpServerList { selected, .. } = &mut self.detail {
            let new_count = self.config.user_mcp_servers.len();
            if *selected >= new_count && new_count > 0 {
                *selected = new_count - 1;
            }
        }
        self.rebuild_tree();
        Ok(())
    }

    /// Promote: move project MCP → global ~/.claude.json
    pub fn promote_mcp(&mut self) -> Result<()> {
        let DetailView::McpServerList { scope, selected } = self.detail else {
            return Ok(());
        };
        if scope != Scope::Project {
            self.flash("Can only promote project MCP servers");
            return Ok(());
        }

        let Some(name) = self.active_mcp_name_at(Scope::Project, selected) else {
            return Ok(());
        };

        let Some(server) = self.config.project_mcp_servers.remove(&name) else {
            return Ok(());
        };

        self.config.user_mcp_servers.insert(name.clone(), server);
        self.config.save_user_claude_json()?;
        self.config.save_project_mcp()?;

        self.flash(format!("Promoted '{name}' to global ~/.claude.json"));
        if let DetailView::McpServerList { selected, .. } = &mut self.detail {
            let new_count = self.config.project_mcp_servers.len();
            // Active servers are at indices 1..=new_count (header at 0)
            if new_count == 0 {
                *selected = 0;
            } else if *selected > new_count {
                *selected = new_count; // last active server
            }
        }
        self.rebuild_tree();
        Ok(())
    }

    /// Delete an MCP server (with confirm)
    pub fn delete_mcp_start(&mut self) {
        let DetailView::McpServerList { scope, selected } = self.detail else {
            return;
        };

        let Some(name) = self.active_mcp_name_at(scope, selected) else {
            return;
        };

        self.detail = DetailView::Confirm {
            message: format!("Delete MCP server '{name}'?"),
            on_yes: ConfirmAction::DeleteMcpServer { scope, name },
        };
    }

    pub fn delete_mcp(&mut self, scope: Scope, name: &str) -> Result<()> {
        match scope {
            Scope::Global => {
                self.config.user_mcp_servers.remove(name);
                self.config.save_user_claude_json()?;
            }
            Scope::Project => {
                self.config.project_mcp_servers.remove(name);
                self.config.save_project_mcp()?;
            }
        }
        self.flash(format!("Deleted MCP server '{name}'"));
        self.detail = DetailView::McpServerList {
            scope,
            selected: 0,
        };
        self.rebuild_tree();
        Ok(())
    }

    // ── Plugin toggle ──

    pub fn toggle_plugin(&mut self) -> Result<()> {
        let DetailView::PluginList { selected } = self.detail else {
            return Ok(());
        };

        let states = self.config.plugin_enabled_states();
        let Some((name, enabled)) = states.get(selected) else {
            return Ok(());
        };

        let new_state = !enabled;
        let name = name.clone();
        self.config
            .global_settings
            .enabled_plugins
            .insert(name.clone(), new_state);
        self.config.save_global_settings()?;

        let state_str = if new_state { "enabled" } else { "disabled" };
        self.flash(format!("Plugin '{name}' {state_str}"));
        Ok(())
    }

    // ── MCP toggle ──

    pub fn toggle_mcp(&mut self) -> Result<()> {
        let DetailView::McpServerList { scope, selected } = self.detail else {
            return Ok(());
        };

        let Some(name) = self.active_mcp_name_at(scope, selected) else {
            return Ok(());
        };

        let disabled = &mut self.config.global_settings.disabled_mcpjson_servers;
        if let Some(pos) = disabled.iter().position(|n| n == &name) {
            disabled.remove(pos);
            self.config.save_global_settings()?;
            self.flash(format!("Enabled MCP server '{name}'"));
        } else {
            disabled.push(name.clone());
            self.config.save_global_settings()?;
            self.flash(format!("Disabled MCP server '{name}'"));
        }
        Ok(())
    }

    pub fn is_mcp_disabled(&self, name: &str) -> bool {
        self.config
            .global_settings
            .disabled_mcpjson_servers
            .contains(&name.to_string())
    }

    // ── Permission operations ──

    pub fn add_permission_allow_start(&mut self) {
        let DetailView::PermissionList { scope, .. } = self.detail else {
            return;
        };

        self.detail = DetailView::InputPrompt {
            prompt: "Add allow rule".into(),
            input: InputState::new(),
            on_confirm: InputAction::AddPermissionAllow { scope },
        };
    }

    pub fn add_permission_deny_start(&mut self) {
        let DetailView::PermissionList { scope, .. } = self.detail else {
            return;
        };

        self.detail = DetailView::InputPrompt {
            prompt: "Add deny rule".into(),
            input: InputState::new(),
            on_confirm: InputAction::AddPermissionDeny { scope },
        };
    }

    pub fn add_permission(&mut self, scope: Scope, rule: &str, allow: bool) -> Result<()> {
        let settings = match scope {
            Scope::Global => &mut self.config.global_settings_local,
            Scope::Project => &mut self.config.project_settings_local,
        };

        let perms = settings.ensure_permissions();
        if allow {
            if !perms.allow.contains(&rule.to_string()) {
                perms.allow.push(rule.to_string());
            }
        } else if !perms.deny.contains(&rule.to_string()) {
            perms.deny.push(rule.to_string());
        }

        match scope {
            Scope::Global => self.config.save_global_settings_local()?,
            Scope::Project => self.config.save_project_settings_local()?,
        }

        let cat = if allow { "allow" } else { "deny" };
        self.flash(format!("Added {cat} rule: {rule}"));
        self.detail = DetailView::PermissionList {
            scope,
            selected: 0,
        };
        self.rebuild_tree();
        Ok(())
    }

    pub fn delete_permission_start(&mut self) {
        let DetailView::PermissionList { scope, selected } = self.detail else {
            return;
        };

        let settings = match scope {
            Scope::Global => &self.config.global_settings_local,
            Scope::Project => &self.config.project_settings_local,
        };

        let allow = settings.allow_rules();
        let deny = settings.deny_rules();

        // Map selected index to actual rule (accounting for section headers)
        let mut idx = selected;
        let is_allow;
        let rule_idx;

        if !allow.is_empty() {
            if idx == 0 {
                // Header row, skip
                return;
            }
            idx -= 1; // skip header
            if idx < allow.len() {
                is_allow = true;
                rule_idx = idx;
            } else {
                idx -= allow.len();
                if !deny.is_empty() {
                    if idx == 0 {
                        return; // deny header
                    }
                    idx -= 1;
                    if idx < deny.len() {
                        is_allow = false;
                        rule_idx = idx;
                    } else {
                        return;
                    }
                } else {
                    return;
                }
            }
        } else if !deny.is_empty() {
            if idx == 0 {
                return; // header
            }
            idx -= 1;
            if idx < deny.len() {
                is_allow = false;
                rule_idx = idx;
            } else {
                return;
            }
        } else {
            return;
        }

        let rule_name = if is_allow {
            &allow[rule_idx]
        } else {
            &deny[rule_idx]
        };

        self.detail = DetailView::Confirm {
            message: format!("Delete permission '{rule_name}'?"),
            on_yes: ConfirmAction::DeletePermission {
                scope,
                index: rule_idx,
                is_allow,
            },
        };
    }

    pub fn delete_permission(
        &mut self,
        scope: Scope,
        index: usize,
        is_allow: bool,
    ) -> Result<()> {
        let settings = match scope {
            Scope::Global => &mut self.config.global_settings_local,
            Scope::Project => &mut self.config.project_settings_local,
        };

        let perms = settings.ensure_permissions();
        let removed = if is_allow {
            if index < perms.allow.len() {
                perms.allow.remove(index)
            } else {
                return Ok(());
            }
        } else if index < perms.deny.len() {
            perms.deny.remove(index)
        } else {
            return Ok(());
        };

        match scope {
            Scope::Global => self.config.save_global_settings_local()?,
            Scope::Project => self.config.save_project_settings_local()?,
        }

        self.flash(format!("Deleted permission: {removed}"));
        self.detail = DetailView::PermissionList {
            scope,
            selected: 0,
        };
        self.rebuild_tree();
        Ok(())
    }

    // ── MCP add flow ──

    pub fn add_mcp_start(&mut self) {
        let DetailView::McpServerList { scope, .. } = self.detail else {
            return;
        };

        self.detail = DetailView::InputPrompt {
            prompt: "MCP server name".into(),
            input: InputState::new(),
            on_confirm: InputAction::AddMcpServerName { scope },
        };
    }

    pub fn add_mcp_command_prompt(&mut self, scope: Scope, name: String) {
        self.detail = DetailView::InputPrompt {
            prompt: format!("Command for '{name}'"),
            input: InputState::new(),
            on_confirm: InputAction::AddMcpServerCommand { scope, name },
        };
    }

    pub fn add_mcp_server(&mut self, scope: Scope, name: &str, command: &str) -> Result<()> {
        use crate::config::mcp::McpServer;
        use std::collections::HashMap;

        let server = McpServer {
            r#type: Some("stdio".into()),
            command: Some(command.into()),
            args: vec![],
            env: HashMap::new(),
            url: None,
            extra: HashMap::new(),
        };

        match scope {
            Scope::Global => {
                self.config
                    .user_mcp_servers
                    .insert(name.to_string(), server);
                self.config.save_user_claude_json()?;
            }
            Scope::Project => {
                self.config
                    .project_mcp_servers
                    .insert(name.to_string(), server);
                self.config.save_project_mcp()?;
            }
        }

        self.flash(format!("Added MCP server '{name}'"));
        self.detail = DetailView::McpServerList {
            scope,
            selected: 0,
        };
        self.rebuild_tree();
        Ok(())
    }

    // ── Confirm handler ──

    pub fn handle_confirm_yes(&mut self) -> Result<()> {
        let DetailView::Confirm { on_yes, .. } = self.detail.clone() else {
            return Ok(());
        };

        match on_yes {
            ConfirmAction::DeletePermission {
                scope,
                index,
                is_allow,
            } => self.delete_permission(scope, index, is_allow)?,
            ConfirmAction::DeleteMcpServer { scope, name } => {
                self.delete_mcp(scope, &name)?;
            }
        }
        Ok(())
    }

    pub fn handle_confirm_no(&mut self) {
        // Return to whatever list we came from based on the confirm action
        let DetailView::Confirm { on_yes, .. } = &self.detail else {
            return;
        };
        match on_yes {
            ConfirmAction::DeletePermission { scope, .. } => {
                self.detail = DetailView::PermissionList {
                    scope: *scope,
                    selected: 0,
                };
            }
            ConfirmAction::DeleteMcpServer { scope, .. } => {
                self.detail = DetailView::McpServerList {
                    scope: *scope,
                    selected: 0,
                };
            }
        }
    }

    // ── Input handler ──

    pub fn handle_input_confirm(&mut self) -> Result<()> {
        let DetailView::InputPrompt {
            input, on_confirm, ..
        } = self.detail.clone()
        else {
            return Ok(());
        };

        let text = input.text.trim().to_string();
        if text.is_empty() {
            // Cancel on empty input
            self.handle_input_cancel();
            return Ok(());
        }

        match on_confirm {
            InputAction::AddPermissionAllow { scope } => {
                self.add_permission(scope, &text, true)?;
            }
            InputAction::AddPermissionDeny { scope } => {
                self.add_permission(scope, &text, false)?;
            }
            InputAction::AddMcpServerName { scope } => {
                self.add_mcp_command_prompt(scope, text);
            }
            InputAction::AddMcpServerCommand { scope, name } => {
                self.add_mcp_server(scope, &name, &text)?;
            }
        }
        Ok(())
    }

    pub fn handle_input_cancel(&mut self) {
        let DetailView::InputPrompt { on_confirm, .. } = &self.detail else {
            return;
        };
        match on_confirm {
            InputAction::AddPermissionAllow { scope } | InputAction::AddPermissionDeny { scope } => {
                self.detail = DetailView::PermissionList {
                    scope: *scope,
                    selected: 0,
                };
            }
            InputAction::AddMcpServerName { scope }
            | InputAction::AddMcpServerCommand { scope, .. } => {
                self.detail = DetailView::McpServerList {
                    scope: *scope,
                    selected: 0,
                };
            }
        }
    }

    // ── Project navigation ──

    pub fn compute_project_indices(
        &self,
        sort_mode: ProjectSortMode,
        filter: &str,
    ) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.config.projects.len())
            .filter(|&i| {
                if filter.is_empty() {
                    return true;
                }
                let p = &self.config.projects[i];
                let lower = filter.to_lowercase();
                p.name.to_lowercase().contains(&lower)
                    || p.path.to_lowercase().contains(&lower)
                    || p.sessions
                        .iter()
                        .any(|s| s.first_message.to_lowercase().contains(&lower))
            })
            .collect();

        match sort_mode {
            ProjectSortMode::CostDesc => indices.sort_by(|&a, &b| {
                self.config.projects[b]
                    .cost
                    .partial_cmp(&self.config.projects[a].cost)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            ProjectSortMode::RecentActivity => indices.sort_by(|&a, &b| {
                self.config.projects[b]
                    .latest_activity()
                    .cmp(&self.config.projects[a].latest_activity())
            }),
            ProjectSortMode::LinesAdded => indices.sort_by(|&a, &b| {
                self.config.projects[b]
                    .lines_added
                    .cmp(&self.config.projects[a].lines_added)
            }),
            ProjectSortMode::NameAsc => indices.sort_by(|&a, &b| {
                self.config.projects[a]
                    .name
                    .to_lowercase()
                    .cmp(&self.config.projects[b].name.to_lowercase())
            }),
        }

        indices
    }

    fn project_session_count(&self, project_idx: usize, filter: &str) -> usize {
        let Some(project) = self.config.projects.get(project_idx) else {
            return 0;
        };
        if filter.is_empty() {
            project.sessions.len()
        } else {
            let lower = filter.to_lowercase();
            project
                .sessions
                .iter()
                .filter(|s| s.first_message.to_lowercase().contains(&lower))
                .count()
        }
    }

    pub fn open_project_detail(&mut self) {
        let (selected, sort_mode, filter) = match &self.detail {
            DetailView::ProjectList {
                selected,
                sort_mode,
                filter,
                ..
            } => (*selected, *sort_mode, filter.clone()),
            _ => return,
        };

        let indices = self.compute_project_indices(sort_mode, &filter);
        if let Some(&project_idx) = indices.get(selected) {
            self.detail = DetailView::ProjectDetail {
                project_idx,
                selected: 0,
                filter: String::new(),
                filtering: false,
            };
        }
    }

    /// Get the real project index for the currently selected item in ProjectList.
    pub fn selected_project_idx(&self) -> Option<usize> {
        match &self.detail {
            DetailView::ProjectList {
                selected,
                sort_mode,
                filter,
                ..
            } => {
                let indices = self.compute_project_indices(*sort_mode, filter);
                indices.get(*selected).copied()
            }
            DetailView::ProjectDetail { project_idx, .. } => Some(*project_idx),
            _ => None,
        }
    }

    /// Switch the active project by fully reloading config for the given path.
    pub fn switch_active_project(&mut self, path: &str) -> Result<()> {
        let new_config = ConfigStore::load(Some(Path::new(path)))?;
        self.config = new_config;
        self.rebuild_tree();
        self.detail = DetailView::Empty;
        self.focus = Focus::Tree;

        let name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        self.flash(format!("Switched to project: {name}"));
        Ok(())
    }

    fn rebuild_tree(&mut self) {
        let old_selected = self.tree.selected;
        self.tree = TreeState::build(&self.config);
        // Try to preserve selection
        if old_selected < self.tree.nodes.len() {
            self.tree.selected = old_selected;
        }
    }
}
