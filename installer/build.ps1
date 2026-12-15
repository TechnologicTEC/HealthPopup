# Builds the release exe and the per-user installer (installer\Output\).
# Needs Inno Setup 6: winget install JRSoftware.InnoSetup
# Native tools write progress to stderr, so check exit codes instead of using Stop.
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cmd /c "cargo build --release 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    # build.rs renders Pip's head into an .ico; use it for the installer too.
    $ico = Get-ChildItem "target\release\build" -Recurse -Filter "tray-active.ico" |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    Copy-Item $ico.FullName "installer\healthpopup.ico" -Force
    $iscc = @(
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) { throw "Inno Setup 6 not found (winget install JRSoftware.InnoSetup)" }
    & $iscc "installer\healthpopup.iss"
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
} finally {
    Pop-Location
}
