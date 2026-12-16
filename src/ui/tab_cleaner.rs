use crate::core::cleaner::{CleanPlan, CleanReport, CleanRule, SmartCleaner};
use crate::ui::theme::Theme;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Ui};
use humansize::{format_size, BINARY};
use std::collections::HashSet;

pub struct CleanerState {
    pub rules: Vec<CleanRule>,
    pub selected_rule_ids: HashSet<String>,
    pub preview_plan: Option<CleanPlan>,
    pub last_report: Option<CleanReport>,
    pub is_computing_preview: bool,
    pub is_executing_clean: bool,
    pub show_confirm_modal: bool,
}

impl Default for CleanerState {
    fn default() -> Self {
        let rules = SmartCleaner::load_rules("rules.json");
        let mut selected = HashSet::new();
        for r in &rules {
            if r.default_enabled {
                selected.insert(r.id.clone());
            }
        }

        Self {
            rules,
            selected_rule_ids: selected,
            preview_plan: None,
            last_report: None,
            is_computing_preview: false,
            is_executing_clean: false,
            show_confirm_modal: false,
        }
    }
}

pub enum CleanerAction {
    None,
    RequestPreview(Vec<CleanRule>),
    ExecuteClean(CleanPlan),
}

pub fn render_smart_cleaner(ui: &mut Ui, state: &mut CleanerState) -> CleanerAction {
    let mut action = CleanerAction::None;

    // Top action bar
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Smart Cache Cleaner").strong());

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Dry-Run Preview Button
            let preview_btn = egui::Button::new(
                RichText::new("🔍 Run Dry-Run Preview")
                    .color(Color32::WHITE)
                    .strong(),
            )
            .fill(Theme::ACCENT_PRIMARY);

            if ui
                .add_enabled(!state.is_computing_preview && !state.is_executing_clean, preview_btn)
                .clicked()
            {
                let selected_rules: Vec<CleanRule> = state
                    .rules
                    .iter()
                    .filter(|r| state.selected_rule_ids.contains(&r.id))
                    .cloned()
                    .collect();

                state.is_computing_preview = true;
                action = CleanerAction::RequestPreview(selected_rules);
            }

            if state.is_computing_preview {
                ui.spinner();
                ui.label(RichText::new("Analyzing targets...").color(Theme::TEXT_MUTED));
            }

            // Quick select/deselect buttons
            if ui.button("Select All").clicked() {
                for r in &state.rules {
                    state.selected_rule_ids.insert(r.id.clone());
                }
            }
            if ui.button("Deselect All").clicked() {
                state.selected_rule_ids.clear();
            }
        });
    });

    ui.add_space(8.0);

    // Dry-Run Preview Banner if ready
    if let Some(plan) = &state.preview_plan {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Dry-Run Preview Ready")
                            .color(Theme::ACCENT_SUCCESS)
                            .strong()
                            .size(15.0),
                    );

                    let summary = format!(
                        "Reclaimable: {} across {} items ({} locked/skipped)",
                        format_size(plan.total_reclaimable_bytes, BINARY),
                        plan.total_file_count,
                        plan.skipped_locked_count
                    );
                    ui.label(RichText::new(summary).color(Theme::TEXT_PRIMARY));

                    // Process warnings
                    if !plan.active_process_warnings.is_empty() {
                        let warn_text = format!(
                            "⚠ Active processes detected: {}",
                            plan.active_process_warnings.join(", ")
                        );
                        ui.label(
                            RichText::new(warn_text)
                                .color(Theme::ACCENT_WARNING)
                                .strong(),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let clean_btn = egui::Button::new(
                        RichText::new("🗑 Clean Selected to Recycle Bin")
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Theme::ACCENT_DANGER);

                    if ui
                        .add_enabled(
                            !state.is_executing_clean && plan.total_file_count > 0,
                            clean_btn,
                        )
                        .clicked()
                    {
                        state.show_confirm_modal = true;
                    }

                    if state.is_executing_clean {
                        ui.spinner();
                        ui.label(RichText::new("Recycling...").color(Theme::TEXT_MUTED));
                    }
                });
            });
        });

        ui.add_space(8.0);
    }

    // Execution report banner if available
    if let Some(report) = &state.last_report {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                let text = format!(
                    "Cleanup Completed: {} items safely recycled ({}) | {} errors",
                    report.recycled_count,
                    format_size(report.recycled_bytes, BINARY),
                    report.failed_count
                );
                let color = if report.failed_count == 0 {
                    Theme::ACCENT_SUCCESS
                } else {
                    Theme::ACCENT_WARNING
                };
                ui.label(RichText::new(text).color(color).strong());
            });
        });
        ui.add_space(8.0);
    }

    // Rules Table / Cards
    egui::ScrollArea::vertical().show(ui, |ui| {
        for rule in &state.rules {
            let mut is_checked = state.selected_rule_ids.contains(&rule.id);

            ui.group(|ui| {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut is_checked, "").changed() {
                        if is_checked {
                            state.selected_rule_ids.insert(rule.id.clone());
                        } else {
                            state.selected_rule_ids.remove(&rule.id);
                        }
                    }

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&rule.name).strong().size(14.0));

                            // Category Chip
                            let cat_color = match rule.category.as_str() {
                                "System" => Theme::COLOR_CACHE,
                                "DevTools" => Theme::COLOR_CODE,
                                "Browsers" => Theme::COLOR_MEDIA,
                                _ => Theme::COLOR_OTHER,
                            };
                            ui.label(
                                RichText::new(format!(" {} ", rule.category))
                                    .background_color(cat_color)
                                    .color(Color32::WHITE)
                                    .size(10.0),
                            );

                            if let Some(hours) = rule.min_age_hours {
                                ui.label(
                                    RichText::new(format!("Older than {}h", hours))
                                        .color(Theme::TEXT_MUTED)
                                        .size(11.0),
                                );
                            }
                        });

                        ui.label(
                            RichText::new(&rule.description)
                                .color(Theme::TEXT_SECONDARY)
                                .size(12.0),
                        );

                        // Target paths preview
                        let paths_preview = rule.target_paths.join("  |  ");
                        ui.label(
                            RichText::new(paths_preview)
                                .color(Theme::TEXT_MUTED)
                                .monospace()
                                .size(11.0),
                        );
                    });
                });
            });

            ui.add_space(4.0);
        }
    });

    // Confirmation Modal Dialog
    if state.show_confirm_modal {
        if let Some(plan) = &state.preview_plan {
            let ctx = ui.ctx().clone();
            egui::Window::new("Confirm Safe Cleanup")
                .collapsible(false)
                .resizable(false)
                .fixed_size([440.0, 220.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Are you sure you want to proceed with cleanup?")
                            .strong()
                            .size(15.0),
                    );

                    ui.add_space(6.0);
                    let details = format!(
                        "• {} items will be moved to the Windows Recycle Bin.\n• Total space to reclaim: {}\n• SafetyGuard will protect all critical OS files.\n• Locked files will be skipped automatically.",
                        plan.total_file_count,
                        format_size(plan.total_reclaimable_bytes, BINARY)
                    );
                    ui.label(RichText::new(details).color(Theme::TEXT_SECONDARY));

                    if !plan.active_process_warnings.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "⚠ Warning: Running processes detected ({})",
                                plan.active_process_warnings.join(", ")
                            ))
                            .color(Theme::ACCENT_WARNING)
                            .strong(),
                        );
                    }

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(
                                RichText::new("Confirm & Move to Recycle Bin")
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .clicked()
                        {
                            state.show_confirm_modal = false;
                            state.is_executing_clean = true;
                            action = CleanerAction::ExecuteClean(plan.clone());
                        }

                        if ui.button("Cancel").clicked() {
                            state.show_confirm_modal = false;
                        }
                    });
                });
        }
    }

    action
}
