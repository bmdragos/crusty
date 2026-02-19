use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

use crate::app::{App, DetailView, Focus, ProjectSortMode};
use crate::config::permissions::parse_rule;
use crate::config::projects::{format_date, format_size};
use crate::model::tree_node::Scope;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Detail;
    let border_color = if focused {
        Color::LightCyan
    } else {
        Color::DarkGray
    };

    match &app.detail {
        DetailView::Empty => render_welcome(frame, area, border_color),
        DetailView::McpServerList { scope, selected } => {
            render_mcp_list(app, frame, area, *scope, *selected, focused, border_color)
        }
        DetailView::PermissionList {
            scope,
            selected,
        } => render_permissions(app, frame, area, *scope, *selected, focused, border_color),
        DetailView::PluginList { selected } => {
            render_plugins(app, frame, area, *selected, focused, border_color)
        }
        DetailView::SkillList { selected } => {
            render_skills(app, frame, area, *selected, focused, border_color)
        }
        DetailView::SettingsView { scope } => {
            render_settings(app, frame, area, *scope, border_color)
        }
        DetailView::ClaudeMdView { index, scroll } => {
            render_claude_md(app, frame, area, *index, *scroll, border_color)
        }
        DetailView::MemoryList { selected } => {
            render_memory(app, frame, area, *selected, focused, border_color)
        }
        DetailView::HooksList { scope, selected } => {
            render_hooks(app, frame, area, *scope, *selected, focused, border_color)
        }
        DetailView::InputPrompt {
            prompt,
            input,
            ..
        } => render_input_prompt(app, frame, area, prompt, &input.text, border_color),
        DetailView::Confirm { message, .. } => {
            render_confirm(frame, area, message, border_color)
        }
        DetailView::ProjectList {
            selected,
            sort_mode,
            filter,
            filtering,
        } => render_project_list(
            app,
            frame,
            area,
            *selected,
            *sort_mode,
            filter,
            *filtering,
            focused,
            border_color,
        ),
        DetailView::ProjectDetail {
            project_idx,
            selected,
            filter,
            filtering,
        } => render_project_detail(
            app,
            frame,
            area,
            *project_idx,
            *selected,
            filter,
            *filtering,
            focused,
            border_color,
        ),
    }
}

