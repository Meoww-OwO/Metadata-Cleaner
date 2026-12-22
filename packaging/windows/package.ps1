param(
    [string]$Version = "0.1.0",
    [string]$Target = "x86_64-pc-windows-msvc",
    [string]$Arch = "x64",
    [string]$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path,
    [switch]$SkipBuild,
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"

function Find-Iscc {
    $candidates = @(
        "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    )
    foreach ($candidate in $candidates) {
        if (Test-Path $candidate) { return $candidate }
    }
    return $null
}

function Find-SevenZip {
    $candidates = @(
        "C:\Program Files\7-Zip\7z.exe",
        "C:\Program Files (x86)\7-Zip\7z.exe"
    )
    foreach ($candidate in $candidates) {
        if (Test-Path $candidate) { return $candidate }
    }
    return $null
}

$dist = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

if (-not $SkipBuild) {
    & cargo build --release -p metaclean-app --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }
}

$binary = Join-Path $Root "target\$Target\release\metaclean.exe"
if (-not (Test-Path $binary)) {
    throw "missing binary: $binary"
}

$portable = Join-Path $dist "Metaclean-$Version-windows-$Arch-portable.zip"
if (Test-Path $portable) { Remove-Item $portable }
$sevenZip = Find-SevenZip
if ($sevenZip) {
    Push-Location (Split-Path $binary)
    & $sevenZip a -tzip $portable "metaclean.exe" | Out-Null
    Pop-Location
    if ($LASTEXITCODE -ne 0) { throw "7z failed" }
} else {
    Compress-Archive -Path $binary -DestinationPath $portable -Force
}
Write-Host "portable: $portable"

if (-not $SkipInstaller) {
    $iscc = Find-Iscc
    if (-not $iscc) {
        Write-Warning "ISCC.exe not found; skipping installer"
        exit 0
    }
    $defines = @(
        "/DAppVersion=$Version",
        "/DAppArch=$Arch",
        "/DBinaryPath=$binary"
    )
    if ($Arch -eq "x86") { $defines += "/DArchX86" }
    if ($Arch -eq "arm64") { $defines += "/DArchArm64" }
    $iss = Join-Path $Root "packaging\windows\metaclean.iss"
    & $iscc @defines $iss
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
    Write-Host "installer: $dist\Metaclean-$Version-windows-$Arch-setup.exe"
}
