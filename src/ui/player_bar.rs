use super::theme::{self, format_duration};
use crate::app::App;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, LineGauge, Paragraph};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(Style::default().fg(theme::BORDER_INACTIVE))
        .style(Style::default().bg(theme::SURFACE));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    // Row 1: Now playing info + Shuffle / Repeat / Volume
    let (status_icon, title_text, artist_text) = match &app.now_playing {
        Some(track) => {
            let icon = if app.is_paused {
                "⏸ "
            } else if app.is_playing {
                "▶ "
            } else {
                "■ "
            };
            (icon, track.title.as_str(), track.artist.as_str())
        }
        None => ("♪ ", "Nada reproduciéndose", "Pulsa Enter en una canción"),
    };

    let vol_pct = (app.config.volume * 100.0).round() as u8;
    let shuffle_label = if app.config.shuffle { "SHUFFLE" } else { "shuffle" };
    let shuffle_color = if app.config.shuffle {
        theme::ACCENT_GREEN
    } else {
        theme::TEXT_MUTED
    };

    let info_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(34)])
        .split(rows[0]);

    let now_playing_line = Line::from(vec![
        Span::styled(status_icon, Style::default().fg(theme::ACCENT_GREEN)),
        Span::styled(
            title_text,
            Style::default()
                .fg(theme::TEXT_PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" — ", Style::default().fg(theme::TEXT_MUTED)),
        Span::styled(artist_text, Style::default().fg(theme::ACCENT)),
    ]);
    frame.render_widget(Paragraph::new(now_playing_line), info_chunks[0]);

    let flags_line = Line::from(vec![
        Span::styled(shuffle_label, Style::default().fg(shuffle_color)),
        Span::styled("  │  ", Style::default().fg(theme::BORDER_INACTIVE)),
        Span::styled(
            format!("Repeat: {}", app.config.repeat_mode.label()),
            Style::default().fg(theme::TEXT_PRIMARY),
        ),
        Span::styled("  │  ", Style::default().fg(theme::BORDER_INACTIVE)),
        Span::styled(format!("Vol {vol_pct:>3}%"), Style::default().fg(theme::ACCENT_WARM)),
    ]);
    frame.render_widget(Paragraph::new(flags_line), info_chunks[1]);

    // Row 2: Progress bar + timestamps
    let pos_str = format_duration(app.position);
    let dur_str = app
        .duration
        .map(format_duration)
        .unwrap_or_else(|| "--:--".to_string());
    let ratio = match app.duration {
        Some(total) if !total.is_zero() => {
            (app.position.as_secs_f64() / total.as_secs_f64()).clamp(0.0, 1.0)
        }
        _ => 0.0,
    };

    let progress_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(10),
            Constraint::Length(6),
        ])
        .split(rows[1]);

    frame.render_widget(
        Paragraph::new(pos_str).style(Style::default().fg(theme::TEXT_MUTED)),
        progress_chunks[0],
    );

    let gauge = LineGauge::default()
        .filled_style(Style::default().fg(theme::ACCENT))
        .unfilled_style(Style::default().fg(theme::BORDER_INACTIVE))
        .line_set(symbols::line::THICK)
        .ratio(ratio);
    frame.render_widget(gauge, progress_chunks[1]);

    frame.render_widget(
        Paragraph::new(format!(" {dur_str}")).style(Style::default().fg(theme::TEXT_MUTED)),
        progress_chunks[2],
    );

    // Row 3: Keybindings hint bar
    let hints = Paragraph::new(
        "Tab/←→ Panel │ ↑↓ Mover │ Enter Reproducir │ Espacio Pausa │ n/p Sig/Ant │ +/- Vol │ s Shuffle │ r Repeat │ o Raíz │ q Salir",
    )
    .style(Style::default().fg(theme::TEXT_MUTED));
    frame.render_widget(hints, rows[2]);
}
