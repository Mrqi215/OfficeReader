use crate::ReaderSettings;

pub fn font_scale_percent(value: &str) -> u8 {
    match value {
        "small" => 90,
        "large" => 125,
        _ => 100,
    }
}

pub fn font_scale_name(percent: u8) -> &'static str {
    match percent {
        90 => "small",
        125 => "large",
        _ => "medium",
    }
}

pub fn apply_display_settings(
    settings: &mut ReaderSettings,
    mode: &str,
    dark_theme: bool,
    font_scale: u8,
    reading_width: u32,
) {
    settings.reader_mode = if mode.eq_ignore_ascii_case("excel") {
        "excel"
    } else {
        "word"
    }
    .into();
    settings.color_theme = if dark_theme { "dark" } else { "light" }.into();
    settings.font_scale = font_scale_name(font_scale).into();
    settings.reading_width = reading_width.max(480);
}

#[cfg(test)]
mod tests {
    use super::{apply_display_settings, font_scale_name, font_scale_percent};
    use crate::ReaderSettings;

    #[test]
    fn maps_display_settings_without_losing_window_state() {
        let mut settings = ReaderSettings {
            window_x: Some(12),
            window_y: Some(24),
            window_width: 1200,
            ..ReaderSettings::default()
        };
        apply_display_settings(&mut settings, "Excel", true, 125, 400);
        assert_eq!(settings.reader_mode, "excel");
        assert_eq!(settings.color_theme, "dark");
        assert_eq!(settings.font_scale, "large");
        assert_eq!(settings.reading_width, 480);
        assert_eq!(settings.window_x, Some(12));
        assert_eq!(font_scale_percent("small"), 90);
        assert_eq!(font_scale_name(100), "medium");
    }
}
