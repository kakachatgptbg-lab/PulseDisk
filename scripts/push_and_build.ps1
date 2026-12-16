param (
    [string]$Token = $env:GITHUB_TOKEN,
    [string]$Username = "kakachatgptbg-lab",
    [string]$RepoName = "PulseDisk"
)

Write-Host "========================================================" -ForegroundColor Cyan
Write-Host "   PulseDisk GitHub Push & CI Trigger" -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan
Write-Host ""

if ([string]::IsNullOrWhiteSpace($Token)) {
    Write-Host "[ERROR] GITHUB_TOKEN is not set. Please pass -Token or set `$env:GITHUB_TOKEN." -ForegroundColor Red
    exit 1
}

$remoteUrl = "https://x-access-token:$Token@github.com/$Username/$RepoName.git"

Write-Host "[*] Checking if remote repository exists..." -ForegroundColor Yellow
$headers = @{
    "Authorization" = "Bearer $Token"
    "User-Agent" = "PowerShell"
    "Accept" = "application/vnd.github+json"
}

try {
    $repo = Invoke-RestMethod -Uri "https://api.github.com/repos/$Username/$RepoName" -Headers $headers -UseBasicParsing
    Write-Host "[OK] Found repository: $($repo.html_url)" -ForegroundColor Green
} catch {
    Write-Host "[!] Repository https://github.com/$Username/$RepoName not found yet." -ForegroundColor Red
    exit 1
}

Write-Host "[*] Pushing code to GitHub..." -ForegroundColor Yellow
git branch -M main
git push -u $remoteUrl main --force

if ($LASTEXITCODE -eq 0) {
    Write-Host ""
    Write-Host "========================================================" -ForegroundColor Green
    Write-Host " [SUCCESS] Code pushed to GitHub successfully!" -ForegroundColor Green
    Write-Host " GitHub Actions is now compiling PulseDisk.exe automatically!" -ForegroundColor Green
    Write-Host ""
    Write-Host " Track build progress here:"
    Write-Host " https://github.com/$Username/$RepoName/actions" -ForegroundColor Cyan
    Write-Host ""
    Write-Host " Download PulseDisk.exe here once build completes:"
    Write-Host " https://github.com/$Username/$RepoName/releases" -ForegroundColor Cyan
    Write-Host "========================================================" -ForegroundColor Green
} else {
    Write-Host "[ERROR] Git push failed." -ForegroundColor Red
}
