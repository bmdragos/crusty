pub mod detail;
pub mod editor;
pub mod status_bar;
pub mod tree;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};

use crate::app::App;

pub fn render(app: &App, frame: &mut Frame) {
    let [main_area, status_area] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [tree_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)])
            .areas(main_area);

    tree::render(app, frame, tree_area);
    detail::render(app, frame, detail_area);
    status_bar::render(app, frame, status_area);
}
