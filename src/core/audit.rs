use chrono::Local;
use std::fs::{create_dir_all, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct AuditLogger {
    log_dir: PathBuf,
    lock: Mutex<()>,
}

impl AuditLogger {
    pub fn new<P: AsRef<Path>>(log_dir: P) -> Self {
        let path = log_dir.as_ref().to_path_buf();
        let _ = create_dir_all(&path);
        Self {
            log_dir: path,
            lock: Mutex::new(()),
        }
    }

    pub fn default_instance() -> Self {
        Self::new("logs")
    }

    /// Logs an audit entry:
    /// Timestamp | Action (e.g. RECYCLE, DRY_RUN, DELETE_FAILED) | Size Bytes | Status (SUCCESS/ERROR) | Path | Details
    pub fn log_action(
        &self,
        action: &str,
        path: &Path,
        bytes: u64,
        status: &str,
        details: Option<&str>,
    ) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());

        let now = Local::now();
        let date_str = now.format("%Y-%m-%d").to_string();
        let file_name = format!("pulsedisk-{}.log", date_str);
        let log_file_path = self.log_dir.join(file_name);

        let time_str = now.format("%Y-%m-%d %H:%M:%S%.3f").to_string();
        let extra = details.unwrap_or("-");

        let log_entry = format!(
            "[{time_str}] [{action}] [{status}] bytes={bytes} path=\"{}\" details=\"{extra}\"\n",
            path.to_string_lossy()
        );

        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file_path)
        {
            let _ = file.write_all(log_entry.as_bytes());
        }
    }
}
