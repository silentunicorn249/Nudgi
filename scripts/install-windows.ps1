[CmdletBinding()]
param(
    [string]$InstallerPath,
    [switch]$Gnu,
    [switch]$BuildOnly
)

$ErrorActionPreference = 'Stop'

function Get-NudgiPackagedHash([string]$ExecutablePath) {
    # Tauri temporarily marks the executable as NSIS while bundling it.
    $bytes = [IO.File]::ReadAllBytes($ExecutablePath)
    $marker = '__TAURI_BUNDLE_TYPE_VAR_UNK'
    $offset = [Text.Encoding]::ASCII.GetString($bytes).IndexOf($marker, [StringComparison]::Ordinal)
    if ($offset -lt 0) { throw "Cannot find the Tauri bundle marker in $ExecutablePath." }
    $tag = [Text.Encoding]::ASCII.GetBytes('NSS')
    [Array]::Copy($tag, 0, $bytes, $offset + $marker.Length - $tag.Length, $tag.Length)
    $stream = [IO.MemoryStream]::new($bytes)
    try {
        (Get-FileHash -InputStream $stream).Hash
    } finally {
        $stream.Dispose()
    }
}

$nudgiRoot = Split-Path -Parent $PSScriptRoot
$nudgiBuildOutput = $null
$nudgiGnuHelpers = $null
$nudgiBuildEnvironment = @{}
foreach ($name in 'Path', 'RUSTUP_TOOLCHAIN', 'CARGO_TARGET_DIR', 'CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER') {
    $nudgiBuildEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}

if ($InstallerPath) {
    $nudgiInstaller = Get-Item -LiteralPath $InstallerPath
    $nudgiBundle = $nudgiInstaller.Directory
    if ($nudgiBundle.Name -eq 'nsis' -and $nudgiBundle.Parent.Name -eq 'bundle') {
        $nudgiSiblingExe = Join-Path $nudgiBundle.Parent.Parent.FullName 'smart-pomodoro.exe'
        if (Test-Path -LiteralPath $nudgiSiblingExe -PathType Leaf) {
            $nudgiBuildOutput = $nudgiSiblingExe
        }
    }
} else {
    Push-Location -LiteralPath $nudgiRoot
    try {
        $env:Path = "$HOME\.cargo\bin;$env:Path"
        $env:CARGO_TARGET_DIR = Join-Path $nudgiRoot 'target'
        $nudgiTarget = 'x86_64-pc-windows-msvc'
        if ($Gnu) {
            $nudgiTarget = 'x86_64-pc-windows-gnu'
            $env:RUSTUP_TOOLCHAIN = "stable-$nudgiTarget"
            $nudgiCompiler = & rustup.exe which rustc
            if ($LASTEXITCODE -ne 0) { throw "Install the stable $nudgiTarget Rust toolchain first." }
            $nudgiToolchainDir = Split-Path -Parent (Split-Path -Parent $nudgiCompiler)
            $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $nudgiToolchainDir "lib\rustlib\$nudgiTarget\bin\self-contained\x86_64-w64-mingw32-gcc.exe"

            # Rust's GNU linker needs these MinGW files on machines like this one.
            $nudgiGcc = (Get-Command x86_64-w64-mingw32-gcc.exe).Source
            Get-Command windres.exe, dlltool.exe | Out-Null
            $nudgiCollect = & $nudgiGcc -print-prog-name=collect2
            $nudgiWinpthread = Join-Path (Split-Path -Parent $nudgiGcc) 'libwinpthread-1.dll'
            $nudgiGnuHelpers = Join-Path ([IO.Path]::GetTempPath()) "nudgi-mingw-$([guid]::NewGuid())"
            New-Item -ItemType Directory -Path $nudgiGnuHelpers | Out-Null
            Copy-Item -LiteralPath $nudgiCollect, $nudgiWinpthread -Destination $nudgiGnuHelpers
            $env:Path = "$nudgiGnuHelpers;$env:Path"
        } else {
            $env:RUSTUP_TOOLCHAIN = "stable-$nudgiTarget"
        }

        if (-not (Test-Path -LiteralPath 'node_modules\.bin\tauri.cmd')) {
            & npm.cmd ci
            if ($LASTEXITCODE -ne 0) { throw "npm ci failed with exit code $LASTEXITCODE." }
        }

        & npm.cmd run tauri -- build --ci --target $nudgiTarget --bundles nsis -- --locked
        if ($LASTEXITCODE -ne 0) { throw "The installer build failed with exit code $LASTEXITCODE." }
        $nudgiVersion = (Get-Content -Raw -LiteralPath 'src-tauri\tauri.conf.json' | ConvertFrom-Json).version
        $nudgiRelease = Join-Path $env:CARGO_TARGET_DIR "$nudgiTarget\release"
        $nudgiInstaller = Get-Item -LiteralPath (Join-Path $nudgiRelease "bundle\nsis\Nudgi_${nudgiVersion}_x64-setup.exe")
        $nudgiBuildOutput = Join-Path $nudgiRelease 'smart-pomodoro.exe'
    } finally {
        foreach ($name in $nudgiBuildEnvironment.Keys) {
            [Environment]::SetEnvironmentVariable($name, $nudgiBuildEnvironment[$name], 'Process')
        }
        if ($nudgiGnuHelpers -and (Test-Path -LiteralPath $nudgiGnuHelpers)) {
            Remove-Item -LiteralPath (Join-Path $nudgiGnuHelpers 'collect2.exe'), (Join-Path $nudgiGnuHelpers 'libwinpthread-1.dll') -ErrorAction SilentlyContinue
            Remove-Item -LiteralPath $nudgiGnuHelpers -ErrorAction SilentlyContinue
        }
        Pop-Location
    }
}

