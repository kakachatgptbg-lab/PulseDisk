param (
    [string]$TargetDir = "dist\PulseDisk-Windows-x64",
    [string]$ZipOutput = "dist\PulseDisk-v1.0.0-Windows-x64.zip"
)

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host "   PulseDisk Standalone Package Generator" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan
Write-Host ""

$exeSource = "target\release\pulsedisk.exe"
if (-not (Test-Path $exeSource)) {
    Write-Host "[*] Release binary not found. Attempting cargo build --release..." -ForegroundColor Yellow
    $env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] Build failed. Please ensure Rust and MSVC C++ Build Tools are installed." -ForegroundColor Red
        exit 1
    }
}

Write-Host "[*] Assembling distribution bundle in: $TargetDir" -ForegroundColor Green
New-Item -ItemType Directory -Path $TargetDir -Force | Out-Null

Copy-Item $exeSource -Destination "$TargetDir\PulseDisk.exe" -Force
Copy-Item "rules.json" -Destination "$TargetDir\rules.json" -Force
Copy-Item "README.md" -Destination "$TargetDir\README.txt" -Force

Write-Host "[*] Creating distributable ZIP archive: $ZipOutput" -ForegroundColor Green
if (Test-Path $ZipOutput) { Remove-Item $ZipOutput -Force }
Compress-Archive -Path "$TargetDir\*" -DestinationPath $ZipOutput -Force

Write-Host ""
Write-Host "========================================================" -ForegroundColor Green
Write-Host " [SUCCESS] Distributable Package Ready!" -ForegroundColor Green
Write-Host " Folder:  $TargetDir"
Write-Host " Archive: $ZipOutput"
Write-Host ""
Write-Host " Non-technical users can unzip this file and run PulseDisk.exe directly."
Write-Host " No Rust, Python, or runtime dependencies required!"
Write-Host "========================================================" -ForegroundColor Green
