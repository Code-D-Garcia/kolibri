use super::theme::{self, format_duration};
use crate::app::App;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::{self, Marker};
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Circle, Line as CanvasLine, Points};
use ratatui::widgets::{Block, LineGauge, Paragraph};
use std::f64::consts::PI;

pub fn render(frame: &mut Frame, area: Rect, app: &mut App) {
    frame.render_widget(Block::default().style(Style::default().bg(theme::BG)), area);

    // Reserve space for: vinyl + spacer(1) + title(1) + spacer(1) + progress(1) + bottom hint(1).
    let max_vinyl_h = area.height.saturating_sub(8).clamp(6, 26);
    let max_vinyl_w = area.width.saturating_sub(4);
    // Terminal cells are ~1:2 (width:height), so width = 2 * height yields a square in pixels.
    let vinyl_h = max_vinyl_h.min(max_vinyl_w / 2).max(4);
    let vinyl_w = (vinyl_h * 2).min(max_vinyl_w);

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(vinyl_h),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(area);

    let vinyl_area = center_horizontally(vertical[1], vinyl_w);
    render_vinyl(frame, vinyl_area, app);

    let title_area = center_horizontally(vertical[3], area.width.saturating_sub(4));
    render_track_title(frame, title_area, app);

    let bar_width = area.width.saturating_sub(8).clamp(20, 64).min(area.width);
    let bar_area = center_horizontally(vertical[5], bar_width);
    render_duration_bar(frame, bar_area, app);

    let hint = Paragraph::new(
        "f / Esc Salir de Focus  │  Espacio Pausa  │  , / . Seek  │  n / p Cambiar canción",
    )
    .alignment(Alignment::Center)
    .style(Style::default().fg(theme::TEXT_MUTED));
    frame.render_widget(hint, vertical[7]);
}

fn render_vinyl(frame: &mut Frame, area: Rect, app: &App) {
    let angle = app.vinyl_angle;
    let tonearm_t = app.tonearm_pos;
    let spinning = app.is_playing && !app.is_paused;

    let rim_color = if spinning {
        theme::BORDER_ACTIVE
    } else {
        theme::BORDER_INACTIVE
    };
    let halo_color = if spinning {
        Color::Rgb(40, 56, 88)
    } else {
        Color::Rgb(24, 27, 40)
    };

    let canvas = Canvas::default()
        .background_color(theme::BG)
        .marker(Marker::Braille)
        .x_bounds([-1.10, 1.24])
        .y_bounds([-1.17, 1.17])
        .paint(move |ctx| {
            // Subtle outer ambient halo.
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 1.01,
                color: halo_color,
            });

            // Dense concentric vinyl grooves for a solid, realistic LP body.
            let mut step = 0usize;
            let mut r = 0.43;
            while r <= 0.96 {
                let groove_color = if step % 3 == 0 {
                    Color::Rgb(44, 49, 72)
                } else {
                    Color::Rgb(27, 30, 46)
                };
                ctx.draw(&Circle {
                    x: 0.0,
                    y: 0.0,
                    radius: r,
                    color: groove_color,
                });
                r += 0.026;
                step += 1;
            }

            // Crisp outer bevel rim.
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 0.97,
                color: rim_color,
            });

            // Anisotropic specular sheen (bow-tie light reflection across the grooves).
            let mut sheen_soft = Vec::new();
            let mut sheen_bright = Vec::new();
            for side in [0.0, PI] {
                let base = angle + side;
                for i in -3_i32..=3 {
                    let a = base + (i as f64) * 0.065;
                    let target = if i.abs() <= 1 {
                        &mut sheen_bright
                    } else {
                        &mut sheen_soft
                    };
                    let mut rr = 0.46;
                    while rr <= 0.94 {
                        target.push((rr * a.cos(), rr * a.sin()));
                        rr += 0.045;
                    }
                }
            }
            ctx.draw(&Points {
                coords: &sheen_soft,
                color: Color::Rgb(78, 92, 132),
            });
            ctx.draw(&Points {
                coords: &sheen_bright,
                color: if spinning {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                },
            });

            // Run-out groove (smooth inner ring before the label).
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 0.39,
                color: Color::Rgb(20, 22, 34),
            });

            // Modern filled center label.
            let mut lr = 0.10;
            while lr <= 0.34 {
                ctx.draw(&Circle {
                    x: 0.0,
                    y: 0.0,
                    radius: lr,
                    color: Color::Rgb(34, 46, 78),
                });
                lr += 0.03;
            }

            // Label outer accent ring.
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 0.35,
                color: theme::ACCENT,
            });

            // Rotating modern geometric label accent (a sleek colored arc/sector).
            let mut label_arc = Vec::new();
            for i in 0..=10 {
                let a = angle + (i as f64) * 0.08;
                for rr in [0.16, 0.21, 0.26, 0.31] {
                    label_arc.push((rr * a.cos(), rr * a.sin()));
                }
            }
            ctx.draw(&Points {
                coords: &label_arc,
                color: theme::ACCENT_WARM,
            });

            // Opposite subtle label marker line for crisp rotation readability.
            let opp = angle + PI;
            ctx.draw(&CanvasLine {
                x1: 0.12 * opp.cos(),
                y1: 0.12 * opp.sin(),
                x2: 0.32 * opp.cos(),
                y2: 0.32 * opp.sin(),
                color: theme::TEXT_PRIMARY,
            });

            // Center spindle collar and hole.
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 0.08,
                color: theme::TEXT_PRIMARY,
            });
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 0.03,
                color: theme::BG,
            });

            // Minimalist animated tonearm (top-right pivot, swings onto the disc when playing).
            let pivot_x = 1.04;
            let pivot_y = 0.88;
            let elbow_x = lerp(1.12, 0.96, tonearm_t);
            let elbow_y = lerp(0.16, 0.14, tonearm_t);
            let tip_x = lerp(1.06, 0.74, tonearm_t);
            let tip_y = lerp(-0.24, -0.22, tonearm_t);

            // Pivot base.
            ctx.draw(&Circle {
                x: pivot_x,
                y: pivot_y,
                radius: 0.10,
                color: theme::BORDER_INACTIVE,
            });
            ctx.draw(&Circle {
                x: pivot_x,
                y: pivot_y,
                radius: 0.05,
                color: theme::TEXT_PRIMARY,
            });

            // Tonearm segments and headshell cartridge.
            ctx.draw(&CanvasLine {
                x1: pivot_x,
                y1: pivot_y,
                x2: elbow_x,
                y2: elbow_y,
                color: theme::TEXT_MUTED,
            });
            ctx.draw(&CanvasLine {
                x1: elbow_x,
                y1: elbow_y,
                x2: tip_x,
                y2: tip_y,
                color: theme::TEXT_PRIMARY,
            });
            ctx.draw(&Circle {
                x: tip_x,
                y: tip_y,
                radius: 0.035,
                color: if spinning {
                    theme::ACCENT_WARM
                } else {
                    theme::BORDER_INACTIVE
                },
            });
        });

    frame.render_widget(canvas, area);
}

