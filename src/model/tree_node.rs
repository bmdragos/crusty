use crate::config::ConfigStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Global,
    Project,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeType {
    GlobalRoot,
    ProjectRoot,
    ClaudeMdRoot,
    Settings { scope: Scope },
    Permissions { scope: Scope },
    McpServers { scope: Scope },
    Plugins,
    Skills,
    Hooks { scope: Scope },
    Memory,
    ClaudeMdFile { index: usize },
    AllProjectsRoot,
}

#[derive(Debug, Clone)]
pub struct TreeNode {
    pub label: String,
    pub depth: u8,
    pub node_type: NodeType,
    pub expandable: bool,
    pub expanded: bool,
}

pub struct TreeState {
    pub nodes: Vec<TreeNode>,
    pub selected: usize,
}

impl TreeState {
    pub fn build(config: &ConfigStore) -> Self {
        let mut nodes = Vec::new();

        // Global section
        nodes.push(TreeNode {
            label: "Global".into(),
            depth: 0,
            node_type: NodeType::GlobalRoot,
            expandable: true,
            expanded: true,
        });
        nodes.push(TreeNode {
            label: "Settings".into(),
            depth: 1,
            node_type: NodeType::Settings {
                scope: Scope::Global,
            },
            expandable: false,
            expanded: false,
        });

        let perm_count = config.global_settings_local.permissions_count();
        nodes.push(TreeNode {
            label: if perm_count > 0 {
                format!("Permissions ({perm_count})")
            } else {
                "Permissions".into()
            },
            depth: 1,
            node_type: NodeType::Permissions {
                scope: Scope::Global,
            },
            expandable: false,
            expanded: false,
        });

        let mcp_count = config.user_mcp_servers.len();
        nodes.push(TreeNode {
            label: if mcp_count > 0 {
                format!("MCP Servers ({mcp_count})")
            } else {
                "MCP Servers".into()
            },
            depth: 1,
            node_type: NodeType::McpServers {
                scope: Scope::Global,
            },
            expandable: false,
            expanded: false,
        });

        let plugin_count = config.plugin_count();
        nodes.push(TreeNode {
            label: if plugin_count > 0 {
                format!("Plugins ({plugin_count})")
            } else {
                "Plugins".into()
            },
            depth: 1,
            node_type: NodeType::Plugins,
            expandable: false,
            expanded: false,
        });

        let skill_count = config.skills.len();
        nodes.push(TreeNode {
            label: if skill_count > 0 {
                format!("Skills ({skill_count})")
            } else {
                "Skills".into()
            },
            depth: 1,
            node_type: NodeType::Skills,
            expandable: false,
            expanded: false,
        });

        // Project section (if we have a project dir)
        if config.paths.project_dir.is_some() {
            let project_name = config
                .paths
                .project_dir
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Project".into());

            nodes.push(TreeNode {
                label: format!("Project: {project_name}"),
                depth: 0,
                node_type: NodeType::ProjectRoot,
                expandable: true,
                expanded: true,
            });

            nodes.push(TreeNode {
                label: "Settings".into(),
                depth: 1,
                node_type: NodeType::Settings {
                    scope: Scope::Project,
                },
                expandable: false,
                expanded: false,
            });

            let proj_perm_count = config.project_settings_local.permissions_count();
            nodes.push(TreeNode {
                label: if proj_perm_count > 0 {
                    format!("Permissions ({proj_perm_count})")
                } else {
                    "Permissions".into()
                },
                depth: 1,
                node_type: NodeType::Permissions {
                    scope: Scope::Project,
                },
                expandable: false,
                expanded: false,
            });

            let proj_mcp_count = config.project_mcp_servers.len();
            nodes.push(TreeNode {
                label: if proj_mcp_count > 0 {
                    format!("MCP Servers ({proj_mcp_count})")
                } else {
                    "MCP Servers".into()
                },
                depth: 1,
                node_type: NodeType::McpServers {
                    scope: Scope::Project,
                },
                expandable: false,
                expanded: false,
            });

            nodes.push(TreeNode {
                label: "Hooks".into(),
                depth: 1,
                node_type: NodeType::Hooks {
                    scope: Scope::Project,
                },
                expandable: false,
                expanded: false,
            });

            nodes.push(TreeNode {
                label: "Memory".into(),
                depth: 1,
                node_type: NodeType::Memory,
                expandable: false,
                expanded: false,
            });
        }

        // CLAUDE.md files
        if !config.claude_md_files.is_empty() {
            nodes.push(TreeNode {
                label: "CLAUDE.md Files".into(),
                depth: 0,
                node_type: NodeType::ClaudeMdRoot,
                expandable: true,
                expanded: true,
            });

            for (i, md) in config.claude_md_files.iter().enumerate() {
                nodes.push(TreeNode {
                    label: md.label.clone(),
                    depth: 1,
                    node_type: NodeType::ClaudeMdFile { index: i },
                    expandable: false,
                    expanded: false,
                });
            }
        }

        // All Projects
        if !config.projects.is_empty() {
            nodes.push(TreeNode {
                label: format!("All Projects ({})", config.projects.len()),
                depth: 0,
                node_type: NodeType::AllProjectsRoot,
                expandable: false,
                expanded: false,
            });
        }

        TreeState { nodes, selected: 0 }
    }

    /// Returns only the indices of currently visible nodes (respecting collapse state)
    pub fn visible_indices(&self) -> Vec<usize> {
        let mut visible = Vec::new();
        let mut skip_depth: Option<u8> = None;

        for (i, node) in self.nodes.iter().enumerate() {
            if let Some(depth) = skip_depth {
                if node.depth > depth {
                    continue;
                } else {
                    skip_depth = None;
                }
            }

            visible.push(i);

            if node.expandable && !node.expanded {
                skip_depth = Some(node.depth);
            }
        }
        visible
    }

    pub fn select_next(&mut self) {
        let visible = self.visible_indices();
        if let Some(pos) = visible.iter().position(|&i| i == self.selected) {
            if pos + 1 < visible.len() {
                self.selected = visible[pos + 1];
            }
        }
    }

    pub fn select_prev(&mut self) {
        let visible = self.visible_indices();
        if let Some(pos) = visible.iter().position(|&i| i == self.selected) {
            if pos > 0 {
                self.selected = visible[pos - 1];
            }
        }
    }

    pub fn toggle_expand(&mut self) {
        if let Some(node) = self.nodes.get_mut(self.selected) {
            if node.expandable {
                node.expanded = !node.expanded;
            }
        }
    }

    pub fn collapse_or_parent(&mut self) {
        let node = &self.nodes[self.selected];

        // If it's expanded, collapse it
        if node.expandable && node.expanded {
            self.nodes[self.selected].expanded = false;
            return;
        }

        // Otherwise, move to parent (find nearest node with lower depth)
        let current_depth = node.depth;
        if current_depth == 0 {
            return;
        }

        for i in (0..self.selected).rev() {
            if self.nodes[i].depth < current_depth {
                self.selected = i;
                return;
            }
        }
    }

    pub fn selected_node(&self) -> Option<&TreeNode> {
        self.nodes.get(self.selected)
    }
}
