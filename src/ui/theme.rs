use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::BorderType;

pub const BG: Color = Color::Rgb(17, 19, 28);
pub const SURFACE: Color = Color::Rgb(26, 29, 43);
pub const BORDER_INACTIVE: Color = Color::Rgb(58, 64, 90);
pub const BORDER_ACTIVE: Color = Color::Rgb(122, 162, 247);
pub const ACCENT: Color = Color::Rgb(125, 207, 255);
pub const ACCENT_GREEN: Color = Color::Rgb(158, 206, 106);
pub const ACCENT_WARM: Color = Color::Rgb(224, 175, 104);
pub const ACCENT_ERR: Color = Color::Rgb(247, 118, 142);
pub const TEXT_PRIMARY: Color = Color::Rgb(218, 224, 242);
pub const TEXT_MUTED: Color = Color::Rgb(128, 137, 179);

pub const BORDER_TYPE: BorderType = BorderType::Rounded;

pub fn block_border_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(BORDER_ACTIVE)
    } else {
        Style::default().fg(BORDER_INACTIVE)
    }
}

pub fn title_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT_MUTED).add_modifier(Modifier::BOLD)
    }
}

pub fn selected_row_style(focused: bool) -> Style {
    if focused {
        Style::default()
            .bg(SURFACE)
            .fg(ACCENT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(SURFACE).fg(TEXT_PRIMARY)
    }
}

pub fn format_duration(d: std::time::Duration) -> String {
    let total_secs = d.as_secs();
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}
