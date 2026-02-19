use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, DetailView, Focus};
use crate::model::tree_node::Scope;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let status_text = if let Some(ref msg) = app.status_message {
        Line::from(Span::styled(
            msg.as_str(),
            Style::default().fg(Color::LightGreen),
        ))
    } else {
        // Show contextual keybind hints
        let hints = match (&app.focus, &app.detail) {
            (Focus::Tree, _) => {
                "j/k:navigate  Enter:open  h:collapse  Tab:pane  q:quit"
            }
            (Focus::Detail, DetailView::McpServerList { scope, .. }) => {
                if *scope == Scope::Project {
                    "j/k:nav  p:promote  t:toggle  a:add from inventory  x:delete  Tab:tree  q:quit"
                } else {
                    "j/k:nav  d:demote  t:toggle  a:add  x:delete  Tab:tree  q:quit"
                }
            }
            (Focus::Detail, DetailView::PermissionList { .. }) => {
                "j/k:nav  a:add allow  D:add deny  x:delete  Tab:tree  q:quit"
            }
            (Focus::Detail, DetailView::PluginList { .. }) => {
                "j/k:nav  t:toggle  Tab:tree  q:quit"
            }
            (Focus::Detail, DetailView::ProjectList { filtering: true, .. }) => {
                "Type to filter  Enter:apply  Esc:clear"
            }
            (Focus::Detail, DetailView::ProjectList { .. }) => {
                "j/k:nav  s:sort  /:filter  Enter:detail  a:activate  h:back  q:quit"
            }
            (Focus::Detail, DetailView::ProjectDetail { filtering: true, .. }) => {
                "Type to filter  Enter:apply  Esc:clear"
            }
            (Focus::Detail, DetailView::ProjectDetail { .. }) => {
                "j/k:nav  /:filter  Enter/a:activate  h:back  q:quit"
            }
            (Focus::Detail, DetailView::ClaudeMdView { .. }) => {
                "j/k:scroll  Tab:tree  q:quit"
            }
            (Focus::Detail, DetailView::InputPrompt { .. }) => {
                "Type to enter value  Enter:confirm  Esc:cancel"
            }
            (Focus::Detail, DetailView::Confirm { .. }) => {
                "y:confirm  n/Esc:cancel"
            }
            _ => "j/k:navigate  Tab:switch pane  q:quit",
        };
        Line::from(Span::styled(
            hints,
            Style::default().fg(Color::DarkGray),
        ))
    };

    let bar = Paragraph::new(status_text).style(Style::default().bg(Color::Rgb(20, 20, 20)));
    frame.render_widget(bar, area);
}
