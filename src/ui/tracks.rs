use super::theme::{self, format_duration};
use crate::app::{App, FocusPane};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == FocusPane::Tracks;
    let playlist_name = app
        .playlists
        .get(app.selected_playlist)
        .map(|p| p.name.as_str())
        .unwrap_or("Canciones");

    let block = Block::default()
        .title(Span::styled(
            format!(" {playlist_name} ({}) ", app.tracks.len()),
            theme::title_style(focused),
        ))
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(theme::block_border_style(focused))
        .style(Style::default().bg(theme::BG));

    if app.tracks.is_empty() {
        let empty = Paragraph::new("No hay archivos .mp3 en esta carpeta.")
            .style(Style::default().fg(theme::TEXT_MUTED))
            .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let header = Row::new(["", "Título", "Artista", "Álbum", "Duración"])
        .style(
            Style::default()
                .fg(theme::TEXT_MUTED)
                .add_modifier(Modifier::BOLD),
        )
        .bottom_margin(1);

    let playing_path = app.now_playing.as_ref().map(|t| &t.path);

    let rows: Vec<Row> = app
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, track)| {
            let is_current = playing_path == Some(&track.path);
            let indicator = if is_current {
                if app.is_paused { "⏸" } else { "▶" }
            } else {
                ""
            };
            let duration_str = track
                .duration
                .map(format_duration)
                .unwrap_or_else(|| "--:--".to_string());

            let row_style = if is_current {
                Style::default()
                    .fg(theme::ACCENT_GREEN)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::TEXT_PRIMARY)
            };

            let num_or_icon = if indicator.is_empty() {
                format!("{:>2}", idx + 1)
            } else {
                format!(" {indicator}")
            };

            Row::new([
                Cell::from(num_or_icon),
                Cell::from(track.title.as_str()),
                Cell::from(track.artist.as_str()),
                Cell::from(track.album.as_str()),
                Cell::from(duration_str),
            ])
            .style(row_style)
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Percentage(40),
            Constraint::Percentage(26),
            Constraint::Percentage(24),
            Constraint::Length(8),
        ],
    )
    .header(header)
    .block(block)
    .row_highlight_style(theme::selected_row_style(focused));

    let mut state = TableState::default();
    state.select(Some(app.selected_track));

    frame.render_stateful_widget(table, area, &mut state);
}
