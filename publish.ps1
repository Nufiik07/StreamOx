<#
.SYNOPSIS
    1-Click Safe GitHub Sync & Automated Release Script for StreamOx.

.DESCRIPTION
    1. Verifies .gitignore blocks local secrets, user configs, recordings & target/.
    2. Runs `cargo test --workspace` (unless -SkipTests is passed).
    3. Stages changes and scans staged files & diffs to ABORT immediately if any stream keys,
       OAuth tokens, API keys, or personal paths are detected.
    4. Commits cleanly (honoring local GPG/SSH signing if configured) and pushes to `origin main`.
    5. Generates a local `release-proof.sha256` manifest ready for free OpenTimestamps stamping
       at https://opentimestamps.org as extra cryptographic authorship proof.
    6. If `-Release "vX.Y.Z"` is provided, creates an annotated git tag and pushes it so GitHub
       Actions builds and publishes `StreamOx-Windows-x64.zip` + `SHA256SUMS.txt` automatically.

.EXAMPLE
    .\publish.ps1 "Polish Studio Mode and Pets 2.0"

.EXAMPLE
    .\publish.ps1 "Release v1.3.0" -Release "v1.3.0"

.EXAMPLE
    .\publish.ps1 "Dry run check" -DryRun
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Message,

    [Parameter(Mandatory = $false)]
    [string]$Release = "",

    [switch]$SkipTests,

    [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $RepoRoot

function Fail([string]$Text) {
    Write-Host ""
    Write-Host "[ABORT] $Text" -ForegroundColor Red
    exit 1
}

function Step([string]$Text) {
    Write-Host "==> $Text" -ForegroundColor Cyan
}

# 0. Validate optional release tag format early (supports stable v1.5.0 and beta v1.5.0-beta.1)
if (-not [string]::IsNullOrWhiteSpace($Release)) {
    if ($Release -notmatch '^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
        Fail "Invalid -Release tag '$Release'. Expected semantic version like 'v1.5.0-beta.1' or 'v1.5.0'."
    }
}

# 1. Verify .gitignore strictly protects local secrets and heavy directories
Step "Verifying .gitignore secret protection rules..."
if (-not (Test-Path ".gitignore")) {
    Fail ".gitignore is missing!"
}
$gi = Get-Content ".gitignore" -Raw
$requiredRules = @(
    "config.toml",
    "scene.json",
    "bot.toml",
    "soundboard.toml",
    "points.json",
    "pet_state.toml",
    "target/",
    "clips/",
    "recordings/",
    "packs/"
)
foreach ($rule in $requiredRules) {
    if ($gi -notmatch [regex]::Escape($rule)) {
        Fail ".gitignore is missing required exclusion rule: $rule"
    }
}

# 2. Run full Rust workspace test suite (unless -SkipTests)
if (-not $SkipTests) {
    Step "Running cargo test --workspace..."
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) {
        $env:PATH = "$cargoBin;$env:PATH"
    }
    & cargo test --workspace
    if ($LASTEXITCODE -ne 0) {
        Fail "cargo test --workspace failed! Push aborted."
    }
} else {
    Write-Host "[WARN] Skipping unit tests (-SkipTests)." -ForegroundColor Yellow
}

# 3. Stage changes and run strict secret / forbidden-file scanner
Step "Staging changes and scanning for secrets or forbidden files..."
& git add -A
if ($LASTEXITCODE -ne 0) {
    Fail "git add -A failed."
}

$stagedFiles = & git diff --cached --name-only
if (-not $stagedFiles) {
    if ([string]::IsNullOrWhiteSpace($Release)) {
        Write-Host "Nothing new to commit — working tree is already clean." -ForegroundColor Green
        exit 0
    }
}

$forbiddenFilePattern = '(^|/)(config\.toml|scene\.json|scenes_.*\.json|bot\.toml|automod\.toml|commands\.toml|timers\.toml|quotes\.toml|loyalty\.json|soundboard\.toml|points\.json|pet_state\.toml|streak\.toml|producer\.toml|alerts\.json|portable\.txt|\.env)$|^(target|clips|recordings|packs)/'
foreach ($f in $stagedFiles) {
    if ($f -match $forbiddenFilePattern) {
        & git reset | Out-Null
        Fail "Forbidden local/secret file staged: '$f'. Unstaged everything and aborted!"
    }
}

