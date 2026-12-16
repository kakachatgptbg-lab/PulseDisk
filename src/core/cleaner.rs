use super::audit::AuditLogger;
use super::safety::SafetyGuard;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::File;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanRule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub target_paths: Vec<String>,
    pub min_age_hours: Option<u64>,
    pub process_warnings: Vec<String>,
    pub default_enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CleanPlanItem {
    pub rule_id: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub modified_unix: i64,
}

#[derive(Debug, Clone, Default)]
pub struct CleanPlan {
    pub items: Vec<CleanPlanItem>,
    pub total_reclaimable_bytes: u64,
    pub total_file_count: u64,
    pub skipped_locked_count: u64,
    pub active_process_warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CleanReport {
    pub recycled_bytes: u64,
    pub recycled_count: u64,
    pub failed_count: u64,
    pub errors: Vec<String>,
}

pub struct SmartCleaner;

impl SmartCleaner {
    /// Load rules from rules.json or return hardcoded default enterprise ruleset
    pub fn load_rules<P: AsRef<Path>>(rules_path: P) -> Vec<CleanRule> {
        if let Ok(file) = File::open(&rules_path) {
            if let Ok(rules) = serde_json::from_reader(file) {
                return rules;
            }
        }
        Self::default_rules()
    }

    pub fn default_rules() -> Vec<CleanRule> {
        vec![
            CleanRule {
                id: "win_temp".into(),
                name: "Windows Temp Files".into(),
                description: "Temporary user and system runtime files older than 24 hours.".into(),
                category: "System".into(),
                target_paths: vec!["%TEMP%".into(), "%WINDIR%\\Temp".into()],
                min_age_hours: Some(24),
                process_warnings: vec![],
                default_enabled: true,
            },
            CleanRule {
                id: "vscode_cache".into(),
                name: "Visual Studio Code Caches".into(),
                description: "V8 compile caches, GPU cache, and extension workspace logs.".into(),
                category: "DevTools".into(),
                target_paths: vec![
                    "%APPDATA%\\Code\\Cache".into(),
                    "%APPDATA%\\Code\\CachedData".into(),
                    "%APPDATA%\\Code\\GPUCache".into(),
                    "%APPDATA%\\Code\\logs".into(),
                ],
                min_age_hours: Some(12),
                process_warnings: vec!["Code.exe".into()],
                default_enabled: true,
            },
            CleanRule {
                id: "pip_cache".into(),
                name: "Python Pip Cache".into(),
                description: "Downloaded wheels and tarballs stored by pip.".into(),
                category: "DevTools".into(),
                target_paths: vec!["%LOCALAPPDATA%\\pip\\cache".into()],
                min_age_hours: Some(48),
                process_warnings: vec!["python.exe".into()],
                default_enabled: true,
            },
            CleanRule {
                id: "npm_cache".into(),
                name: "NPM Cache".into(),
                description: "Cached tarballs and registry metadata stored by npm.".into(),
                category: "DevTools".into(),
                target_paths: vec!["%APPDATA%\\npm-cache\\_cacache".into()],
                min_age_hours: Some(48),
                process_warnings: vec!["node.exe".into()],
                default_enabled: true,
            },
            CleanRule {
                id: "crash_dumps".into(),
                name: "Windows User Crash Dumps".into(),
                description: "Application crash minidumps and crash report archives.".into(),
                category: "System".into(),
                target_paths: vec![
                    "%LOCALAPPDATA%\\CrashDumps".into(),
                    "%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\ReportArchive".into(),
                ],
                min_age_hours: Some(24),
                process_warnings: vec![],
                default_enabled: true,
            },
        ]
    }

    /// Replaces Windows environment variables like `%TEMP%` or `%LOCALAPPDATA%`
    pub fn expand_env_path(path_str: &str) -> PathBuf {
        let mut result = path_str.to_string();
        let common_vars = [
            "TEMP",
            "TMP",
            "LOCALAPPDATA",
            "APPDATA",
            "USERPROFILE",
            "WINDIR",
            "SYSTEMROOT",
            "PROGRAMDATA",
        ];

        for var in common_vars {
            let pattern = format!("%{}%", var);
            if result.to_uppercase().contains(&pattern) {
                if let Ok(val) = std::env::var(var) {
                    // Case-insensitive replace for %VAR%
                    let lower_pat = pattern.to_lowercase();
                    let lower_res = result.to_lowercase();
                    if let Some(pos) = lower_res.find(&lower_pat) {
                        result.replace_range(pos..pos + pattern.len(), &val);
                    }
                }
            }
        }

        PathBuf::from(result)
    }

    /// Check if any specified process names (e.g. "Code.exe", "chrome.exe") are currently running
    pub fn find_running_processes(warnings: &[String]) -> Vec<String> {
        if warnings.is_empty() {
            return Vec::new();
        }

        let warning_set: HashSet<String> = warnings.iter().map(|w| w.to_lowercase()).collect();
        let mut detected = Vec::new();

        #[repr(C)]
        struct PROCESSENTRY32W {
            dw_size: u32,
            cnt_usage: u32,
            th32_process_id: u32,
            th32_default_heap_id: usize,
            th32_module_id: u32,
            cnt_threads: u32,
            th32_parent_process_id: u32,
            pc_pri_class_base: i32,
            dw_flags: u32,
            sz_exe_file: [u16; 260],
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> *mut std::ffi::c_void;
            fn Process32FirstW(hSnapshot: *mut std::ffi::c_void, lppe: *mut PROCESSENTRY32W) -> i32;
            fn Process32NextW(hSnapshot: *mut std::ffi::c_void, lppe: *mut PROCESSENTRY32W) -> i32;
            fn CloseHandle(hObject: *mut std::ffi::c_void) -> i32;
        }

        const TH32CS_SNAPPROCESS: u32 = 0x00000002;
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };

