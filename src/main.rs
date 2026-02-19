mod app;
mod config;
mod mcp;
mod model;
mod ui;

use std::io;
use std::time::Duration;

use color_eyre::eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{ExecutableCommand, execute};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::{App, DetailView, Focus, ProjectSortMode};

fn main() -> Result<()> {
    color_eyre::install()?;

    let args: Vec<String> = std::env::args().collect();

    // Detect project dir (cwd by default, or --project arg)
    let project_dir = args
        .iter()
        .position(|a| a == "--project")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok());

    // MCP server mode
    if args.iter().any(|a| a == "--mcp") {
        return mcp::run_mcp_server(project_dir.as_deref());
    }

    let config = config::ConfigStore::load(project_dir.as_deref())?;
    let mut app = App::new(config);

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    stdout.execute(EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Main loop
    let result = run(&mut terminal, &mut app);

    // Terminal teardown (always runs)
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| ui::render(app, frame))?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                handle_key(app, key)?;
            }
        }

        app.tick();

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent) -> Result<()> {
    // Check for input/confirm modes first (they consume all keys)
    match &app.detail {
        DetailView::InputPrompt { .. } if app.focus == Focus::Detail => {
            return handle_input_key(app, key);
        }
        DetailView::Confirm { .. } if app.focus == Focus::Detail => {
            return handle_confirm_key(app, key);
        }
        DetailView::ProjectList {
            filtering: true, ..
        }
        | DetailView::ProjectDetail {
            filtering: true, ..
        } if app.focus == Focus::Detail => {
            return handle_filter_key(app, key);
        }
        _ => {}
    }

    match (&app.focus, key.code) {
        // ── Universal ──
        (_, KeyCode::Char('q')) => app.should_quit = true,
        (_, KeyCode::Tab) => {
            app.focus = match app.focus {
                Focus::Tree => Focus::Detail,
                Focus::Detail => Focus::Tree,
            };
        }

        // ── Tree focus ──
        (Focus::Tree, KeyCode::Char('j') | KeyCode::Down) => app.tree.select_next(),
        (Focus::Tree, KeyCode::Char('k') | KeyCode::Up) => app.tree.select_prev(),
        (Focus::Tree, KeyCode::Enter | KeyCode::Char('l')) => app.open_selected(),
        (Focus::Tree, KeyCode::Char('h') | KeyCode::Left) => app.tree.collapse_or_parent(),

        // ── Detail focus ──
        (Focus::Detail, KeyCode::Char('j') | KeyCode::Down) => app.detail_move_down(),
        (Focus::Detail, KeyCode::Char('k') | KeyCode::Up) => app.detail_move_up(),
        (Focus::Detail, KeyCode::Char('h') | KeyCode::Esc | KeyCode::Left) => {
            if matches!(app.detail, DetailView::ProjectDetail { .. }) {
                app.detail = DetailView::ProjectList {
                    selected: 0,
                    sort_mode: ProjectSortMode::CostDesc,
                    filter: String::new(),
                    filtering: false,
                };
            } else {
                app.focus = Focus::Tree;
            }
        }

        // Project sort
        (Focus::Detail, KeyCode::Char('s')) => {
            if let DetailView::ProjectList {
                sort_mode,
                selected,
                ..
            } = &mut app.detail
            {
                *sort_mode = sort_mode.next();
                *selected = 0;
            }
        }

        // Project filter
        (Focus::Detail, KeyCode::Char('/')) => match &mut app.detail {
            DetailView::ProjectList { filtering, .. }
            | DetailView::ProjectDetail { filtering, .. } => {
                *filtering = true;
            }
            _ => {}
        },

        // Enter to open project detail or activate project
        (Focus::Detail, KeyCode::Enter) => {
            if matches!(app.detail, DetailView::ProjectList { .. }) {
                app.open_project_detail();
            } else if let DetailView::ProjectDetail { project_idx, .. } = app.detail {
                if let Some(project) = app.config.projects.get(project_idx) {
                    let path = project.path.clone();
                    app.switch_active_project(&path)?;
                }
            }
        }

        // Activate project from list or detail
        (Focus::Detail, KeyCode::Char('a'))
            if matches!(
                app.detail,
                DetailView::ProjectList { .. } | DetailView::ProjectDetail { .. }
            ) =>
        {
            if let Some(idx) = app.selected_project_idx() {
                if let Some(project) = app.config.projects.get(idx) {
                    let path = project.path.clone();
                    app.switch_active_project(&path)?;
                }
            }
        }

        // MCP operations
        (Focus::Detail, KeyCode::Char('d')) => {
            if matches!(app.detail, DetailView::McpServerList { .. }) {
                app.demote_mcp()?;
            }
        }
        (Focus::Detail, KeyCode::Char('p')) => {
            if matches!(app.detail, DetailView::McpServerList { .. }) {
                app.promote_mcp()?;
            }
        }

        // Toggle
        (Focus::Detail, KeyCode::Char('t')) => match &app.detail {
            DetailView::PluginList { .. } => app.toggle_plugin()?,
            DetailView::McpServerList { .. } => app.toggle_mcp()?,
            _ => {}
        },

        // Add
        (Focus::Detail, KeyCode::Char('a')) => match &app.detail {
            DetailView::PermissionList { .. } => app.add_permission_allow_start(),
            DetailView::McpServerList { .. } => {
                if let Some(name) = app.mcp_selected_inventory_name() {
                    app.add_mcp_from_inventory(&name)?;
                } else {
                    app.add_mcp_start();
                }
            }
            _ => {}
        },

        // Add deny permission
        (Focus::Detail, KeyCode::Char('D')) => {
            if matches!(app.detail, DetailView::PermissionList { .. }) {
                app.add_permission_deny_start();
            }
        }

        // Delete
        (Focus::Detail, KeyCode::Char('x')) => match &app.detail {
            DetailView::PermissionList { .. } => app.delete_permission_start(),
            DetailView::McpServerList { .. } => app.delete_mcp_start(),
            _ => {}
        },

        _ => {}
    }

    Ok(())
}

