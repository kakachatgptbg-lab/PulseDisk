use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub root: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub available_bytes: u64,
}

impl DriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn usage_percentage(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64) as f32
        }
    }

    pub fn list_drives() -> Vec<DriveInfo> {
        let mut drives = Vec::new();

        #[link(name = "kernel32")]
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDiskFreeSpaceExW(
                lpDirectoryName: *const u16,
                lpFreeBytesAvailableToCaller: *mut u64,
                lpTotalNumberOfBytes: *mut u64,
                lpTotalNumberOfFreeBytes: *mut u64,
            ) -> i32;
        }

        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 {
            // Fallback for default drive C:\
            return vec![DriveInfo {
                root: "C:\\".to_string(),
                total_bytes: 1,
                free_bytes: 0,
                available_bytes: 0,
            }];
        }

        for i in 0..26 {
            if (mask & (1 << i)) != 0 {
                let drive_letter = (b'A' + i as u8) as char;
                let root_path = format!("{}:\\", drive_letter);
                let wide: Vec<u16> = OsStr::new(&root_path)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();

                let mut free_caller: u64 = 0;
                let mut total: u64 = 0;
                let mut free_total: u64 = 0;

                let success = unsafe {
                    GetDiskFreeSpaceExW(
                        wide.as_ptr(),
                        &mut free_caller,
                        &mut total,
                        &mut free_total,
                    )
                };

                if success != 0 && total > 0 {
                    drives.push(DriveInfo {
                        root: root_path,
                        total_bytes: total,
                        free_bytes: free_total,
                        available_bytes: free_caller,
                    });
                }
            }
        }

        if drives.is_empty() {
            drives.push(DriveInfo {
                root: "C:\\".to_string(),
                total_bytes: 1,
                free_bytes: 0,
                available_bytes: 0,
            });
        }

        drives
    }
}
