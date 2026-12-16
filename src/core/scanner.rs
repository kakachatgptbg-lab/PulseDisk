use super::arena::{DiskArena, FileNode, NodeId};
use super::audit::AuditLogger;
use super::cleaner::{CleanPlan, CleanReport, CleanRule, SmartCleaner};
use super::duplicate::{DuplicateFinder, DuplicateGroup};
use super::safety::SafetyGuard;
use crossbeam_channel::{Receiver, Sender};
use jwalk::WalkDir;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

pub enum UiCommand {
    StartScan(PathBuf),
    CancelJob,
    PreviewClean(Vec<CleanRule>),
    ExecuteClean(CleanPlan),
    RecyclePaths(Vec<PathBuf>),
    FindDuplicates(Vec<(PathBuf, u64)>),
}

pub enum WorkerEvent {
    ScanProgress {
        files_scanned: u64,
        bytes_scanned: u64,
        current_path: String,
    },
    ScanCompleted(DiskArena),
    CleanPreviewReady(CleanPlan),
    CleanCompleted(CleanReport),
    DuplicatesReady(Vec<DuplicateGroup>),
    RecycleCompleted {
        recycled_count: u64,
        failed_count: u64,
        recycled_bytes: u64,
    },
    JobCancelled,
}

pub struct ScannerWorker;

impl ScannerWorker {
    pub fn spawn(
        rx_cmd: Receiver<UiCommand>,
        tx_event: Sender<WorkerEvent>,
        cancel_flag: Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let logger = AuditLogger::default_instance();

            while let Ok(cmd) = rx_cmd.recv() {
                match cmd {
                    UiCommand::StartScan(path) => {
                        cancel_flag.store(false, Ordering::SeqCst);
                        Self::run_scan(path, &tx_event, &cancel_flag);
                    }
                    UiCommand::CancelJob => {
                        cancel_flag.store(true, Ordering::SeqCst);
                        let _ = tx_event.send(WorkerEvent::JobCancelled);
                    }
                    UiCommand::PreviewClean(rules) => {
                        cancel_flag.store(false, Ordering::SeqCst);
                        let plan = SmartCleaner::compute_plan(&rules, &logger, &cancel_flag);
                        let _ = tx_event.send(WorkerEvent::CleanPreviewReady(plan));
                    }
                    UiCommand::ExecuteClean(plan) => {
                        cancel_flag.store(false, Ordering::SeqCst);
                        let report = SmartCleaner::execute_plan(&plan, &logger, &cancel_flag);
                        let _ = tx_event.send(WorkerEvent::CleanCompleted(report));
                    }
                    UiCommand::RecyclePaths(paths) => {
                        cancel_flag.store(false, Ordering::SeqCst);
                        let mut recycled_count = 0;
                        let mut failed_count = 0;
                        let mut recycled_bytes = 0;

                        for p in paths {
                            if cancel_flag.load(Ordering::Relaxed) {
                                break;
                            }
                            if !SafetyGuard::is_safe_to_delete(&p) {
                                failed_count += 1;
                                logger.log_action(
                                    "RECYCLE_BLOCKED",
                                    &p,
                                    0,
                                    "BLOCKED",
                                    Some("Path blocked by SafetyGuard"),
                                );
                                continue;
                            }

                            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);

                            match trash::delete(&p) {
                                Ok(_) => {
                                    recycled_count += 1;
                                    recycled_bytes += size;
                                    logger.log_action("RECYCLE", &p, size, "SUCCESS", None);
                                }
                                Err(err) => {
                                    failed_count += 1;
                                    logger.log_action(
                                        "RECYCLE_FAILED",
                                        &p,
                                        size,
                                        "ERROR",
                                        Some(&err.to_string()),
                                    );
                                }
                            }
                        }

                        let _ = tx_event.send(WorkerEvent::RecycleCompleted {
                            recycled_count,
                            failed_count,
                            recycled_bytes,
                        });
                    }
                    UiCommand::FindDuplicates(candidates) => {
                        cancel_flag.store(false, Ordering::SeqCst);
                        let duplicates =
                            DuplicateFinder::find_duplicates(candidates, &cancel_flag);
                        let _ = tx_event.send(WorkerEvent::DuplicatesReady(duplicates));
                    }
                }
            }
        })
    }

    fn run_scan(root_path: PathBuf, tx: &Sender<WorkerEvent>, cancel_flag: &Arc<AtomicBool>) {
        let mut arena = DiskArena::with_root_path(root_path.clone());
        let mut path_to_id: HashMap<PathBuf, NodeId> = HashMap::new();

        let mut files_scanned = 0;
        let mut bytes_scanned = 0;

        for entry_res in WalkDir::new(&root_path).skip_hidden(false) {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = tx.send(WorkerEvent::JobCancelled);
                return;
            }

            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue, // Skip inaccessible files gracefully
            };

            let path = entry.path();
            let is_dir = entry.file_type().is_dir();

            let is_reparse_point = entry
                .metadata()
                .map(|m| SafetyGuard::is_reparse_point(&m))
                .unwrap_or(false);

            // Parent ID lookup
            let parent_id = path.parent().and_then(|p| path_to_id.get(p).copied());

            let name = path
                .file_name()
                .unwrap_or_else(|| path.as_os_str())
                .to_string_lossy()
                .to_string()
                .into_boxed_str();

            let metadata = entry.metadata().ok();
            let size = if is_dir {
                0
            } else {
                metadata.as_ref().map(|m| m.len()).unwrap_or(0)
            };

            let modified_unix = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let node = FileNode {
                name,
                parent: parent_id,
                children: Vec::new(),
                size,
                file_count: if is_dir { 0 } else { 1 },
                modified_unix,
                is_dir,
                is_reparse_point,
            };

            let node_id = arena.add_node(node);
            path_to_id.insert(path.clone(), node_id);

            if arena.root.is_none() {
                arena.root = Some(node_id);
            }

            if let Some(pid) = parent_id {
                arena.nodes[pid.0].children.push(node_id);

                // Bubble up size and count
                let mut curr = Some(pid);
                while let Some(id) = curr {
                    let p_node = &mut arena.nodes[id.0];
                    p_node.size += size;
                    p_node.file_count += if is_dir { 0 } else { 1 };
                    curr = p_node.parent;
                }
            }

            files_scanned += 1;
            bytes_scanned += size;

            if files_scanned % 1500 == 0 {
                let _ = tx.send(WorkerEvent::ScanProgress {
                    files_scanned,
                    bytes_scanned,
                    current_path: path.to_string_lossy().to_string(),
                });
            }
        }

        let _ = tx.send(WorkerEvent::ScanCompleted(arena));
    }
}
