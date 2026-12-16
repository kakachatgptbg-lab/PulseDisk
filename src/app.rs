use crate::core::arena::DiskArena;
use crate::core::drives::DriveInfo;
use crate::core::scanner::{ScannerWorker, UiCommand, WorkerEvent};
use crate::ui::command_bar::{
    render_command_bar, CommandBarAction, CommandBarState,
};
use crate::ui::tab_analyzer::{
    render_space_analyzer, AnalyzerAction, AnalyzerState,
};
use crate::ui::tab_cleaner::{render_smart_cleaner, CleanerAction, CleanerState};
use crate::ui::tab_duplicates::{
    render_duplicates_tab, DuplicatesAction, DuplicatesState,
};
use crate::ui::theme::Theme;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{self, Color32, RichText, TopBottomPanel};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum MainTab {
    SpaceAnalyzer,
    SmartCleaner,
    DuplicatesAndLarge,
}

pub struct PulseDiskApp {
    tx_cmd: Sender<UiCommand>,
    rx_event: Receiver<WorkerEvent>,
    cancel_flag: Arc<AtomicBool>,

    drives: Vec<DriveInfo>,
    arena: DiskArena,
    active_tab: MainTab,

    command_bar_state: CommandBarState,
    analyzer_state: AnalyzerState,
    cleaner_state: CleanerState,
    duplicates_state: DuplicatesState,

    toast_message: Option<(String, std::time::Instant)>,
}

impl PulseDiskApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Theme::apply(&_cc.egui_ctx);

        let (tx_cmd, rx_cmd) = crossbeam_channel::unbounded();
        let (tx_event, rx_event) = crossbeam_channel::unbounded();
        let cancel_flag = Arc::new(AtomicBool::new(false));

        ScannerWorker::spawn(rx_cmd, tx_event, Arc::clone(&cancel_flag));

        let drives = DriveInfo::list_drives();

        Self {
            tx_cmd,
            rx_event,
            cancel_flag,
            drives,
            arena: DiskArena::new(),
            active_tab: MainTab::SpaceAnalyzer,
            command_bar_state: CommandBarState::default(),
            analyzer_state: AnalyzerState::default(),
            cleaner_state: CleanerState::default(),
            duplicates_state: DuplicatesState::default(),
            toast_message: None,
        }
    }

    fn poll_events(&mut self) {
        while let Ok(event) = self.rx_event.try_recv() {
            match event {
                WorkerEvent::ScanProgress {
                    files_scanned,
                    bytes_scanned,
                    current_path,
                } => {
                    self.command_bar_state.scanned_files = files_scanned;
                    self.command_bar_state.scanned_bytes = bytes_scanned;
                    self.command_bar_state.status_text = format!("Scanning: {}", current_path);
                }
                WorkerEvent::ScanCompleted(arena) => {
                    self.command_bar_state.is_scanning = false;
                    self.command_bar_state.status_text = "Scan completed".to_string();

                    // Prepopulate largest files
                    self.duplicates_state.largest_files = arena.top_largest_files(200);

                    // Reset tree and treemap view
                    let root = arena.root;
                    self.analyzer_state.current_dir = root;
                    self.analyzer_state.treemap_view.reset(root);
                    if let Some(r) = root {
                        if r.0 < arena.nodes.len() {
                            self.analyzer_state
                                .treemap_view
                                .push_breadcrumb(r, arena.nodes[r.0].name.to_string());
                        }
                    }

                    self.arena = arena;
                    self.set_toast("Disk analysis completed successfully.");
                }
                WorkerEvent::CleanPreviewReady(plan) => {
                    self.cleaner_state.is_computing_preview = false;
                    self.cleaner_state.preview_plan = Some(plan);
                }
                WorkerEvent::CleanCompleted(report) => {
                    self.cleaner_state.is_executing_clean = false;
                    self.cleaner_state.last_report = Some(report.clone());
                    self.set_toast(format!(
                        "Cleanup finished: {} items moved to Recycle Bin.",
                        report.recycled_count
                    ));
                }
                WorkerEvent::DuplicatesReady(groups) => {
                    self.duplicates_state.is_searching_duplicates = false;
                    self.duplicates_state.duplicate_groups = groups;
                    self.set_toast("Duplicate file comparison completed.");
                }
                WorkerEvent::RecycleCompleted {
                    recycled_count,
                    failed_count,
                    recycled_bytes: _,
                } => {
                    self.set_toast(format!(
                        "Recycled {} items ({} failed).",
                        recycled_count, failed_count
                    ));
                    // Re-filter largest files if modified
                    self.duplicates_state.largest_files = self.arena.top_largest_files(200);
                }
                WorkerEvent::JobCancelled => {
                    self.command_bar_state.is_scanning = false;
                    self.cleaner_state.is_computing_preview = false;
                    self.cleaner_state.is_executing_clean = false;
                    self.duplicates_state.is_searching_duplicates = false;
                    self.command_bar_state.status_text = "Operation cancelled".to_string();
                    self.set_toast("Operation cancelled.");
                }
            }
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), std::time::Instant::now()));
    }
}

