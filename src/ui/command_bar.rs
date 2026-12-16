use crate::core::drives::DriveInfo;
use crate::ui::theme::Theme;
use eframe::egui::{self, Color32, ProgressBar, RichText, Stroke, Ui};
use humansize::{format_size, BINARY};

pub struct CommandBarState {
    pub selected_drive_idx: usize,
    pub custom_path: String,
    pub is_scanning: bool,
    pub status_text: String,
    pub scanned_files: u64,
    pub scanned_bytes: u64,
}

impl Default for CommandBarState {
    fn default() -> Self {
        Self {
            selected_drive_idx: 0,
            custom_path: String::new(),
            is_scanning: false,
            status_text: "Ready to scan".to_string(),
            scanned_files: 0,
            scanned_bytes: 0,
        }
    }
}

pub enum CommandBarAction {
    None,
    StartScan(String),
    StopScan,
    RefreshDrives,
}

pub fn render_command_bar(
    ui: &mut Ui,
    state: &mut CommandBarState,
    drives: &[DriveInfo],
) -> CommandBarAction {
    let mut action = CommandBarAction::None;

    ui.horizontal(|ui| {
        ui.add_space(4.0);

        // App Logo / Title
        ui.heading(
            RichText::new("PulseDisk")
                .color(Theme::ACCENT_PRIMARY)
                .strong(),
        );

        ui.separator();

        // Drive selector dropdown
        if !drives.is_empty() {
            let current_drive = &drives[state.selected_drive_idx.min(drives.len() - 1)];

            egui::ComboBox::from_id_source("drive_selector")
                .width(110.0)
                .selected_text(RichText::new(&current_drive.root).strong())
                .show_ui(ui, |ui| {
                    for (i, drive) in drives.iter().enumerate() {
                        let text = format!(
                            "{} (Free: {})",
                            drive.root,
                            format_size(drive.free_bytes, BINARY)
                        );
                        if ui
                            .selectable_value(&mut state.selected_drive_idx, i, text)
                            .clicked()
                        {
                            state.custom_path.clear();
                        }
                    }
                });

            // Live Drive Capacity Bar
            let usage_pct = current_drive.usage_percentage();
            let free_str = format_size(current_drive.free_bytes, BINARY);
            let total_str = format_size(current_drive.total_bytes, BINARY);
            let bar_text = format!("{:.0}% used ({} free of {})", usage_pct * 100.0, free_str, total_str);

            let bar_color = if usage_pct > 0.90 {
                Theme::ACCENT_DANGER
            } else if usage_pct > 0.75 {
                Theme::ACCENT_WARNING
            } else {
                Theme::ACCENT_PRIMARY
            };

            ui.add_sized(
                [220.0, 20.0],
                ProgressBar::new(usage_pct)
                    .show_percentage()
                    .fill(bar_color)
                    .text(RichText::new(bar_text).size(11.0).color(Color32::WHITE)),
            );
        }

        ui.separator();

        // Custom Folder Path input
        ui.label(RichText::new("Path:").color(Theme::TEXT_SECONDARY));
        let path_edit = ui.add_sized(
            [240.0, 22.0],
            egui::TextEdit::singleline(&mut state.custom_path)
                .hint_text("Enter custom path or use selected drive..."),
        );

        if path_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let target = if !state.custom_path.trim().is_empty() {
                state.custom_path.trim().to_string()
            } else if !drives.is_empty() {
                drives[state.selected_drive_idx.min(drives.len() - 1)]
                    .root
                    .clone()
            } else {
                "C:\\".to_string()
            };
            action = CommandBarAction::StartScan(target);
        }

        // Action Buttons: Scan / Stop
        if state.is_scanning {
            if ui
                .button(
                    RichText::new("Stop")
                        .color(Color32::WHITE)
                        .strong(),
                )
                .clicked()
            {
                action = CommandBarAction::StopScan;
            }

            ui.spinner();
        } else {
            let scan_btn = egui::Button::new(
                RichText::new("Scan")
                    .color(Color32::WHITE)
                    .strong(),
            )
            .fill(Theme::ACCENT_PRIMARY)
            .stroke(Stroke::NONE);

            if ui.add(scan_btn).clicked() {
                let target = if !state.custom_path.trim().is_empty() {
                    state.custom_path.trim().to_string()
                } else if !drives.is_empty() {
                    drives[state.selected_drive_idx.min(drives.len() - 1)]
                        .root
                        .clone()
                } else {
                    "C:\\".to_string()
                };
                action = CommandBarAction::StartScan(target);
            }
        }

        ui.separator();

        // Global Status Indicator / Counters
        ui.label(
            RichText::new(&state.status_text)
                .color(Theme::TEXT_SECONDARY)
                .size(12.0),
        );

        if state.scanned_files > 0 {
            let metric_str = format!(
                "| {} files ({})",
                state.scanned_files,
                format_size(state.scanned_bytes, BINARY)
            );
            ui.label(
                RichText::new(metric_str)
                    .color(Theme::TEXT_MUTED)
                    .monospace()
                    .size(12.0),
            );
        }
    });

    action
}
