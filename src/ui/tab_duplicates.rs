use crate::core::arena::{DiskArena, LargestFileEntry};
use crate::core::duplicate::{DuplicateFinder, DuplicateGroup};
use crate::ui::theme::Theme;
use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use humansize::{format_size, BINARY};
use std::path::PathBuf;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum DuplicateSubTab {
    LargestFiles,
    DuplicateGroups,
}

pub struct DuplicatesState {
    pub sub_tab: DuplicateSubTab,
    pub min_size_mb: u64,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub is_searching_duplicates: bool,
    pub largest_files: Vec<LargestFileEntry>,
}

impl Default for DuplicatesState {
    fn default() -> Self {
        Self {
            sub_tab: DuplicateSubTab::LargestFiles,
            min_size_mb: 1, // Default >= 1 MB
            duplicate_groups: Vec::new(),
            is_searching_duplicates: false,
            largest_files: Vec::new(),
        }
    }
}

pub enum DuplicatesAction {
    None,
    FindDuplicates(Vec<(PathBuf, u64)>),
    RecyclePaths(Vec<PathBuf>),
}

pub fn render_duplicates_tab(
    ui: &mut Ui,
    arena: &DiskArena,
    state: &mut DuplicatesState,
) -> DuplicatesAction {
    let mut action = DuplicatesAction::None;

    // Sub-tab selection header
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut state.sub_tab,
            DuplicateSubTab::LargestFiles,
            RichText::new("📊 Top 200 Largest Files").strong(),
        );

        ui.selectable_value(
            &mut state.sub_tab,
            DuplicateSubTab::DuplicateGroups,
            RichText::new("👥 3-Stage Duplicate Finder").strong(),
        );

        // Auto-refresh largest files when arena is loaded
        if state.sub_tab == DuplicateSubTab::LargestFiles && state.largest_files.is_empty() && !arena.nodes.is_empty() {
            state.largest_files = arena.top_largest_files(200);
        }
    });

    ui.separator();

    match state.sub_tab {
        DuplicateSubTab::LargestFiles => {
            render_largest_files(ui, arena, state, &mut action);
        }
        DuplicateSubTab::DuplicateGroups => {
            render_duplicate_groups(ui, arena, state, &mut action);
        }
    }

    action
}