fn render_track_title(frame: &mut Frame, area: Rect, app: &App) {
    let line = match &app.now_playing {
        Some(track) => {
            let (icon, icon_color) = if app.is_paused {
                ("⏸ ", theme::ACCENT_WARM)
            } else if app.is_playing {
                ("▶ ", theme::ACCENT_GREEN)
            } else {
                ("■ ", theme::TEXT_MUTED)
            };

            Line::from(vec![
                Span::styled(icon, Style::default().fg(icon_color)),
                Span::styled(
                    track.title.as_str(),
                    Style::default()
                        .fg(theme::TEXT_PRIMARY)
                        .add_modifier(Modifier::BOLD),
                ),
            ])
        }
        None => Line::from(vec![
            Span::styled("♪ ", Style::default().fg(theme::TEXT_MUTED)),
            Span::styled(
                "Nada reproduciéndose",
                Style::default().fg(theme::TEXT_MUTED),
            ),
        ]),
    };

    frame.render_widget(Paragraph::new(line).alignment(Alignment::Center), area);
}

fn render_duration_bar(frame: &mut Frame, area: Rect, app: &mut App) {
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

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(8),
            Constraint::Length(6),
        ])
        .split(area);

    app.areas.progress_bar = chunks[1];

    frame.render_widget(
        Paragraph::new(pos_str).style(Style::default().fg(theme::TEXT_MUTED)),
        chunks[0],
    );

    let gauge = LineGauge::default()
        .filled_style(Style::default().fg(theme::ACCENT))
        .unfilled_style(Style::default().fg(theme::BORDER_INACTIVE))
        .line_set(symbols::line::THICK)
        .ratio(ratio);
    frame.render_widget(gauge, chunks[1]);

    frame.render_widget(
        Paragraph::new(format!(" {dur_str}")).style(Style::default().fg(theme::TEXT_MUTED)),
        chunks[2],
    );
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn center_horizontally(area: Rect, width: u16) -> Rect {
    let w = width.min(area.width);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    Rect {
        x,
        y: area.y,
        width: w,
        height: area.height,
    }
}
