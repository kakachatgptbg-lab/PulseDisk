use crate::core::arena::{DiskArena, NodeId};
use crate::ui::theme::Theme;
use eframe::egui::{
    self, Align2, Color32, FontId, Rect, Rounding, Sense, Stroke, Ui, Vec2,
};
use humansize::{format_size, BINARY};

#[derive(Debug, Clone)]
pub struct TreemapRect {
    pub id: NodeId,
    pub rect: Rect,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

pub enum TreemapAction {
    None,
    ZoomInto(NodeId),
    NavigateTo(NodeId),
}

pub struct TreemapView {
    pub current_root: Option<NodeId>,
    pub breadcrumbs: Vec<(NodeId, String)>,
}

impl Default for TreemapView {
    fn default() -> Self {
        Self {
            current_root: None,
            breadcrumbs: Vec::new(),
        }
    }
}

impl TreemapView {
    pub fn reset(&mut self, root: Option<NodeId>) {
        self.current_root = root;
        self.breadcrumbs.clear();
    }

    pub fn push_breadcrumb(&mut self, id: NodeId, name: String) {
        self.current_root = Some(id);
        self.breadcrumbs.push((id, name));
    }

    pub fn pop_to(&mut self, target_id: NodeId) {
        if let Some(pos) = self.breadcrumbs.iter().position(|(id, _)| *id == target_id) {
            self.breadcrumbs.truncate(pos + 1);
            self.current_root = Some(target_id);
        }
    }
}

pub fn render_treemap(
    ui: &mut Ui,
    arena: &DiskArena,
    view: &mut TreemapView,
) -> TreemapAction {
    let mut action = TreemapAction::None;

    if arena.nodes.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("No scan data available. Select a drive and click Scan.")
                    .color(Theme::TEXT_MUTED),
            );
        });
        return action;
    }

    // Determine current root node for treemap display
    let root_id = view.current_root.unwrap_or_else(|| {
        let r = arena.root.unwrap_or(NodeId(0));
        view.current_root = Some(r);
        if view.breadcrumbs.is_empty() && r.0 < arena.nodes.len() {
            view.breadcrumbs
                .push((r, arena.nodes[r.0].name.to_string()));
        }
        r
    });

    if root_id.0 >= arena.nodes.len() {
        return action;
    }

    // 1. Breadcrumb navigation header
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Treemap Path:")
                .color(Theme::TEXT_SECONDARY)
                .strong(),
        );

        let mut nav_to = None;
        for (i, (b_id, b_name)) in view.breadcrumbs.iter().enumerate() {
            if i > 0 {
                ui.label(egui::RichText::new(">").color(Theme::TEXT_MUTED));
            }
            let is_last = i == view.breadcrumbs.len() - 1;
            let text = egui::RichText::new(b_name).color(if is_last {
                Theme::ACCENT_PRIMARY
            } else {
                Theme::TEXT_SECONDARY
            });

            if ui.link(text).clicked() && !is_last {
                nav_to = Some(*b_id);
            }
        }

        if let Some(id) = nav_to {
            view.pop_to(id);
            action = TreemapAction::NavigateTo(id);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let total_size = arena.nodes[root_id.0].size;
            ui.label(
                egui::RichText::new(format!("Current: {}", format_size(total_size, BINARY)))
                    .color(Theme::TEXT_MUTED)
                    .size(11.0),
            );
        });
    });

    ui.add_space(2.0);

    // 2. Allocate canvas for Treemap
    let available_size = ui.available_size();
    if available_size.x < 10.0 || available_size.y < 10.0 {
        return action;
    }

    let (response, painter) = ui.allocate_painter(available_size, Sense::click());
    let canvas_rect = response.rect;

    // Collect children of root node
    let root_node = &arena.nodes[root_id.0];
    let mut children: Vec<(NodeId, u64)> = root_node
        .children
        .iter()
        .map(|&cid| (cid, arena.nodes[cid.0].size))
        .filter(|&(_, s)| s > 0)
        .collect();

    if children.is_empty() {
        painter.rect_filled(canvas_rect, Rounding::same(4.0), Theme::BG_CARD);
        painter.text(
            canvas_rect.center(),
            Align2::CENTER_CENTER,
            "Folder is empty or contains only 0-byte items",
            FontId::proportional(14.0),
            Theme::TEXT_MUTED,
        );
        return action;
    }

    // Sort descending by size
    children.sort_by(|a, b| b.1.cmp(&a.1));

    // Compute Squarified Treemap layout
    let layout_rects = compute_squarified_layout(canvas_rect, &children, arena);

    let hover_pos = response.hover_pos();
    let mut hovered_item: Option<&TreemapRect> = None;

    // Render each rectangle
    for item in &layout_rects {
        let is_hovered = hover_pos.map_or(false, |p| item.rect.contains(p));
        if is_hovered {
            hovered_item = Some(item);
        }

        let base_color = Theme::extension_color(&item.name, item.is_dir);
        let fill_color = if is_hovered {
            Color32::from_rgb(
                base_color.r().saturating_add(30),
                base_color.g().saturating_add(30),
                base_color.b().saturating_add(30),
            )
        } else {
            base_color
        };

        let stroke = if is_hovered {
            Stroke::new(2.0, Color32::WHITE)
        } else {
            Stroke::new(1.0, Theme::BG_APP)
        };

        painter.rect_filled(item.rect, Rounding::same(2.0), fill_color);
        painter.rect_stroke(item.rect, Rounding::same(2.0), stroke);

        // Render text label if space permits
        if item.rect.width() > 40.0 && item.rect.height() > 18.0 {
            let label = if item.rect.width() > 70.0 && item.rect.height() > 32.0 {
                format!("{}\n{}", item.name, format_size(item.size, BINARY))
            } else {
                item.name.clone()
            };

            let text_pos = item.rect.min + Vec2::new(4.0, 4.0);
            painter.text(
                text_pos,
                Align2::LEFT_TOP,
                label,
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }

    // Hover tooltip
    if let Some(item) = hovered_item {
        let full_path = arena.get_full_path(item.id);
        let pct = if root_node.size > 0 {
            (item.size as f64 / root_node.size as f64) * 100.0
        } else {
            0.0
        };

        let tooltip_text = format!(
            "{}\nType: {}\nSize: {} ({:.1}% of view)\nPath: {}",
            item.name,
            if item.is_dir { "Directory" } else { "File" },
            format_size(item.size, BINARY),
            pct,
            full_path.display()
        );

        response.clone().on_hover_text(tooltip_text);

        // Click to drill down into folder
        if response.clicked() && item.is_dir {
            view.push_breadcrumb(item.id, item.name.clone());
            action = TreemapAction::ZoomInto(item.id);
        }
    }

    action
}

/// Squarified Treemap Algorithm implementation
fn compute_squarified_layout(
    bounds: Rect,
    items: &[(NodeId, u64)],
    arena: &DiskArena,
) -> Vec<TreemapRect> {
    let mut rects = Vec::new();
    let total_size: u64 = items.iter().map(|(_, s)| *s).sum();
    if total_size == 0 || bounds.width() <= 1.0_f32 || bounds.height() <= 1.0_f32 {
        return rects;
    }

    let total_area = (bounds.width() * bounds.height()) as f64;
    let normalized_values: Vec<(NodeId, f64, u64)> = items
        .iter()
        .map(|&(id, size)| {
            let area = (size as f64 / total_size as f64) * total_area;
            (id, area, size)
        })
        .collect();

    squarify(&normalized_values, Vec::new(), bounds, &mut rects, arena);
    rects
}

fn squarify(
    children: &[(NodeId, f64, u64)],
    mut current_row: Vec<(NodeId, f64, u64)>,
    bounds: Rect,
    result: &mut Vec<TreemapRect>,
    arena: &DiskArena,
) {
    if children.is_empty() {
        if !current_row.is_empty() {
            layout_row(&current_row, bounds, result, arena);
        }
        return;
    }

    let next_item = children[0];
    let mut candidate_row = current_row.clone();
    candidate_row.push(next_item);

    let shorter_side = bounds.width().min(bounds.height()) as f64;

    if current_row.is_empty()
        || worst_aspect_ratio(&candidate_row, shorter_side)
            <= worst_aspect_ratio(&current_row, shorter_side)
    {
        // Adding item improves or maintains aspect ratio
        squarify(&children[1..], candidate_row, bounds, result, arena);
    } else {
        // Current row is optimal; layout current row and start new one in remaining bounds
        let remaining_bounds = layout_row(&current_row, bounds, result, arena);
        squarify(children, Vec::new(), remaining_bounds, result, arena);
    }
}

fn worst_aspect_ratio(row: &[(NodeId, f64, u64)], length: f64) -> f64 {
    if row.is_empty() || length <= 0.0 {
        return f64::MAX;
    }

    let sum: f64 = row.iter().map(|(_, area, _)| *area).sum();
    if sum <= 0.0 {
        return f64::MAX;
    }

    let mut max_aspect = 0.0;
    let length_sq = length * length;

    for (_, area, _) in row {
        let aspect = (length_sq * area) / (sum * sum);
        let inv_aspect = (sum * sum) / (length_sq * area);
        let worst = aspect.max(inv_aspect);
        if worst > max_aspect {
            max_aspect = worst;
        }
    }

    max_aspect
}

fn layout_row(
    row: &[(NodeId, f64, u64)],
    bounds: Rect,
    result: &mut Vec<TreemapRect>,
    arena: &DiskArena,
) -> Rect {
    let sum: f64 = row.iter().map(|(_, area, _)| *area).sum();
    if sum <= 0.0 || bounds.width() <= 0.0_f32 || bounds.height() <= 0.0_f32 {
        return bounds;
    }

    let horizontal = bounds.width() >= bounds.height();

    if horizontal {
        // Cut vertically along width
        let row_width = (sum / bounds.height() as f64).min(bounds.width() as f64) as f32;
        let mut y = bounds.min.y;

        for &(id, area, size) in row {
            let item_height = if sum > 0.0 {
                (area / sum * bounds.height() as f64) as f32
            } else {
                0.0
            };

            let item_rect = Rect::from_min_size(
                egui::pos2(bounds.min.x, y),
                Vec2::new(row_width, item_height),
            );

            let node = &arena.nodes[id.0];
            result.push(TreemapRect {
                id,
                rect: item_rect,
                name: node.name.to_string(),
                size,
                is_dir: node.is_dir,
            });

            y += item_height;
        }

        Rect::from_min_max(
            egui::pos2(bounds.min.x + row_width, bounds.min.y),
            bounds.max,
        )
    } else {
        // Cut horizontally along height
        let row_height = (sum / bounds.width() as f64).min(bounds.height() as f64) as f32;
        let mut x = bounds.min.x;

        for &(id, area, size) in row {
            let item_width = if sum > 0.0 {
                (area / sum * bounds.width() as f64) as f32
            } else {
                0.0
            };

            let item_rect = Rect::from_min_size(
                egui::pos2(x, bounds.min.y),
                Vec2::new(item_width, row_height),
            );

            let node = &arena.nodes[id.0];
            result.push(TreemapRect {
                id,
                rect: item_rect,
                name: node.name.to_string(),
                size,
                is_dir: node.is_dir,
            });

            x += item_width;
        }

        Rect::from_min_max(
            egui::pos2(bounds.min.x, bounds.min.y + row_height),
            bounds.max,
        )
    }
}