fn render_welcome(frame: &mut Frame, area: Rect, border_color: Color) {
    let block = Block::default()
        .title(" crusty ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let text = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  crusty - Claude Code Config Manager",
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  Navigate the tree on the left to browse config."),
        Line::from("  Press Enter or l to open a section."),
        Line::from(""),
        Line::from(Span::styled(
            "  Keybindings:",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from("  j/k        Navigate up/down"),
        Line::from("  Enter/l    Open / expand"),
        Line::from("  h          Collapse / back"),
        Line::from("  Tab        Switch pane"),
        Line::from("  d          Demote MCP (global → local)"),
        Line::from("  p          Promote MCP (local → global)"),
        Line::from("  t          Toggle enable/disable"),
        Line::from("  a          Add item"),
        Line::from("  x          Delete item"),
        Line::from("  q          Quit"),
    ];

    let paragraph = Paragraph::new(text).block(block);
    frame.render_widget(paragraph, area);
}

fn render_mcp_list(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    scope: Scope,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let highlight_style = if focused {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };

    match scope {
        Scope::Global => {
            render_mcp_list_global(app, frame, area, selected, focused, border_color, highlight_style)
        }
        Scope::Project => {
            render_mcp_list_project(app, frame, area, selected, focused, border_color, highlight_style)
        }
    }
}

fn render_mcp_list_global(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    _focused: bool,
    border_color: Color,
    highlight_style: Style,
) {
    let servers = &app.config.user_mcp_servers;

    let title = format!(" MCP Servers ({}) - Global ", servers.len());

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let mut names: Vec<&String> = servers.keys().collect();
    names.sort();

    let items: Vec<ListItem> = names
        .iter()
        .map(|name| {
            let server = &servers[*name];
            let disabled = app.is_mcp_disabled(name);

            let badge_style = if disabled {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::Yellow)
            };

            let name_style = if disabled {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::White)
            };

            let line = Line::from(vec![
                Span::styled("[G] ", badge_style),
                Span::styled(format!("{:<20}", name), name_style),
                Span::styled(
                    format!("{:<8}", server.transport()),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(server.display_command(), Style::default().fg(Color::White)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let mut state = ListState::default();
    if !items.is_empty() {
        state.select(Some(selected));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(highlight_style)
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

#[allow(clippy::too_many_arguments)]
fn render_mcp_list_project(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    focused: bool,
    border_color: Color,
    highlight_style: Style,
) {
    let project_servers = &app.config.project_mcp_servers;
    let inventory = app.available_mcp_inventory();

    let title = format!(" MCP Servers ({}) - Project ", project_servers.len());

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let mut items: Vec<ListItem> = Vec::new();

    // ── Active header (index 0) ──
    if project_servers.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "── None currently active ──",
            Style::default()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        ))));
    } else {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("── Active ({}) ──", project_servers.len()),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ))));
    }

    // ── Project servers (indices 1..=project_count) ──
    let mut project_names: Vec<&String> = project_servers.keys().collect();
    project_names.sort();

    for name in &project_names {
        let server = &project_servers[*name];
        let disabled = app.is_mcp_disabled(name);

        let badge_style = if disabled {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default().fg(Color::Green)
        };

        let name_style = if disabled {
            Style::default().fg(Color::DarkGray)
        } else {
            Style::default().fg(Color::White)
        };

        let line = Line::from(vec![
            Span::styled("[P] ", badge_style),
            Span::styled(format!("{:<20}", name), name_style),
            Span::styled(
                format!("{:<8}", server.transport()),
                Style::default().fg(Color::DarkGray),
            ),
            Span::raw(server.display_command()),
        ]);
        items.push(ListItem::new(line));
    }

    // ── Inventory header (index project_count + 1) ──
    items.push(ListItem::new(Line::from(Span::styled(
        "── Available in global inventory ──",
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    ))));

    // ── Inventory items (indices project_count + 2 ..) ──
    let inv_start = project_names.len() + 2;

    if inventory.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "  (no global servers available)",
            Style::default().fg(Color::DarkGray),
        ))));
    } else {
        for (i, name) in inventory.iter().enumerate() {
            let server = &app.config.user_mcp_servers[name];
            let is_this_selected = (inv_start + i) == selected && focused;

            let mut spans = vec![
                Span::styled("[G] ", Style::default().fg(Color::Yellow)),
                Span::styled(
                    format!("{:<20}", name),
                    Style::default().fg(Color::White),
                ),
                Span::styled(
                    format!("{:<8}", server.transport()),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(server.display_command(), Style::default().fg(Color::White)),
            ];

            if is_this_selected {
                spans.push(Span::styled(
                    "  a:add to project",
                    Style::default().fg(Color::LightYellow),
                ));
            }

            items.push(ListItem::new(Line::from(spans)));
        }
    }

    let mut state = ListState::default();
    if !items.is_empty() {
        state.select(Some(selected));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(highlight_style)
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_permissions(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    scope: Scope,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let settings = match scope {
        Scope::Global => &app.config.global_settings_local,
        Scope::Project => &app.config.project_settings_local,
    };

    let scope_name = if scope == Scope::Global {
        "Global"
    } else {
        "Project"
    };

    let allow = settings.allow_rules();
    let deny = settings.deny_rules();

    let block = Block::default()
        .title(format!(
            " Permissions ({}) - {} ",
            allow.len() + deny.len(),
            scope_name
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let mut items: Vec<ListItem> = Vec::new();

    if !allow.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "── Allow ──",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ))));
        for rule in allow {
            let (tool, pattern) = parse_rule(rule);
            let mut spans = vec![
                Span::styled("  ✓ ", Style::default().fg(Color::Green)),
                Span::styled(tool, Style::default().fg(Color::White)),
            ];
            if let Some(pat) = pattern {
                spans.push(Span::styled(
                    format!("({pat})"),
                    Style::default().fg(Color::DarkGray),
                ));
            }
            items.push(ListItem::new(Line::from(spans)));
        }
    }

    if !deny.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "── Deny ──",
            Style::default()
                .fg(Color::Red)
                .add_modifier(Modifier::BOLD),
        ))));
        for rule in deny {
            let (tool, pattern) = parse_rule(rule);
            let mut spans = vec![
                Span::styled("  ✗ ", Style::default().fg(Color::Red)),
                Span::styled(tool, Style::default().fg(Color::White)),
            ];
            if let Some(pat) = pattern {
                spans.push(Span::styled(
                    format!("({pat})"),
                    Style::default().fg(Color::DarkGray),
                ));
            }
            items.push(ListItem::new(Line::from(spans)));
        }
    }

    if items.is_empty() {
        items.push(ListItem::new(Line::from(Span::styled(
            "  (no permission rules)",
            Style::default().fg(Color::DarkGray),
        ))));
    }

    let mut state = ListState::default();
    if !items.is_empty() {
        state.select(Some(selected));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_plugins(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let states = app.config.plugin_enabled_states();

    let block = Block::default()
        .title(format!(" Plugins ({}) ", states.len()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let plugin_list = app
        .config
        .installed_plugins
        .as_ref()
        .map(|p| p.plugin_list())
        .unwrap_or_default();

    let items: Vec<ListItem> = states
        .iter()
        .map(|(name, enabled)| {
            let (icon, color) = if *enabled {
                ("● ", Color::Green)
            } else {
                ("○ ", Color::DarkGray)
            };

            let version = plugin_list
                .iter()
                .find(|(n, _)| *n == name.as_str())
                .map(|(_, info)| format!("  v{}", info.version))
                .unwrap_or_default();

            let line = Line::from(vec![
                Span::styled(icon, Style::default().fg(color)),
                Span::styled(name.as_str(), Style::default().fg(Color::White)),
                Span::styled(version, Style::default().fg(Color::DarkGray)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let mut state = ListState::default();
    if !items.is_empty() {
        state.select(Some(selected));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_skills(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let block = Block::default()
        .title(format!(" Skills ({}) ", app.config.skills.len()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let items: Vec<ListItem> = app
        .config
        .skills
        .iter()
        .map(|skill| {
            let desc = if skill.description.is_empty() {
                String::new()
            } else {
                let truncated = if skill.description.len() > 60 {
                    format!("{}...", &skill.description[..57])
                } else {
                    skill.description.clone()
                };
                format!("  {truncated}")
            };

            let line = Line::from(vec![
                Span::styled(&skill.name, Style::default().fg(Color::White)),
                Span::styled(desc, Style::default().fg(Color::DarkGray)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let mut state = ListState::default();
    if !items.is_empty() {
        state.select(Some(selected));
    }

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_settings(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    scope: Scope,
    border_color: Color,
) {
    let (settings_val, scope_name) = match scope {
        Scope::Global => (
            serde_json::to_string_pretty(&app.config.global_settings).unwrap_or_default(),
            "Global",
        ),
        Scope::Project => (
            serde_json::to_string_pretty(&app.config.project_settings).unwrap_or_default(),
            "Project",
        ),
    };

    let block = Block::default()
        .title(format!(" Settings - {scope_name} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let paragraph = Paragraph::new(settings_val)
        .block(block)
        .wrap(Wrap { trim: false })
        .style(Style::default().fg(Color::White));

    frame.render_widget(paragraph, area);
}

fn render_claude_md(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    index: usize,
    scroll: u16,
    border_color: Color,
) {
    let Some(md) = app.config.claude_md_files.get(index) else {
        return;
    };

    let block = Block::default()
        .title(format!(" {} - {} ", md.label, md.path.display()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let content = if md.exists {
        &md.content
    } else {
        "(file does not exist)"
    };

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0))
        .style(Style::default().fg(Color::White));

    frame.render_widget(paragraph, area);
}

fn render_memory(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let block = Block::default()
        .title(format!(" Memory ({}) ", app.config.memory_files.len()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let items: Vec<ListItem> = app
        .config
        .memory_files
        .iter()
        .map(|f| {
            let line = Line::from(Span::styled(
                f.label.as_str(),
                Style::default().fg(Color::White),
            ));
            ListItem::new(line)
        })
        .collect();

    if items.is_empty() {
        let paragraph = Paragraph::new("  (no memory files)")
            .block(block)
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(paragraph, area);
        return;
    }

    let mut state = ListState::default();
    state.select(Some(selected));

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_hooks(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    scope: Scope,
    selected: usize,
    focused: bool,
    border_color: Color,
) {
    let settings = match scope {
        Scope::Global => &app.config.global_settings_local,
        Scope::Project => &app.config.project_settings_local,
    };

    let scope_name = if scope == Scope::Global {
        "Global"
    } else {
        "Project"
    };

    let block = Block::default()
        .title(format!(" Hooks - {scope_name} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let Some(hooks) = &settings.hooks else {
        let paragraph = Paragraph::new("  (no hooks configured)")
            .block(block)
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(paragraph, area);
        return;
    };

    let mut items: Vec<ListItem> = Vec::new();
    let mut sorted_events: Vec<_> = hooks.keys().collect();
    sorted_events.sort();

    for event in sorted_events {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("── {event} ──"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ))));

        for hook in &hooks[event] {
            let desc = if let Some(ref pat) = hook.pattern {
                format!("  {} (pattern: {})", hook.command, pat)
            } else {
                format!("  {}", hook.command)
            };
            items.push(ListItem::new(Line::from(Span::styled(
                desc,
                Style::default().fg(Color::White),
            ))));
        }
    }

    if items.is_empty() {
        let paragraph = Paragraph::new("  (no hooks configured)")
            .block(block)
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(paragraph, area);
        return;
    }

    let mut state = ListState::default();
    state.select(Some(selected));

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut state);
}

fn render_input_prompt(
    _app: &App,
    frame: &mut Frame,
    area: Rect,
    prompt: &str,
    input: &str,
    border_color: Color,
) {
    let block = Block::default()
        .title(format!(" {prompt} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let text = vec![
        Line::from(""),
        Line::from(vec![
            Span::raw("  > "),
            Span::styled(input, Style::default().fg(Color::White)),
            Span::styled("█", Style::default().fg(Color::LightCyan)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Enter to confirm, Esc to cancel",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let paragraph = Paragraph::new(text).block(block);
    frame.render_widget(paragraph, area);
}

fn render_confirm(frame: &mut Frame, area: Rect, message: &str, border_color: Color) {
    let block = Block::default()
        .title(" Confirm ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let _ = border_color;

    let text = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("  {message}"),
            Style::default().fg(Color::Yellow),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  y = yes, n/Esc = no",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let paragraph = Paragraph::new(text).block(block);
    frame.render_widget(paragraph, area);
}

fn truncate_name(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_project_list(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    sort_mode: ProjectSortMode,
    filter: &str,
    filtering: bool,
    focused: bool,
    border_color: Color,
) {
    let indices = app.compute_project_indices(sort_mode, filter);

    let total_cost: f64 = app.config.projects.iter().map(|p| p.cost).sum();
    let title = format!(
        " All Projects ({})  ${:.2}  [sorted by: {}] ",
        app.config.projects.len(),
        total_cost,
        sort_mode.label()
    );

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let list_area = if filtering || !filter.is_empty() {
        let [fa, la] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);

        let filter_line = Line::from(vec![
            Span::styled(" /", Style::default().fg(Color::Yellow)),
            Span::styled(filter, Style::default().fg(Color::White)),
            if filtering {
                Span::styled("█", Style::default().fg(Color::LightCyan))
            } else {
                Span::raw("")
            },
        ]);
        frame.render_widget(Paragraph::new(filter_line), fa);

        la
    } else {
        inner
    };

    let active_project_dir = app.config.paths.project_dir.as_ref()
        .map(|p| p.to_string_lossy().to_string());

    let items: Vec<ListItem> = indices
        .iter()
        .enumerate()
        .map(|(i, &idx)| {
            let p = &app.config.projects[idx];
            let is_active = active_project_dir
                .as_ref()
                .is_some_and(|dir| dir == &p.path);
            let is_selected = i == selected && focused;
            let session_count = p.sessions.len();
            let session_word = if session_count == 1 {
                "session"
            } else {
                "sessions"
            };
            let last_date = if p.sessions.is_empty() {
                "-".to_string()
            } else {
                format_date(p.latest_activity())
            };

            let marker = if is_active { "* " } else { "  " };
            let name_color = if is_active { Color::LightCyan } else { Color::White };

            let mut spans = vec![
                Span::styled(marker, Style::default().fg(Color::LightCyan)),
                Span::styled(
                    format!("{:<20}", truncate_name(&p.name, 20)),
                    Style::default().fg(name_color),
                ),
                Span::styled(
                    format!(" ${:>8.2}", p.cost),
                    Style::default().fg(Color::Yellow),
                ),
                Span::styled(
                    format!("  +{:<6} lines", p.lines_added),
                    Style::default().fg(Color::Green),
                ),
                Span::styled(
                    format!("  {} {}", session_count, session_word),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!("  {:<6}", last_date),
                    Style::default().fg(Color::DarkGray),
                ),
            ];

            if is_selected {
                let hint = if is_active {
                    "  (active)"
                } else {
                    "  a:activate  Enter:detail"
                };
                spans.push(Span::styled(
                    hint,
                    Style::default().fg(Color::LightYellow),
                ));
            }

            ListItem::new(Line::from(spans))
        })
        .collect();

    if items.is_empty() {
        let msg = if filter.is_empty() {
            "(no projects found)"
        } else {
            "(no matching projects)"
        };
        let p = Paragraph::new(format!("  {msg}")).style(Style::default().fg(Color::DarkGray));
        frame.render_widget(p, list_area);
        return;
    }

    let mut state = ListState::default();
    state.select(Some(selected));

    let list = List::new(items)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, list_area, &mut state);
}

#[allow(clippy::too_many_arguments)]
fn render_project_detail(
    app: &App,
    frame: &mut Frame,
    area: Rect,
    project_idx: usize,
    selected: usize,
    filter: &str,
    filtering: bool,
    focused: bool,
    border_color: Color,
) {
    let Some(project) = app.config.projects.get(project_idx) else {
        return;
    };

    let block = Block::default()
        .title(format!(" Project: {} ", project.name))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Info section
    let [info_area, rest] =
        Layout::vertical([Constraint::Length(6), Constraint::Min(0)]).areas(inner);

    let is_active = app.config.paths.project_dir.as_ref()
        .is_some_and(|dir| dir.to_string_lossy() == project.path);

    let mut path_spans = vec![
        Span::styled(" Path: ", Style::default().fg(Color::DarkGray)),
        Span::styled(project.path.as_str(), Style::default().fg(Color::White)),
    ];
    if is_active {
        path_spans.push(Span::styled(" (active)", Style::default().fg(Color::LightCyan)));
    }

    let action_line = if is_active {
        Line::from(Span::styled(
            " This is the active project",
            Style::default().fg(Color::DarkGray),
        ))
    } else {
        Line::from(vec![
            Span::styled(" Press ", Style::default().fg(Color::DarkGray)),
            Span::styled("Enter", Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD)),
            Span::styled(" to switch to this project", Style::default().fg(Color::DarkGray)),
        ])
    };

    let info_lines = vec![
        Line::from(""),
        Line::from(path_spans),
        Line::from(vec![
            Span::styled(" Cost: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("${:.2}", project.cost),
                Style::default().fg(Color::Yellow),
            ),
            Span::styled("  Lines: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("+{}", project.lines_added),
                Style::default().fg(Color::Green),
            ),
            Span::styled(
                format!(" / -{}", project.lines_removed),
                Style::default().fg(Color::Red),
            ),
            Span::styled("  Sessions: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                project.sessions.len().to_string(),
                Style::default().fg(Color::White),
            ),
        ]),
        action_line,
        Line::from(""),
        Line::from(Span::styled(
            " ── Sessions ──",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    frame.render_widget(Paragraph::new(info_lines), info_area);

    // Filter + sessions list
    let list_area = if filtering || !filter.is_empty() {
        let [fa, la] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(rest);

        let filter_line = Line::from(vec![
            Span::styled(" /", Style::default().fg(Color::Yellow)),
            Span::styled(filter, Style::default().fg(Color::White)),
            if filtering {
                Span::styled("█", Style::default().fg(Color::LightCyan))
            } else {
                Span::raw("")
            },
        ]);
        frame.render_widget(Paragraph::new(filter_line), fa);

        la
    } else {
        rest
    };

    // Filter sessions
    let session_indices: Vec<usize> = if filter.is_empty() {
        (0..project.sessions.len()).collect()
    } else {
        let lower = filter.to_lowercase();
        (0..project.sessions.len())
            .filter(|&i| {
                project.sessions[i]
                    .first_message
                    .to_lowercase()
                    .contains(&lower)
            })
            .collect()
    };

    let items: Vec<ListItem> = session_indices
        .iter()
        .map(|&idx| {
            let s = &project.sessions[idx];
            let date = format_date(s.modified);
            let size = format_size(s.size_bytes);
            let msg = if s.first_message.is_empty() {
                "(no message)".to_string()
            } else {
                format!("\"{}\"", s.first_message)
            };

            let line = Line::from(vec![
                Span::styled(format!(" {}", date), Style::default().fg(Color::DarkGray)),
                Span::styled(format!("  {:>4}", size), Style::default().fg(Color::DarkGray)),
                Span::styled(format!("  {}", msg), Style::default().fg(Color::White)),
            ]);
            ListItem::new(line)
        })
        .collect();

    if items.is_empty() {
        let msg = if filter.is_empty() {
            "(no sessions)"
        } else {
            "(no matching sessions)"
        };
        let p = Paragraph::new(format!("  {msg}")).style(Style::default().fg(Color::DarkGray));
        frame.render_widget(p, list_area);
        return;
    }

    let mut state = ListState::default();
    state.select(Some(selected));

    let list = List::new(items)
        .highlight_style(if focused {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        })
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, list_area, &mut state);
}
