# Build script for CitiLap Desk (ctdozlite Rust/egui Omnichannel Fork)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    $fallback = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
    if (Test-Path $fallback) {
        $env:PATH = "$(Join-Path $env:USERPROFILE '.cargo\bin');$env:PATH"
    } else {
        Write-Error @"
Rust toolchain (cargo/rustc) is not installed on this machine.
Install Rustup on Windows first:
  winget install --id Rustlang.Rustup -e
"@
        exit 1
    }
}

# Automatically load Visual Studio / Build Tools x64 MSVC environment if link.exe is not on PATH
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vcvarsCandidates = @(
        "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
        "${env:ProgramFiles}\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "${env:ProgramFiles}\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "${env:ProgramFiles}\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
    )
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($vsPath) {
            $vcvarsCandidates = @((Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat")) + $vcvarsCandidates
        }
    }
    $vcvars = $vcvarsCandidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if ($vcvars) {
        Write-Host "Loading MSVC x64 environment from: $vcvars" -ForegroundColor DarkCyan
        $envLines = cmd /c "`"$vcvars`" >nul && set"
        foreach ($line in $envLines) {
            if ($line -match "^([^=]+)=(.*)$") {
                [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
            }
        }
    } else {
        Write-Warning "Microsoft C++ Build Tools (vcvars64.bat) not found. Install VS 2022 Build Tools (VCTools workload)."
    }
}

if (-not $env:CMAKE_GENERATOR -and (Get-Command nmake.exe -ErrorAction SilentlyContinue)) {
    $env:CMAKE_GENERATOR = "NMake Makefiles"
}

Write-Host "Building CitiLap Desk (release)..." -ForegroundColor Cyan
cargo build --release --bin ctdozlite
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$exe = Join-Path $PSScriptRoot "target\release\ctdozlite.exe"
Write-Host "Build succeeded: $exe" -ForegroundColor Green
Write-Host "CitiLap Bridge will automatically prefer this binary when starting ctdozlite." -ForegroundColor Green
