use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub struct Theme;

impl Theme {
    pub const BG_APP: Color32 = Color32::from_rgb(20, 21, 26);
    pub const BG_PANEL: Color32 = Color32::from_rgb(26, 28, 35);
    pub const BG_CARD: Color32 = Color32::from_rgb(32, 35, 44);
    pub const BG_HOVER: Color32 = Color32::from_rgb(42, 46, 58);
    pub const BORDER: Color32 = Color32::from_rgb(48, 53, 66);

    pub const ACCENT_PRIMARY: Color32 = Color32::from_rgb(76, 120, 221);
    pub const ACCENT_SUCCESS: Color32 = Color32::from_rgb(16, 185, 129);
    pub const ACCENT_WARNING: Color32 = Color32::from_rgb(245, 158, 11);
    pub const ACCENT_DANGER: Color32 = Color32::from_rgb(239, 68, 68);

    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 244, 246);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(156, 163, 175);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(107, 114, 128);

    // Extension color palette for Treemap
    pub const COLOR_EXEC: Color32 = Color32::from_rgb(139, 92, 246);   // Violet
    pub const COLOR_ARCHIVE: Color32 = Color32::from_rgb(245, 158, 11); // Amber
    pub const COLOR_MEDIA: Color32 = Color32::from_rgb(6, 182, 212);    // Cyan
    pub const COLOR_CODE: Color32 = Color32::from_rgb(16, 185, 129);   // Emerald
    pub const COLOR_CACHE: Color32 = Color32::from_rgb(244, 63, 94);   // Rose
    pub const COLOR_OTHER: Color32 = Color32::from_rgb(100, 116, 139); // Slate

    pub fn apply(ctx: &egui::Context) {
        let mut visuals = Visuals::dark();

        visuals.panel_fill = Self::BG_PANEL;
        visuals.window_fill = Self::BG_CARD;
        visuals.faint_bg_color = Self::BG_APP;
        visuals.extreme_bg_color = Self::BG_APP;

        visuals.widgets.noninteractive.bg_fill = Self::BG_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Self::BORDER);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);

        visuals.widgets.inactive.bg_fill = Self::BG_CARD;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Self::BORDER);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Self::TEXT_SECONDARY);

        visuals.widgets.hovered.bg_fill = Self::BG_HOVER;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Self::ACCENT_PRIMARY);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);

        visuals.widgets.active.bg_fill = Self::ACCENT_PRIMARY;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, Self::ACCENT_PRIMARY);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);

        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        ctx.set_visuals(visuals);
    }

    pub fn extension_color(name: &str, is_dir: bool) -> Color32 {
        if is_dir {
            return Color32::from_rgb(70, 75, 90);
        }

        let lower = name.to_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");

        match ext {
            "exe" | "dll" | "sys" | "msi" | "cmd" | "bat" | "ps1" => Self::COLOR_EXEC,
            "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "iso" | "vmdk" => Self::COLOR_ARCHIVE,
            "mp4" | "mkv" | "avi" | "mov" | "mp3" | "flac" | "wav" | "jpg" | "jpeg" | "png"
            | "webp" | "gif" => Self::COLOR_MEDIA,
            "rs" | "ts" | "js" | "py" | "c" | "cpp" | "h" | "go" | "json" | "toml" | "yaml"
            | "xml" | "md" | "pdf" | "docx" | "xlsx" => Self::COLOR_CODE,
            "tmp" | "temp" | "cache" | "log" | "bak" | "old" | "dmp" | "wer" => Self::COLOR_CACHE,
            _ => Self::COLOR_OTHER,
        }
    }
}