fn render_largest_files(
    ui: &mut Ui,
    arena: &DiskArena,
    state: &mut DuplicatesState,
    action: &mut DuplicatesAction,
) {
    if state.largest_files.is_empty() {
        if !arena.nodes.is_empty() {
            state.largest_files = arena.top_largest_files(200);
        } else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("No files found. Scan a drive or folder first.")
                        .color(Theme::TEXT_MUTED),
                );
            });
            return;
        }
    }

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Showing Top {} Largest Files", state.largest_files.len()))
                .color(Theme::TEXT_PRIMARY)
                .strong(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("🔄 Refresh").clicked() {
                state.largest_files = arena.top_largest_files(200);
            }
        });
    });

    ui.add_space(4.0);

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(50.0).at_least(40.0))  // Rank
        .column(Column::initial(220.0).at_least(120.0)) // Name
        .column(Column::initial(110.0).at_least(80.0))  // Size
        .column(Column::initial(130.0).at_least(100.0)) // Modified
        .column(Column::remainder())                    // Full Path
        .header(24.0, |mut header| {
            header.col(|ui| {
                ui.strong("#");
            });
            header.col(|ui| {
                ui.strong("File Name");
            });
            header.col(|ui| {
                ui.strong("Size");
            });
            header.col(|ui| {
                ui.strong("Last Modified");
            });
            header.col(|ui| {
                ui.strong("Full Path");
            });
        })
        .body(|body| {
            let num_rows = state.largest_files.len();
            body.rows(24.0, num_rows, |mut row| {
                let idx = row.index();
                let file = &state.largest_files[idx];

                row.col(|ui| {
                    ui.label(RichText::new((idx + 1).to_string()).color(Theme::TEXT_MUTED));
                });

                row.col(|ui| {
                    let label = ui.selectable_label(false, &file.name);
                    label.context_menu(|ui| {
                        if ui.button("📂 Open in Explorer").clicked() {
                            let _ = std::process::Command::new("explorer.exe")
                                .arg("/select,")
                                .arg(&file.path)
                                .spawn();
                            ui.close_menu();
                        }
                        if ui.button("📋 Copy Path").clicked() {
                            ui.output_mut(|o| {
                                o.copied_text = file.path.to_string_lossy().to_string();
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(
                                RichText::new("🗑 Move to Recycle Bin")
                                    .color(Theme::ACCENT_DANGER),
                            )
                            .clicked()
                        {
                            *action = DuplicatesAction::RecyclePaths(vec![file.path.clone()]);
                            ui.close_menu();
                        }
                    });
                });

                row.col(|ui| {
                    ui.label(
                        RichText::new(format_size(file.size, BINARY))
                            .color(Theme::TEXT_PRIMARY)
                            .monospace(),
                    );
                });

                row.col(|ui| {
                    let mod_str = if file.modified_unix > 0 {
                        DateTime::from_timestamp(file.modified_unix, 0)
                            .map(|dt| {
                                let local: DateTime<Local> = dt.into();
                                local.format("%Y-%m-%d %H:%M").to_string()
                            })
                            .unwrap_or_else(|| "-".to_string())
                    } else {
                        "-".to_string()
                    };
                    ui.label(RichText::new(mod_str).color(Theme::TEXT_MUTED).size(11.0));
                });

                row.col(|ui| {
                    ui.label(
                        RichText::new(file.path.to_string_lossy())
                            .color(Theme::TEXT_SECONDARY)
                            .size(11.0),
                    );
                });
            });
        });
}

fn render_duplicate_groups(
    ui: &mut Ui,
    arena: &DiskArena,
    state: &mut DuplicatesState,
    action: &mut DuplicatesAction,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Minimum File Size:").strong());

        egui::ComboBox::from_id_source("dup_min_size")
            .width(110.0)
            .selected_text(format!("≥ {} MB", state.min_size_mb))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.min_size_mb, 1, "≥ 1 MB");
                ui.selectable_value(&mut state.min_size_mb, 5, "≥ 5 MB");
                ui.selectable_value(&mut state.min_size_mb, 10, "≥ 10 MB");
                ui.selectable_value(&mut state.min_size_mb, 50, "≥ 50 MB");
                ui.selectable_value(&mut state.min_size_mb, 100, "≥ 100 MB");
            });

        let search_btn = egui::Button::new(
            RichText::new("⚡ Find Duplicates (3-Stage BLAKE3)")
                .color(Color32::WHITE)
                .strong(),
        )
        .fill(Theme::ACCENT_PRIMARY);

        if ui
            .add_enabled(!state.is_searching_duplicates && !arena.nodes.is_empty(), search_btn)
            .clicked()
        {
            state.is_searching_duplicates = true;
            let min_bytes = state.min_size_mb * 1024 * 1024;
            let candidates = arena.collect_files_above_size(min_bytes);
            *action = DuplicatesAction::FindDuplicates(candidates);
        }

        if state.is_searching_duplicates {
            ui.spinner();
            ui.label(RichText::new("Comparing hashes...").color(Theme::TEXT_MUTED));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !state.duplicate_groups.is_empty() {
                let total_wasted: u64 = state.duplicate_groups.iter().map(|g| g.wasted_bytes()).sum();
                let selected_bytes: u64 = state.duplicate_groups.iter().map(|g| g.selected_bytes()).sum();

                ui.label(
                    RichText::new(format!(
                        "Selected: {} | Total Wasted: {}",
                        format_size(selected_bytes, BINARY),
                        format_size(total_wasted, BINARY)
                    ))
                    .color(Theme::ACCENT_WARNING)
                    .strong(),
                );
            }
        });
    });

    ui.add_space(6.0);

    // Smart Selection & Batch Recycle Action Bar
    if !state.duplicate_groups.is_empty() {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Smart Select:").color(Theme::TEXT_SECONDARY));

            if ui.button("Keep Oldest (Select Newer)").clicked() {
                DuplicateFinder::select_all_except_oldest(&mut state.duplicate_groups);
            }

            if ui.button("Keep Newest (Select Older)").clicked() {
                DuplicateFinder::select_all_except_newest(&mut state.duplicate_groups);
            }

            if ui.button("Deselect All").clicked() {
                DuplicateFinder::deselect_all(&mut state.duplicate_groups);
            }

            ui.separator();

            // Collect selected files
            let selected_paths: Vec<PathBuf> = state
                .duplicate_groups
                .iter()
                .flat_map(|g| g.files.iter().filter(|f| f.selected_for_delete).map(|f| f.path.clone()))
                .collect();

            let recycle_btn = egui::Button::new(
                RichText::new(format!("🗑 Recycle Selected ({})", selected_paths.len()))
                    .color(Color32::WHITE)
                    .strong(),
            )
            .fill(Theme::ACCENT_DANGER);

            if ui
                .add_enabled(!selected_paths.is_empty(), recycle_btn)
                .clicked()
            {
                *action = DuplicatesAction::RecyclePaths(selected_paths);
            }
        });

        ui.add_space(6.0);
    }

    if state.duplicate_groups.is_empty() {
        ui.centered_and_justified(|ui| {
            let msg = if state.is_searching_duplicates {
                "Harnessing BLAKE3 parallel hash pipeline..."
            } else {
                "No duplicates searched or found. Select a minimum size and click 'Find Duplicates'."
            };
            ui.label(RichText::new(msg).color(Theme::TEXT_MUTED).size(14.0));
        });
        return;
    }

    // Render groups
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (g_idx, group) in state.duplicate_groups.iter_mut().enumerate() {
            let group_title = format!(
                "Group #{} — {} copies ({} each, {} wasted) — Hash: {}...",
                g_idx + 1,
                group.files.len(),
                format_size(group.file_size, BINARY),
                format_size(group.wasted_bytes(), BINARY),
                &group.hash_hex[..12.min(group.hash_hex.len())]
            );

            ui.group(|ui| {
                ui.label(RichText::new(group_title).strong().color(Theme::ACCENT_PRIMARY));
                ui.add_space(2.0);

                let mut selection_changed = false;
                for file in group.files.iter_mut() {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut file.selected_for_delete, "").changed() {
                            selection_changed = true;
                        }

                        let mod_str = if file.modified_unix > 0 {
                            DateTime::from_timestamp(file.modified_unix, 0)
                                .map(|dt| {
                                    let local: DateTime<Local> = dt.into();
                                    local.format("%Y-%m-%d %H:%M").to_string()
                                })
                                .unwrap_or_else(|| "-".to_string())
                        } else {
                            "-".to_string()
                        };

                        ui.label(RichText::new(&mod_str).color(Theme::TEXT_MUTED).size(11.0));
                        ui.label(
                            RichText::new(file.path.to_string_lossy())
                                .color(if file.selected_for_delete {
                                    Theme::ACCENT_DANGER
                                } else {
                                    Theme::TEXT_PRIMARY
                                })
                                .monospace()
                                .size(12.0),
                        );
                    });
                }

                if selection_changed {
                    group.enforce_at_least_one_retained();
                }
            });

            ui.add_space(4.0);
        }
    });
}