fn handle_input_key(app: &mut App, key: KeyEvent) -> Result<()> {
    match key.code {
        KeyCode::Enter => app.handle_input_confirm()?,
        KeyCode::Esc => app.handle_input_cancel(),
        KeyCode::Backspace => {
            if let DetailView::InputPrompt { input, .. } = &mut app.detail {
                input.backspace();
            }
        }
        KeyCode::Delete => {
            if let DetailView::InputPrompt { input, .. } = &mut app.detail {
                input.delete();
            }
        }
        KeyCode::Left => {
            if let DetailView::InputPrompt { input, .. } = &mut app.detail {
                input.move_left();
            }
        }
        KeyCode::Right => {
            if let DetailView::InputPrompt { input, .. } = &mut app.detail {
                input.move_right();
            }
        }
        KeyCode::Char(c) => {
            // Don't quit on 'q' in input mode
            if key.modifiers.contains(KeyModifiers::CONTROL) && c == 'c' {
                app.should_quit = true;
            } else if let DetailView::InputPrompt { input, .. } = &mut app.detail {
                input.insert(c);
            }
        }
        _ => {}
    }
    Ok(())
}

fn handle_confirm_key(app: &mut App, key: KeyEvent) -> Result<()> {
    match key.code {
        KeyCode::Char('y') => app.handle_confirm_yes()?,
        KeyCode::Char('n') | KeyCode::Esc => app.handle_confirm_no(),
        KeyCode::Char('q') => app.should_quit = true,
        _ => {}
    }
    Ok(())
}

fn handle_filter_key(app: &mut App, key: KeyEvent) -> Result<()> {
    let (filter, filtering, selected) = match &mut app.detail {
        DetailView::ProjectList {
            filter,
            filtering,
            selected,
            ..
        }
        | DetailView::ProjectDetail {
            filter,
            filtering,
            selected,
            ..
        } => (filter, filtering, selected),
        _ => return Ok(()),
    };

    match key.code {
        KeyCode::Esc => {
            filter.clear();
            *filtering = false;
            *selected = 0;
        }
        KeyCode::Enter => {
            *filtering = false;
            *selected = 0;
        }
        KeyCode::Backspace => {
            filter.pop();
            *selected = 0;
        }
        KeyCode::Char(c) => {
            if key.modifiers.contains(KeyModifiers::CONTROL) && c == 'c' {
                app.should_quit = true;
            } else {
                filter.push(c);
                *selected = 0;
            }
        }
        _ => {}
    }
    Ok(())
}
