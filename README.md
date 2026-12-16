# PulseDisk ⚡

> Production-grade, blazingly fast, enterprise-safe Windows disk analyzer & system cleaner written in 100% native Pure Rust with Immediate-Mode GPU GUI (`eframe`/`egui`).

Inspired by **WinDirStat**, **WizTree**, and **Czkawka**, PulseDisk delivers sub-second navigation across millions of files without fighting the Rust borrow checker or blocking the UI thread.

---

## 🌟 Key Architecture & Safety Highlights

### 1. Borrow-Checker-Proof Arena Flat Tree (`DiskArena`)
- **Zero Lifetime Fights & Zero Allocation Thrashing**: Rather than nested `Rc<RefCell<...>>` or `Arc<Mutex<Node>>`, the entire directory tree is stored in a contiguous, cache-localized flat vector indexed by `NodeId(pub usize)`.
- **Instant Size Bubbling**: Directory sizes and file counts bubble up through parent indices with zero recursion overhead.

### 2. Enterprise Safety Guardrails (`SafetyGuard`)
- **Immutable System Blocklist**: Strictly forbids deletion of root drives (`C:\`), `C:\Windows`, `C:\Program Files`, `C:\ProgramData`, user profile roots (`C:\Users\<username>`), `$Recycle.Bin`, `System Volume Information`, and critical OS files (`pagefile.sys`, `hiberfil.sys`, `swapfile.sys`, `bootmgr`).
- **NTFS Junction & Symlink Immunity**: Explicitly validates Windows `FILE_ATTRIBUTE_REPARSE_POINT` (`0x0400`) to guarantee symlink targets are never recursively traversed or purged.
- **Windows Recycle Bin by Default**: All file removals utilize the Windows Shell File Operation (`IFileOperation`) via the safe `trash` crate.
- **Mandatory Dry-Run Preview**: Automatic cleaners require preview calculation and an explicit modal confirmation before moving files to the Recycle Bin.
- **Resilient File Lock Handling**: File access denied and sharing violations are trapped gracefully without halting batch jobs.
- **Full Audit Logging**: Every operation is recorded to `logs/pulsedisk-YYYY-MM-DD.log` with timestamp, status, size, and target path.

### 3. Non-Blocking Lock-Free Background Workers
- The GUI thread runs at a silky smooth 60+ FPS without ever waiting on disk I/O.
- Communication between UI and Background Workers is conducted over high-throughput `crossbeam-channel` queues (`UiCommand` and `WorkerEvent`), with atomic cancellation (`Arc<AtomicBool>`).

---

## 🖥️ Feature Tour

### 1. Top Command Bar
- **Drive Capacity Visualization**: Automatic logical drive enumeration (`C:\`, `D:\`, etc.) with live Win32 `GetDiskFreeSpaceExW` metrics, storage consumption bars, and custom folder targeting.
- **Real-Time Telemetry**: Real-time counter of scanned items, throughput, and active worker state.

### 2. Space Analyzer (Split View)
- **Virtualized Tree Table (`egui_extras::TableBuilder`)**: Rows virtualized for instant scrolling across deep directories. Displays Name, Size (`humansize`), % of Parent inline progress bar, File Count, and Last Modified date.
- **Interactive Squarified Treemap (`egui::Painter`)**:
  - Implements the Bruls-Huizing-van Wijk squarification algorithm for optimal aspect ratio tiles.
  - Extension color-coding: Executables (Violet), Archives (Amber), Media (Cyan), Code & Docs (Emerald), Caches & Dumps (Rose), System (Red).
  - Hover tooltips with byte size and parent ratios.
  - Click-to-drill-down zoom with interactive breadcrumb navigation.
- **Context Actions**: Right-click any file or directory to *Open in Explorer*, *Copy Path*, or *Move to Recycle Bin*.

### 3. Smart Cache Cleaner (`rules.json`)
- **JSON Rule Engine**: Extensible rule definitions supporting Windows environment variables (`%TEMP%`, `%LOCALAPPDATA%`, `%APPDATA%`, `%USERPROFILE%`, `%WINDIR%`).
- **Pre-configured Cleaners**: Windows Temp, NuGet Package Cache, VS Code Caches, Python Pip Cache, NPM Cache, Windows Crash Dumps, Chrome/Edge Web Caches, Cargo Caches.
- **Process Warning Detection**: Automatically queries Win32 `CreateToolhelp32Snapshot` to warn if applications (e.g., `Code.exe`, `chrome.exe`, `dotnet.exe`) are active before cleaning.
- **Age Filtering**: Skips temporary files modified within the last 24 hours (configurable).

### 4. Duplicate & Large Files Engine
- **Top 200 Largest Files**: Instant milliseconds-fast query straight from `DiskArena`.
- **3-Stage BLAKE3 Duplicate Finder**:
  1. *Stage 1*: Exact byte size grouping (`>= 1 MB`). Discards singletons with zero hash calculations.
  2. *Stage 2*: Partial BLAKE3 hash (first 4 KB + last 4 KB).
  3. *Stage 3*: Full streaming BLAKE3 hash (64 KB chunks).
- **Smart Retention Rules**: Guarantees that at least one file copy is retained per duplicate group. Includes single-click shortcuts: "Keep Oldest (Select Newer)" and "Keep Newest (Select Older)".

---

## 📦 Building & Running

### Prerequisites
- Windows 10 / 11 / Server (`x86_64-pc-windows-msvc`)
- Rust toolchain (stable)

### Compile Development
```powershell
cargo run
```

### Compile Enterprise Optimized Release
```powershell
cargo build --release
```
*In release mode, `lto = "thin"`, `codegen-units = 1`, and `windows_subsystem = "windows"` ensure a stripped, lightning-fast binary with no flashing console window.*

---

## 📄 License
Strictly **MIT / Apache-2.0** compatible. Zero GPL/LGPL/AGPL dependencies.
