pub mod focus_mode;
pub mod player_bar;
pub mod playlists;
pub mod theme;
pub mod tracks;

use crate::app::{App, InputModalState};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(theme::BG)), area);

    if app.focus_mode {
        focus_mode::render(frame, area, app);
    } else {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(8),
                Constraint::Length(5),
            ])
            .split(area);

        render_header(frame, main_chunks[0], app);

        let body_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(28), Constraint::Percentage(72)])
            .split(main_chunks[1]);

        playlists::render(frame, body_chunks[0], app);
        tracks::render(frame, body_chunks[1], app);
        player_bar::render(frame, main_chunks[2], app);
    }

    if let Some(modal) = &app.root_modal {
        render_input_modal(
            frame,
            area,
            " Vincular carpeta raíz de música ",
            "Introduce la ruta de tu carpeta con MP3 (las subcarpetas serán playlists):",
            modal,
        );
    } else if let Some(modal) = &app.new_playlist_modal {
        render_input_modal(
            frame,
            area,
            " Nueva playlist (carpeta en raíz) ",
            "Nombre de la nueva carpeta/playlist (p. ej. Rock o Jazz/90s):",
            modal,
        );
    } else if app.show_help {
        render_help_modal(frame, area);
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let root_text = app
        .config
        .root_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Sin carpeta vinculada".to_string());

    let mut spans = vec![
        Span::styled(
            " ◈ KOLIBRI ",
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(theme::BORDER_INACTIVE)),
        Span::styled("Raíz: ", Style::default().fg(theme::TEXT_MUTED)),
        Span::styled(root_text, Style::default().fg(theme::TEXT_PRIMARY)),
    ];

    if let Some(status) = app.active_status() {
        spans.push(Span::styled("  •  ", Style::default().fg(theme::BORDER_INACTIVE)));
        spans.push(Span::styled(status, Style::default().fg(theme::ACCENT_WARM)));
    }

    let header = Paragraph::new(Line::from(spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(theme::BORDER_TYPE)
            .border_style(Style::default().fg(theme::BORDER_INACTIVE))
            .style(Style::default().bg(theme::BG)),
    );

    frame.render_widget(header, area);
}

fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    description: &str,
    modal: &InputModalState,
) {
    let popup_area = centered_rect(70, 9, area);
    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(Span::styled(
            title,
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(Style::default().fg(theme::BORDER_ACTIVE))
        .style(Style::default().bg(theme::SURFACE));

    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let help = Paragraph::new(description)
        .style(Style::default().fg(theme::TEXT_PRIMARY))
        .wrap(Wrap { trim: true });
    frame.render_widget(help, rows[0]);

    let input_box = Paragraph::new(format!("{}▏", modal.input))
        .style(Style::default().fg(theme::ACCENT))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(theme::BORDER_TYPE)
                .border_style(Style::default().fg(theme::BORDER_ACTIVE))
                .style(Style::default().bg(theme::BG)),
        );
    frame.render_widget(input_box, rows[1]);

    if let Some(err) = &modal.error {
        let err_line = Paragraph::new(err.as_str()).style(Style::default().fg(theme::ACCENT_ERR));
        frame.render_widget(err_line, rows[2]);
    }

    let hint = Paragraph::new("Enter: Guardar   Esc: Cancelar")
        .style(Style::default().fg(theme::TEXT_MUTED));
    frame.render_widget(hint, rows[3]);
}

fn render_help_modal(frame: &mut Frame, area: Rect) {
    let popup_area = centered_rect(68, 19, area);
    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(Span::styled(
            " Atajos de teclado y ratón ",
            Style::default()
                .fg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(theme::BORDER_TYPE)
        .border_style(Style::default().fg(theme::BORDER_ACTIVE))
        .style(Style::default().bg(theme::SURFACE));

    let lines = vec![
        help_line("Tab / ← → / h l", "Cambiar foco entre Playlists y Canciones"),
        help_line("↑ ↓ / j k", "Navegar por la lista actual"),
        help_line("Enter", "Abrir playlist o reproducir canción"),
        help_line("Espacio", "Pausar / Reanudar"),
        help_line("x", "Detener reproducción"),
        help_line("n / p", "Siguiente / Anterior canción"),
        help_line(", . / Shift+← →", "Retroceder / Adelantar 5 segundos"),
        help_line("+ / -", "Subir / Bajar volumen"),
        help_line("s / r", "Alternar Shuffle / Modo Repeat (Off, All, One)"),
        help_line("f", "Activar / salir del Modo Focus (vinilo)"),
        help_line("/ (Esc)", "Buscar en la playlist (Esc limpia el filtro)"),
        help_line("N", "Crear nueva carpeta/playlist dentro de la raíz"),
        help_line("o", "Vincular o cambiar carpeta raíz"),
        help_line("R / F5", "Recargar biblioteca"),
        help_line("Ratón", "Clic en listas, doble clic para reproducir, clic en barra para Seek"),
        help_line("? / Esc / q", "Cerrar esta ayuda (? / F1) o salir (q)"),
    ];

    let body = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: true });
    frame.render_widget(body, popup_area);
}

fn help_line<'a>(key: &'a str, desc: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!("  {key:<18} "),
            Style::default()
                .fg(theme::ACCENT_WARM)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(desc, Style::default().fg(theme::TEXT_PRIMARY)),
    ])
}

fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(height),
            Constraint::Fill(1),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);

    horizontal[1]
}
