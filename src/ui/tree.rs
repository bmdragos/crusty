use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};

use crate::app::{App, Focus};

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Tree;
    let border_color = if focused {
        Color::LightCyan
    } else {
        Color::DarkGray
    };

    let block = Block::default()
        .title(" Navigation ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let visible = app.tree.visible_indices();

    let items: Vec<ListItem> = visible
        .iter()
        .map(|&idx| {
            let node = &app.tree.nodes[idx];
            let indent = "  ".repeat(node.depth as usize);
            let icon = if node.expandable {
                if node.expanded {
                    "▼ "
                } else {
                    "▸ "
                }
            } else {
                "  "
            };

            let style = if node.depth == 0 {
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };

            let line = Line::from(vec![
                Span::raw(indent),
                Span::styled(icon, style),
                Span::styled(&node.label, style),
            ]);
            ListItem::new(line)
        })
        .collect();

    // Find which position in the visible list corresponds to tree.selected
    let selected_pos = visible
        .iter()
        .position(|&i| i == app.tree.selected);

    let mut state = ListState::default();
    state.select(selected_pos);

    let list = List::new(items)
        .block(block)
        .highlight_style(if focused {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(Color::Gray)
        })
        .highlight_symbol(if focused { ">" } else { " " });

    frame.render_stateful_widget(list, area, &mut state);
}
