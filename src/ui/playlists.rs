use super::theme;
use crate::app::{App, FocusPane};
use crate::library::scanner::PlaylistKind;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};

pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == FocusPane::Playlists;

    let items: Vec<ListItem> = app
        .playlists
        .iter()
        .map(|pl| {
            let icon = match pl.kind {
                PlaylistKind::All => "♫ ",
                PlaylistKind::Folder => "▸ ",
            };
            let line = Line::from(vec![
                Span::styled(icon, Style::default().fg(theme::ACCENT)),
                Span::styled(pl.name.as_str(), Style::default().fg(theme::TEXT_PRIMARY)),
                Span::styled(
                    format!(" ({})", pl.track_count),
                    Style::default().fg(theme::TEXT_MUTED),
                ),
            ]);
            ListItem::new(line)
        })
        .collect();

    let block = Block::default()
        .title(Span::styled(" Playlists ", theme::title_style(focused)))
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(theme::block_border_style(focused))
        .style(Style::default().bg(theme::BG));

    app.areas.playlists_inner = block.inner(area);

    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selected_row_style(focused))
        .highlight_symbol(" ");

    let mut state = ListState::default().with_offset(app.playlists_offset);
    if !app.playlists.is_empty() {
        state.select(Some(app.selected_playlist));
    }

    frame.render_stateful_widget(list, area, &mut state);
    app.playlists_offset = state.offset();
}
