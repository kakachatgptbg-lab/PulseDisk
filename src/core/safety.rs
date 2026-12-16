use std::os::windows::fs::MetadataExt;
use std::path::Path;

pub struct SafetyGuard;

impl SafetyGuard {
    /// Explicitly checks Windows `FILE_ATTRIBUTE_REPARSE_POINT` 
    /// to avoid traversing into or deleting junction/symlink targets.
    pub fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
        metadata.file_attributes() & 0x0400 != 0
    }

    /// Centralized safety blocklist validator for enterprise environments.
    pub fn is_safe_to_delete(path: &Path) -> bool {
        let Ok(canonical) = path.canonicalize() else {
            // Unresolvable paths are blocked by default for safety.
            return false;
        };

        let path_str = canonical.to_string_lossy().to_lowercase();
        let normalized = path_str.replace(r"\\?\", "");

        let blocklist = [
            r"c:\windows",
            r"c:\program files",
            r"c:\program files (x86)",
            r"c:\programdata",
            r"$recycle.bin",
            r"system volume information",
            r"pagefile.sys",
            r"hiberfil.sys",
            r"swapfile.sys",
            r"bootmgr",
        ];

        // Protect root drives (e.g., "c:\")
        if normalized.len() <= 3 {
            return false;
        }

        for blocked in blocklist {
            if normalized == blocked || normalized.starts_with(&format!(r"{}\", blocked)) {
                return false;
            }
        }

        // Protect user profile roots (e.g., C:\Users\<username>)
        if normalized.starts_with(r"c:\users\") {
            let parts: Vec<&str> = normalized.split('\\').collect();
            if parts.len() <= 3 {
                return false;
            }
        }

        true
    }
}