if ($nudgiInstaller.VersionInfo.ProductName -ne 'Nudgi') {
    throw "Expected a Nudgi installer at $($nudgiInstaller.FullName)."
}
Write-Output "Installer: $($nudgiInstaller.FullName)"
if ($BuildOnly) { return }

$nudgiUninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nudgi'
$nudgiSettings = Join-Path $env:APPDATA 'com.smartpomodoro.desktop\settings.json'
$nudgiSettingsHash = if (Test-Path -LiteralPath $nudgiSettings) {
    (Get-FileHash -LiteralPath $nudgiSettings).Hash
}

# NSIS handles closing the installed app and upgrading its registered folder.
$nudgiSetup = Start-Process -FilePath $nudgiInstaller.FullName -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
if ($nudgiSetup.ExitCode -ne 0) {
    throw "Nudgi setup failed with exit code $($nudgiSetup.ExitCode)."
}

$nudgiRegistration = Get-ItemProperty -LiteralPath $nudgiUninstallKey
$nudgiExe = Join-Path ($nudgiRegistration.InstallLocation.Trim('"')) 'smart-pomodoro.exe'
$nudgiInstalled = Get-Item -LiteralPath $nudgiExe
if ($nudgiInstalled.VersionInfo.ProductVersion -ne $nudgiInstaller.VersionInfo.ProductVersion) {
    throw "The installed executable version does not match the installer."
}
if ($nudgiBuildOutput) {
    $nudgiInstalledHash = (Get-FileHash -LiteralPath $nudgiExe).Hash
    $nudgiBuiltHash = (Get-FileHash -LiteralPath $nudgiBuildOutput).Hash
    if ($nudgiInstalledHash -ne $nudgiBuiltHash -and
        $nudgiInstalledHash -ne (Get-NudgiPackagedHash $nudgiBuildOutput)) {
        throw "The installed executable differs from the build."
    }
}
if ($nudgiSettingsHash -and (Get-FileHash -LiteralPath $nudgiSettings).Hash -ne $nudgiSettingsHash) {
    throw "The settings file changed during installation."
}

$nudgiProcess = Start-Process -FilePath $nudgiExe -PassThru
if ($nudgiProcess.WaitForExit(3000)) {
    throw "Nudgi exited during startup with code $($nudgiProcess.ExitCode)."
}
Write-Output "Installed and running: $nudgiExe (PID $($nudgiProcess.Id))"