        if snapshot as usize == usize::MAX || snapshot.is_null() {
            return detected;
        }

        let mut entry = PROCESSENTRY32W {
            dw_size: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
            loop {
                let null_pos = entry
                    .sz_exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.sz_exe_file.len());
                let exe_os = OsString::from_wide(&entry.sz_exe_file[..null_pos]);
                let exe_name = exe_os.to_string_lossy().to_lowercase();

                if warning_set.contains(&exe_name) && !detected.contains(&exe_name) {
                    detected.push(exe_name);
                }

                if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                    break;
                }
            }
        }

        unsafe {
            CloseHandle(snapshot);
        }

        detected
    }

    /// Computes a dry-run preview plan for the specified rules
    pub fn compute_plan(
        rules: &[CleanRule],
        logger: &AuditLogger,
        cancel_flag: &Arc<AtomicBool>,
    ) -> CleanPlan {
        let mut plan = CleanPlan::default();
        let mut process_warnings = HashSet::new();
        let now = SystemTime::now();

        for rule in rules {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }

            // Check running processes for this rule
            let active = Self::find_running_processes(&rule.process_warnings);
            for p in active {
                process_warnings.insert(p);
            }

            let min_age = rule
                .min_age_hours
                .map(|h| Duration::from_secs(h * 3600));

            for raw_target in &rule.target_paths {
                if cancel_flag.load(Ordering::Relaxed) {
                    break;
                }

                let target_path = Self::expand_env_path(raw_target);
                if !target_path.exists() {
                    continue;
                }

                // Walk target directory
                for entry_res in jwalk::WalkDir::new(&target_path).skip_hidden(false) {
                    if cancel_flag.load(Ordering::Relaxed) {
                        break;
                    }

                    let entry = match entry_res {
                        Ok(e) => e,
                        Err(_) => {
                            plan.skipped_locked_count += 1;
                            continue;
                        }
                    };

                    let path = entry.path();

                    // Never delete target root folder itself
                    if path == target_path {
                        continue;
                    }

                    // Check enterprise safety guardrail
                    if !SafetyGuard::is_safe_to_delete(&path) {
                        continue;
                    }

                    let meta = match entry.metadata() {
                        Ok(m) => m,
                        Err(_) => {
                            plan.skipped_locked_count += 1;
                            continue;
                        }
                    };

                    // Skip reparse points (symlinks/junctions)
                    if SafetyGuard::is_reparse_point(&meta) {
                        continue;
                    }

                    // Filter by age if specified
                    if let Some(req_age) = min_age {
                        if let Ok(modified) = meta.modified() {
                            if let Ok(elapsed) = now.duration_since(modified) {
                                if elapsed < req_age {
                                    continue; // File is still active / too young
                                }
                            }
                        }
                    }

                    let is_dir = meta.is_dir();
                    let size = if is_dir { 0 } else { meta.len() };
                    let modified_unix = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);

                    plan.items.push(CleanPlanItem {
                        rule_id: rule.id.clone(),
                        path,
                        size,
                        is_dir,
                        modified_unix,
                    });

                    if !is_dir {
                        plan.total_reclaimable_bytes += size;
                        plan.total_file_count += 1;
                    }
                }
            }
        }

        plan.active_process_warnings = process_warnings.into_iter().collect();

        logger.log_action(
            "DRY_RUN",
            Path::new("SmartCleaner"),
            plan.total_reclaimable_bytes,
            "SUCCESS",
            Some(&format!(
                "Items: {}, Warnings: {:?}",
                plan.items.len(),
                plan.active_process_warnings
            )),
        );

        plan
    }

    /// Executes cleanup plan: Safely moves items to the Windows Recycle Bin via `trash`
    pub fn execute_plan(
        plan: &CleanPlan,
        logger: &AuditLogger,
        cancel_flag: &Arc<AtomicBool>,
    ) -> CleanReport {
        let mut report = CleanReport::default();

        // Sort items depth-first: files first, then directories
        let mut sorted_items = plan.items.clone();
        sorted_items.sort_by(|a, b| b.path.components().count().cmp(&a.path.components().count()));

        for item in sorted_items {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }

            if !item.path.exists() {
                continue;
            }

            // Enterprise guardrail final validation
            if !SafetyGuard::is_safe_to_delete(&item.path) {
                logger.log_action(
                    "BLOCKLIST_INTERCEPT",
                    &item.path,
                    item.size,
                    "BLOCKED",
                    Some("Path intercepted by SafetyGuard"),
                );
                continue;
            }

            // Execute recycle using `trash`
            match trash::delete(&item.path) {
                Ok(_) => {
                    report.recycled_bytes += item.size;
                    report.recycled_count += 1;
                    logger.log_action("RECYCLE", &item.path, item.size, "SUCCESS", None);
                }
                Err(err) => {
                    report.failed_count += 1;
                    let err_msg = format!("Failed to recycle {}: {}", item.path.display(), err);
                    report.errors.push(err_msg.clone());
                    logger.log_action(
                        "RECYCLE_FAILED",
                        &item.path,
                        item.size,
                        "ERROR",
                        Some(&err.to_string()),
                    );
                }
            }
        }

        report
    }
}
