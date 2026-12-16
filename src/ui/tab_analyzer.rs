use crate::core::arena::{DiskArena, NodeId};
use crate::ui::theme::Theme;
use crate::ui::treemap::{render_treemap, TreemapAction, TreemapView};
use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, ProgressBar, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use humansize::{format_size, BINARY};
use std::path::PathBuf;

pub struct AnalyzerState {
    pub current_dir: Option<NodeId>,
    pub selected_node: Option<NodeId>,
    pub treemap_view: TreemapView,
}

impl Default for AnalyzerState {
    fn default() -> Self {
        Self {
            current_dir: None,
            selected_node: None,
            treemap_view: TreemapView::default(),
        }
    }
}

pub enum AnalyzerAction {
    None,
    Recycle(PathBuf),
    NavigateTo(NodeId),
}

pub fn render_space_analyzer(
    ui: &mut Ui,
    arena: &DiskArena,
    state: &mut AnalyzerState,
) -> AnalyzerAction {
    let mut action = AnalyzerAction::None;

    if arena.nodes.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("No disk scan loaded. Please click 'Scan' on the top command bar.")
                    .color(Theme::TEXT_MUTED)
                    .size(15.0),
            );
        });
        return action;
    }

    // Default current directory to root if not set
    let root_id = arena.root.unwrap_or(NodeId(0));
    let current_id = state.current_dir.unwrap_or(root_id);

    if current_id.0 >= arena.nodes.len() {
        return action;
    }

    let current_node = &arena.nodes[current_id.0];

    // Navigation / Breadcrumbs Bar for Table
    ui.horizontal(|ui| {
        // "Up one level" button
        let has_parent = current_node.parent.is_some();
        if ui
            .add_enabled(has_parent, egui::Button::new("⬆ Up"))
            .clicked()
        {
            if let Some(pid) = current_node.parent {
                state.current_dir = Some(pid);
                state.treemap_view.pop_to(pid);
            }
        }

        ui.separator();

        let current_path = arena.get_full_path(current_id);
        ui.label(
            RichText::new(format!("Location: {}", current_path.display()))
                .color(Theme::TEXT_PRIMARY)
                .strong(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "Total: {} ({} files)",
                    format_size(current_node.size, BINARY),
                    current_node.file_count
                ))
                .color(Theme::TEXT_SECONDARY)
                .monospace(),
            );
        });
    });

    ui.add_space(4.0);

    // Split View: Top half = Virtualized Table, Bottom half = Interactive Squarified Treemap
    let available_height = ui.available_height();
    let table_height = (available_height * 0.48).max(180.0);

    // Collect and sort children of current directory
    let mut child_ids: Vec<NodeId> = current_node.children.clone();
    child_ids.sort_by(|&a, &b| arena.nodes[b.0].size.cmp(&arena.nodes[a.0].size));

    // TOP HALF: Virtualized Table
    ui.group(|ui| {
        ui.set_height(table_height);

        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(320.0).at_least(140.0)) // Name
            .column(Column::initial(110.0).at_least(80.0))  // Size
            .column(Column::initial(140.0).at_least(100.0)) // % of Parent
            .column(Column::initial(90.0).at_least(60.0))   // Items
            .column(Column::remainder())                    // Modified
            .header(24.0, |mut header| {
                header.col(|ui| {
                    ui.strong("Name");
                });
                header.col(|ui| {
                    ui.strong("Size");
                });
                header.col(|ui| {
                    ui.strong("% of Parent");
                });
                header.col(|ui| {
                    ui.strong("Items");
                });
                header.col(|ui| {
                    ui.strong("Last Modified");
                });
            })
            .body(|body| {
                let num_rows = child_ids.len();
                body.rows(24.0, num_rows, |mut row| {
                    let idx = row.index();
                    let child_id = child_ids[idx];
                    let child = &arena.nodes[child_id.0];

                    let is_selected = state.selected_node == Some(child_id);
                    let icon = if child.is_dir { "📁 " } else { "📄 " };
                    let display_name = format!("{}{}", icon, child.name);

                    // Col 1: Name (Click to select, double click dir to navigate)
                    row.col(|ui| {
                        let text = RichText::new(display_name).color(if is_selected {
                            Theme::ACCENT_PRIMARY
                        } else {
                            Theme::TEXT_PRIMARY
                        });

                        let label_resp = ui.selectable_label(is_selected, text);

                        if label_resp.clicked() {
                            state.selected_node = Some(child_id);
                        }

                        if label_resp.double_clicked() && child.is_dir {
                            state.current_dir = Some(child_id);
                            state.treemap_view.push_breadcrumb(child_id, child.name.to_string());
                        }

                        // Right-click context menu
                        label_resp.context_menu(|ui| {
                            let child_path = arena.get_full_path(child_id);

                            if ui.button("📂 Open in Explorer").clicked() {
                                let _ = open_in_explorer(&child_path, child.is_dir);
                                ui.close_menu();
                            }

                            if ui.button("📋 Copy Path").clicked() {
                                ui.output_mut(|o| {
                                    o.copied_text = child_path.to_string_lossy().to_string();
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
                                action = AnalyzerAction::Recycle(child_path);
                                ui.close_menu();
                            }
                        });
                    });

                    // Col 2: Size
                    row.col(|ui| {
                        ui.label(
                            RichText::new(format_size(child.size, BINARY))
                                .color(Theme::TEXT_PRIMARY)
                                .monospace(),
                        );
                    });

                    // Col 3: % of Parent
                    row.col(|ui| {
                        let pct = if current_node.size > 0 {
                            (child.size as f64 / current_node.size as f64) as f32
                        } else {
                            0.0
                        };

                        let bar_color = if child.is_dir {
                            Theme::ACCENT_PRIMARY
                        } else {
                            Theme::extension_color(&child.name, false)
                        };

                        ui.add(
                            ProgressBar::new(pct)
                                .fill(bar_color)
                                .text(format!("{:.1}%", pct * 100.0)),
                        );
                    });

                    // Col 4: Items
                    row.col(|ui| {
                        let count_text = if child.is_dir {
                            child.file_count.to_string()
                        } else {
                            "-".to_string()
                        };
                        ui.label(RichText::new(count_text).color(Theme::TEXT_SECONDARY));
                    });

                    // Col 5: Last Modified
                    row.col(|ui| {
                        let mod_str = if child.modified_unix > 0 {
                            DateTime::from_timestamp(child.modified_unix, 0)
                                .map(|dt| {
                                    let local: DateTime<Local> = dt.into();
                                    local.format("%Y-%m-%d %H:%M").to_string()
                                })
                                .unwrap_or_else(|| "-".to_string())
                        } else {
                            "-".to_string()
                        };
                        ui.label(
                            RichText::new(mod_str)
                                .color(Theme::TEXT_MUTED)
                                .size(11.0),
                        );
                    });
                });
            });
    });

    ui.add_space(6.0);

    // BOTTOM HALF: Interactive Squarified Treemap
    ui.group(|ui| {
        let tm_action = render_treemap(ui, arena, &mut state.treemap_view);
        match tm_action {
            TreemapAction::ZoomInto(id) => {
                state.current_dir = Some(id);
            }
            TreemapAction::NavigateTo(id) => {
                state.current_dir = Some(id);
            }
            TreemapAction::None => {}
        }
    });

    action
}

fn open_in_explorer(path: &PathBuf, is_dir: bool) -> std::io::Result<()> {
    if is_dir {
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()?;
    } else {
        std::process::Command::new("explorer.exe")
            .arg("/select,")
            .arg(path)
            .spawn()?;
    }
    Ok(())
}
