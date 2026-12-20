use super::theme::{self, format_duration};
use crate::app::{App, FocusPane};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState};

pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == FocusPane::Tracks;
    let playlist_name = app
        .playlists
        .get(app.selected_playlist)
        .map(|p| p.name.as_str())
        .unwrap_or("Canciones");

    let filtered = app.filtered_track_indices();
    let show_search = app.search_active || !app.search_query.is_empty();

    let (search_area, table_area) = if show_search {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(3)])
            .split(area);
        (Some(chunks[0]), chunks[1])
    } else {
        (None, area)
    };

    if let Some(s_area) = search_area {
        let cursor = if app.search_active { "▏" } else { "" };
        let search_line = Line::from(vec![
            Span::styled(" / ", Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("{}{}", app.search_query, cursor),
                Style::default().fg(theme::TEXT_PRIMARY),
            ),
        ]);
        let search_box = Paragraph::new(search_line).block(
            Block::default()
                .title(Span::styled(
                    " Buscar (Enter: aplicar, Esc: limpiar) ",
                    Style::default().fg(theme::TEXT_MUTED),
                ))
                .borders(Borders::ALL)
                .border_type(theme::BORDER_TYPE)
                .border_style(theme::block_border_style(app.search_active))
                .style(Style::default().bg(theme::SURFACE)),
        );
        frame.render_widget(search_box, s_area);
    }

    let block = Block::default()
        .title(Span::styled(
            format!(" {playlist_name} ({}) ", filtered.len()),
            theme::title_style(focused),
        ))
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(theme::block_border_style(focused))
        .style(Style::default().bg(theme::BG));

    app.areas.tracks_inner = block.inner(table_area);
    app.areas.tracks_header_height = 2; // 1 header line + 1 bottom_margin

    if filtered.is_empty() {
        let msg = if app.tracks.is_empty() {
            "No hay archivos .mp3 en esta carpeta."
        } else {
            "Ninguna canción coincide con la búsqueda."
        };
        let empty = Paragraph::new(msg)
            .style(Style::default().fg(theme::TEXT_MUTED))
            .block(block);
        frame.render_widget(empty, table_area);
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

    let rows: Vec<Row> = filtered
        .iter()
        .enumerate()
        .map(|(visible_idx, &track_idx)| {
            let track = &app.tracks[track_idx];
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
                format!("{:>2}", visible_idx + 1)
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

    let mut state = TableState::default().with_offset(app.tracks_offset);
    state.select(Some(app.selected_track.min(filtered.len().saturating_sub(1))));

    frame.render_stateful_widget(table, table_area, &mut state);
    app.tracks_offset = state.offset();
}
