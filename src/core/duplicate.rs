use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct DuplicateFileItem {
    pub path: PathBuf,
    pub size: u64,
    pub modified_unix: i64,
    pub selected_for_delete: bool,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub hash_hex: String,
    pub file_size: u64,
    pub files: Vec<DuplicateFileItem>,
}

impl DuplicateGroup {
    pub fn wasted_bytes(&self) -> u64 {
        if self.files.len() > 1 {
            self.file_size * (self.files.len() as u64 - 1)
        } else {
            0
        }
    }

    pub fn selected_bytes(&self) -> u64 {
        let count = self.files.iter().filter(|f| f.selected_for_delete).count() as u64;
        count * self.file_size
    }

    /// Enforces enterprise safety rule: Keep at least one copy per group
    pub fn enforce_at_least_one_retained(&mut self) {
        let all_selected = self.files.iter().all(|f| f.selected_for_delete);
        if all_selected && !self.files.is_empty() {
            // Unselect the first one (or oldest)
            self.files[0].selected_for_delete = false;
        }
    }
}

pub struct DuplicateFinder;

impl DuplicateFinder {
    /// Stage 1: Filter files by size >= min_size, group by exact size.
    /// Stage 2: For collisions, compute partial BLAKE3 hash (first 4KB + last 4KB).
    /// Stage 3: For partial collisions, compute full BLAKE3 streaming hash.
    pub fn find_duplicates(
        candidates: Vec<(PathBuf, u64)>,
        cancel_flag: &Arc<AtomicBool>,
    ) -> Vec<DuplicateGroup> {
        // --- STAGE 1: Exact Size Grouping ---
        let mut size_groups: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for (path, size) in candidates {
            if cancel_flag.load(Ordering::Relaxed) {
                return Vec::new();
            }
            if size > 0 {
                size_groups.entry(size).or_default().push(path);
            }
        }

        // Retain only sizes with >= 2 files
        let stage1_candidates: Vec<(u64, Vec<PathBuf>)> = size_groups
            .into_iter()
            .filter(|(_, paths)| paths.len() >= 2)
            .collect();

        // --- STAGE 2: Partial BLAKE3 Hashing (First 4KB + Last 4KB) ---
        let mut partial_groups: HashMap<(u64, [u8; 32]), Vec<PathBuf>> = HashMap::new();

        for (size, paths) in stage1_candidates {
            if cancel_flag.load(Ordering::Relaxed) {
                return Vec::new();
            }

            for path in paths {
                if let Ok(p_hash) = Self::compute_partial_hash(&path, size) {
                    partial_groups
                        .entry((size, *p_hash.as_bytes()))
                        .or_default()
                        .push(path);
                }
            }
        }

        // Retain only partial collisions with >= 2 files
        let stage2_candidates: Vec<(u64, Vec<PathBuf>)> = partial_groups
            .into_iter()
            .filter(|(_, paths)| paths.len() >= 2)
            .map(|((size, _), paths)| (size, paths))
            .collect();

        // --- STAGE 3: Full BLAKE3 Streaming Hash ---
        let mut full_groups: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();

        for (size, paths) in stage2_candidates {
            if cancel_flag.load(Ordering::Relaxed) {
                return Vec::new();
            }

            for path in paths {
                if let Ok(full_hash) = Self::compute_full_hash(&path, cancel_flag) {
                    let hex = full_hash.to_hex().to_string();
                    full_groups.entry((size, hex)).or_default().push(path);
                }
            }
        }

        // Finalize confirmed duplicate groups (>= 2 files with identical full hash)
        let mut result = Vec::new();

        for ((size, hash_hex), paths) in full_groups {
            if paths.len() >= 2 {
                let file_items: Vec<DuplicateFileItem> = paths
                    .into_iter()
                    .map(|p| {
                        let modified_unix = std::fs::metadata(&p)
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);

                        DuplicateFileItem {
                            path: p,
                            size,
                            modified_unix,
                            selected_for_delete: false,
                        }
                    })
                    .collect();

                result.push(DuplicateGroup {
                    hash_hex,
                    file_size: size,
                    files: file_items,
                });
            }
        }

        // Sort groups by total reclaimable wasted space descending
        result.sort_by(|a, b| b.wasted_bytes().cmp(&a.wasted_bytes()));
        result
    }

    /// Computes partial hash: First 4096 bytes + Last 4096 bytes
    fn compute_partial_hash(path: &Path, size: u64) -> std::io::Result<blake3::Hash> {
        let mut file = File::open(path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = [0u8; 4096];

        if size <= 8192 {
            let mut small_buf = Vec::with_capacity(size as usize);
            file.read_to_end(&mut small_buf)?;
            hasher.update(&small_buf);
        } else {
            // Read first 4KB
            file.read_exact(&mut buf)?;
            hasher.update(&buf);

            // Seek to last 4KB
            file.seek(SeekFrom::Start(size - 4096))?;
            file.read_exact(&mut buf)?;
            hasher.update(&buf);
        }

        Ok(hasher.finalize())
    }

    /// Computes full streaming BLAKE3 hash in 64KB chunks
    fn compute_full_hash(
        path: &Path,
        cancel_flag: &AtomicBool,
    ) -> std::io::Result<blake3::Hash> {
        let mut file = File::open(path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buffer = [0u8; 65536];

        loop {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Hash computation cancelled",
                ));
            }

            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }

        Ok(hasher.finalize())
    }

    /// Smart selection: Select all duplicates except the oldest one in each group
    pub fn select_all_except_oldest(groups: &mut [DuplicateGroup]) {
        for group in groups.iter_mut() {
            if group.files.len() <= 1 {
                continue;
            }
            // Find index of oldest file (smallest modified_unix)
            let mut oldest_idx = 0;
            let mut oldest_time = group.files[0].modified_unix;

            for (idx, file) in group.files.iter().enumerate().skip(1) {
                if file.modified_unix < oldest_time {
                    oldest_time = file.modified_unix;
                    oldest_idx = idx;
                }
            }

            for (idx, file) in group.files.iter_mut().enumerate() {
                file.selected_for_delete = idx != oldest_idx;
            }
            group.enforce_at_least_one_retained();
        }
    }

    /// Smart selection: Select all duplicates except the newest one in each group
    pub fn select_all_except_newest(groups: &mut [DuplicateGroup]) {
        for group in groups.iter_mut() {
            if group.files.len() <= 1 {
                continue;
            }
            // Find index of newest file (largest modified_unix)
            let mut newest_idx = 0;
            let mut newest_time = group.files[0].modified_unix;

            for (idx, file) in group.files.iter().enumerate().skip(1) {
                if file.modified_unix > newest_time {
                    newest_time = file.modified_unix;
                    newest_idx = idx;
                }
            }

            for (idx, file) in group.files.iter_mut().enumerate() {
                file.selected_for_delete = idx != newest_idx;
            }
            group.enforce_at_least_one_retained();
        }
    }

    /// Deselect all files in all duplicate groups
    pub fn deselect_all(groups: &mut [DuplicateGroup]) {
        for group in groups.iter_mut() {
            for file in group.files.iter_mut() {
                file.selected_for_delete = false;
            }
        }
    }
}
