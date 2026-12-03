$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $RootDir

$CargoToml = Get-Content (Join-Path $RootDir "Cargo.toml") -Raw
if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    $Version = "0.1.0"
}

$DistDir = Join-Path $RootDir "dist"
$BundleDir = Join-Path $RootDir "target\windows-bundle\VidKatalog-$Version-windows-x86_64"
$OutExe = Join-Path $DistDir "VidKatalog-$Version-windows-x86_64.exe"
$OutZip = Join-Path $DistDir "VidKatalog-$Version-windows-x86_64.zip"

Write-Host "==> Building VidKatalog v$Version for Windows (x86_64)..."
cargo build --release --locked -p yt-gui

$BuiltExe = Join-Path $RootDir "target\release\yt-gui.exe"
if (-not (Test-Path $BuiltExe)) {
    throw "Release binary not found at $BuiltExe"
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $BundleDir) { Remove-Item -Recurse -Force $BundleDir }
New-Item -ItemType Directory -Force -Path $BundleDir | Out-Null

Copy-Item $BuiltExe $OutExe -Force
Copy-Item $BuiltExe (Join-Path $BundleDir "VidKatalog.exe") -Force
Copy-Item (Join-Path $RootDir "README.md") (Join-Path $BundleDir "README.md") -Force
Copy-Item (Join-Path $RootDir "README.en.md") (Join-Path $BundleDir "README.en.md") -Force
Copy-Item (Join-Path $RootDir "LICENSE") (Join-Path $BundleDir "LICENSE") -Force
$LocalesSrc = Join-Path $RootDir "locales"
if (Test-Path $LocalesSrc) {
    $LocalesDst = Join-Path $BundleDir "locales"
    New-Item -ItemType Directory -Force -Path $LocalesDst | Out-Null
    Copy-Item (Join-Path $LocalesSrc "*.json") $LocalesDst -Force
}

# Bundle GStreamer runtime DLLs and plugins if GSTREAMER_1_0_ROOT_MSVC_X86_64 is set
$GstRoot = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
if (-not $GstRoot) { $GstRoot = $env:GSTREAMER_1_0_ROOT_X86_64 }
if (-not $GstRoot -and (Test-Path "C:\gstreamer\1.0\msvc_x86_64")) {
    $GstRoot = "C:\gstreamer\1.0\msvc_x86_64"
}

if ($GstRoot -and (Test-Path (Join-Path $GstRoot "bin"))) {
    Write-Host "==> Bundling GStreamer runtime from $GstRoot ..."
    Copy-Item (Join-Path $GstRoot "bin\*.dll") $BundleDir -Force
    $PluginsSrc = Join-Path $GstRoot "lib\gstreamer-1.0"
    if (Test-Path $PluginsSrc) {
        $PluginsDst = Join-Path $BundleDir "lib\gstreamer-1.0"
        New-Item -ItemType Directory -Force -Path $PluginsDst | Out-Null
        Copy-Item (Join-Path $PluginsSrc "*.dll") $PluginsDst -Force
    }
}

if (Test-Path $OutZip) { Remove-Item -Force $OutZip }
Compress-Archive -Path "$BundleDir\*" -DestinationPath $OutZip -Force

Write-Host "==> Done! Created:"
Write-Host "    - $OutExe"
Write-Host "    - $OutZip"