impl eframe::App for PulseDiskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        // Request continuous repaint while background work is in progress
        if self.command_bar_state.is_scanning
            || self.cleaner_state.is_computing_preview
            || self.cleaner_state.is_executing_clean
            || self.duplicates_state.is_searching_duplicates
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        // 1. TOP COMMAND BAR & TAB HEADER
        TopBottomPanel::top("top_command_bar")
            .frame(egui::Frame::default().fill(Theme::BG_PANEL).inner_margin(8.0))
            .show(ctx, |ui| {
                let cmd_action =
                    render_command_bar(ui, &mut self.command_bar_state, &self.drives);

                match cmd_action {
                    CommandBarAction::StartScan(path) => {
                        self.command_bar_state.is_scanning = true;
                        self.command_bar_state.status_text = "Starting scan...".to_string();
                        let _ = self.tx_cmd.send(UiCommand::StartScan(PathBuf::from(path)));
                    }
                    CommandBarAction::StopScan => {
                        self.cancel_flag.store(true, Ordering::SeqCst);
                        let _ = self.tx_cmd.send(UiCommand::CancelJob);
                    }
                    CommandBarAction::RefreshDrives => {
                        self.drives = DriveInfo::list_drives();
                    }
                    CommandBarAction::None => {}
                }

                ui.add_space(6.0);

                // Tab Switcher Bar
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.active_tab,
                        MainTab::SpaceAnalyzer,
                        RichText::new("💾 Space Analyzer").strong().size(13.0),
                    );

                    ui.selectable_value(
                        &mut self.active_tab,
                        MainTab::SmartCleaner,
                        RichText::new("🧹 Smart Cache Cleaner").strong().size(13.0),
                    );

                    ui.selectable_value(
                        &mut self.active_tab,
                        MainTab::DuplicatesAndLarge,
                        RichText::new("🔍 Duplicate & Large Files").strong().size(13.0),
                    );

                    // Active toast message
                    if let Some((msg, created)) = &self.toast_message {
                        if created.elapsed().as_secs() < 5 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("✔ {}", msg))
                                            .color(Theme::ACCENT_SUCCESS)
                                            .strong(),
                                    );
                                },
                            );
                        }
                    }
                });
            });

        // 2. CENTRAL PANEL (ACTIVE TAB CONTENT)
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Theme::BG_APP).inner_margin(10.0))
            .show(ctx, |ui| match self.active_tab {
                MainTab::SpaceAnalyzer => {
                    let action = render_space_analyzer(
                        ui,
                        &self.arena,
                        &mut self.analyzer_state,
                    );
                    if let AnalyzerAction::Recycle(path) = action {
                        let _ = self.tx_cmd.send(UiCommand::RecyclePaths(vec![path]));
                    }
                }
                MainTab::SmartCleaner => {
                    let action = render_smart_cleaner(ui, &mut self.cleaner_state);
                    match action {
                        CleanerAction::RequestPreview(rules) => {
                            let _ = self.tx_cmd.send(UiCommand::PreviewClean(rules));
                        }
                        CleanerAction::ExecuteClean(plan) => {
                            let _ = self.tx_cmd.send(UiCommand::ExecuteClean(plan));
                        }
                        CleanerAction::None => {}
                    }
                }
                MainTab::DuplicatesAndLarge => {
                    let action = render_duplicates_tab(
                        ui,
                        &self.arena,
                        &mut self.duplicates_state,
                    );
                    match action {
                        DuplicatesAction::FindDuplicates(candidates) => {
                            let _ = self.tx_cmd.send(UiCommand::FindDuplicates(candidates));
                        }
                        DuplicatesAction::RecyclePaths(paths) => {
                            let _ = self.tx_cmd.send(UiCommand::RecyclePaths(paths));
                        }
                        DuplicatesAction::None => {}
                    }
                }
            });
    }
}