# Scan added lines in staged diff (excluding publish.ps1 itself so regex literals don't self-trigger)
$diffLines = & git diff --cached --unified=0 -- . ":!publish.ps1"
$secretPatterns = @(
    'live_[0-9]{5,}_[A-Za-z0-9]{10,}',
    'oauth:[A-Za-z0-9]{15,}',
    'ghp_[A-Za-z0-9]{20,}',
    'gho_[A-Za-z0-9]{20,}',
    'sk_live_[A-Za-z0-9]{16,}',
    'AIza[0-9A-Za-z\-_]{30,}',
    'C:\\Users\\[^\\\s]+\\'
)
foreach ($line in $diffLines) {
    if ($line.StartsWith("+") -and -not $line.StartsWith("+++")) {
        foreach ($pat in $secretPatterns) {
            if ($line -match $pat) {
                & git reset | Out-Null
                Fail "Potential secret or personal path matched pattern '$pat' in staged diff! Unstaged everything and aborted."
            }
        }
    }
}
Write-Host "    Secret & file guard PASSED ($($stagedFiles.Count) staged file(s))." -ForegroundColor Green

if ($DryRun) {
    Step "DryRun complete — unstaging without committing or pushing."
    & git reset | Out-Null
    Write-Host "DryRun succeeded cleanly." -ForegroundColor Green
    exit 0
}

# 4. Commit cleanly (honors GPG/SSH commit.gpgsign automatically if configured)
if ($stagedFiles) {
    Step "Committing changes..."
    & git commit -m $Message
    if ($LASTEXITCODE -ne 0) {
        Fail "git commit failed."
    }
}

# 5. Generate local cryptographic authorship hash manifest (OpenTimestamps ready)
Step "Generating release-proof.sha256 authorship manifest..."
$commitHash = (& git rev-parse HEAD).Trim()
$utcNow = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
$tracked = & git ls-files
$proofLines = New-Object System.Collections.Generic.List[string]
$proofLines.Add("# StreamOx Cryptographic Authorship Proof Manifest")
$proofLines.Add("# Copyright (c) 2026 StreamOx Studio (Nufiiik) — AGPL-3.0-only")
$proofLines.Add("# Commit: $commitHash")
$proofLines.Add("# Generated UTC: $utcNow")
if (-not [string]::IsNullOrWhiteSpace($Release)) {
    $proofLines.Add("# Release Tag: $Release")
}
$proofLines.Add("")
foreach ($tf in $tracked) {
    if (Test-Path $tf) {
        $h = (Get-FileHash -Path $tf -Algorithm SHA256).Hash.ToLower()
        $proofLines.Add("$h  $tf")
    }
}
$utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllLines((Join-Path $RepoRoot "release-proof.sha256"), $proofLines, $utf8NoBom)
Write-Host "    Wrote release-proof.sha256 (stamp free at https://opentimestamps.org)." -ForegroundColor Green

# 6. Push main branch to GitHub
Step "Pushing main to origin..."
& git push -u origin main
if ($LASTEXITCODE -ne 0) {
    Fail "git push -u origin main failed."
}

# 7. Optional versioned Release tag (triggers GitHub Actions release.yml)
if (-not [string]::IsNullOrWhiteSpace($Release)) {
    Step "Creating & pushing annotated tag $Release..."
    & git tag -a $Release -m "StreamOx $Release — $Message"
    if ($LASTEXITCODE -ne 0) {
        Fail "git tag $Release failed (tag may already exist)."
    }
    & git push origin $Release
    if ($LASTEXITCODE -ne 0) {
        Fail "git push origin $Release failed."
    }
    Write-Host ""
    Write-Host "[DONE] Published $Release! GitHub Actions is now building StreamOx-$Release-windows-x64.zip & StreamOx-Mobile APK." -ForegroundColor Green
} else {
    Write-Host ""
    Write-Host "[DONE] Pushed commit $commitHash to origin/main." -ForegroundColor Green
}
