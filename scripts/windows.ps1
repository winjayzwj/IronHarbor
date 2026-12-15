# Run from PowerShell 7 on a Windows x64 host with Rust MSVC and the Windows SDK.
[CmdletBinding()]
param([switch]$Test, [switch]$VerifyWindow)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$previousPath = $env:PATH
$previousSdk = $env:GPUI_FXC_PATH
$previousTarget = $env:CARGO_TARGET_DIR
$previousFlags = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
Push-Location $root
try {
    if (-not $IsWindows) { throw 'Build this target on Windows with PowerShell 7.' }
    if (-not ((rustc -vV) -match '^host: x86_64-pc-windows-msvc$')) {
        throw 'Select the native x86_64-pc-windows-msvc Rust toolchain.'
    }
    $sdkRoot = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
    if (-not $env:GPUI_FXC_PATH) {
        $compiler = Get-ChildItem -Path "$sdkRoot\*\x64\fxc.exe" -File |
            Sort-Object FullName -Descending | Select-Object -First 1
        if (-not $compiler) { throw 'Install the Windows 10/11 SDK with fxc.exe.' }
        $env:GPUI_FXC_PATH = $compiler.FullName
    }
    $sdk = Split-Path -Parent $env:GPUI_FXC_PATH
    if (-not (Test-Path "$sdk\rc.exe")) { throw 'Missing Windows SDK resource compiler.' }
    $env:PATH = "$sdk;$env:PATH"
    $env:CARGO_TARGET_DIR = Join-Path $root 'target'
    # Keep the Visual C++ runtime inside the game. Explicit --target keeps
    # these flags out of host build scripts and procedural macros.
    $triple = 'x86_64-pc-windows-msvc'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
    Write-Host "Windows SDK $sdk"
    if ($Test) {
        cargo fmt --all -- --check
        if ($LASTEXITCODE) { throw 'Rust formatting check failed.' }
        cargo clippy --target $triple --release --locked --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw 'Clippy failed.' }
        cargo test --target $triple --locked --release --all-targets -- --test-threads=2
        if ($LASTEXITCODE) { throw 'Tests failed.' }
    }
    cargo build --target $triple --release --locked --bin iron-harbor
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    $binary = Join-Path $root "target\$triple\release\iron-harbor.exe"
    if ($Test) {
        $vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
        $dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' |
            Select-Object -First 1
        if (-not $dumpbin) { throw 'Install the Visual Studio x64 tools to inspect runtime dependencies.' }
        $imports = & $dumpbin /nologo /dependents $binary
        if ($LASTEXITCODE) { throw 'Could not inspect PE imports.' }
        $imports | Write-Host
        if ($imports -match '(?i)\b(?:vcruntime|msvcp|concrt)\d+[^\s]*\.dll') {
            throw 'The portable client must not require a separate Visual C++ runtime.'
        }
    }
    $info = (Get-Item -LiteralPath $binary).VersionInfo
    $version = [string]$info.ProductVersion
    $manifestVersion = 'version = "' + $version + '"'
    if ($version -notmatch '^\d+\.\d+\.\d+$' -or
        -not (Select-String -LiteralPath Cargo.toml -SimpleMatch $manifestVersion)) {
        throw "Missing or incorrect executable version '$version'."
    }
    $name = "IronHarbor-$version-Windows-x64"
    $dist = Join-Path $root 'dist'
    $bundle = Join-Path $dist $name
    New-Item -Path $bundle -ItemType Directory -Force | Out-Null
    $exe = Join-Path $bundle 'IronHarbor.exe'
    Copy-Item -LiteralPath $binary -Destination $exe -Force
    Copy-Item -LiteralPath 'windows\README.txt', 'windows\fonts\OFL.txt', 'windows\THIRD_PARTY_WINDOWS.txt', 'THIRD_PARTY_NOTICES.txt' -Destination $bundle -Force
    $files = @('IronHarbor.exe','README.txt','OFL.txt','THIRD_PARTY_WINDOWS.txt','THIRD_PARTY_NOTICES.txt')
    $hashes = foreach ($file in $files) {
        $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $bundle $file)).Hash
        "$($digest.ToLowerInvariant())  $file"
    }
    $hashes | Set-Content -Encoding ascii -LiteralPath "$bundle\SHA256SUMS.txt"
    $files += 'SHA256SUMS.txt'
    $paths = @($files | ForEach-Object { Join-Path $bundle $_ })
    $archive = Join-Path $dist "$name.zip"
    Compress-Archive -LiteralPath $paths -DestinationPath $archive -CompressionLevel Optimal -Force
    Get-FileHash -Algorithm SHA256 -LiteralPath $archive | Format-List
    if ($VerifyWindow) {
        # Exercise the shipped binary from a path containing spaces and Chinese
        # characters, with saves separated from both the build and normal play.
        $scratch = Join-Path ([IO.Path]::GetTempPath()) ("IronHarbor 测试 " + [Guid]::NewGuid())
        $extracted = Join-Path $scratch '游戏'
        New-Item -Path $scratch -ItemType Directory | Out-Null
        Expand-Archive -LiteralPath $archive -DestinationPath $extracted
        $sav = Join-Path $scratch '存档'
        New-Item -Path $sav -ItemType Directory | Out-Null
        $previousSave = $env:IRON_HARBOR_SAVE_DIR
        $previousSilent = $env:IRON_HARBOR_SILENT
        try {
            $env:IRON_HARBOR_SAVE_DIR = $sav
            $env:IRON_HARBOR_SILENT = '1'
            foreach ($pass in 1,2) {
                $process = Start-Process -FilePath "$extracted\IronHarbor.exe" -ArgumentList '--verify-window' -WorkingDirectory $extracted -PassThru
                if (-not $process.WaitForExit(45000)) {
                    $process.Kill()
                    throw "GPUI window verification timed out on pass $pass."
                }
                if (Test-Path "$sav\error.log") { Get-Content "$sav\error.log"; throw 'The client panicked.' }
                if ($process.ExitCode -ne 0 -or -not (Test-Path "$sav\frame-ok")) {
                    throw "Native client exited with $($process.ExitCode) without a verified frame."
                }
                Move-Item -LiteralPath "$sav\frame-ok" -Destination "$sav\frame-$pass"
                $book = Get-Content -LiteralPath "$sav\campaign.json" -Raw -Encoding utf8 | ConvertFrom-Json
                if ($book.schema -ne 3 -or $book.game.field.units.Count -ne 29) { throw 'Unexpected initial roster or save schema.' }
                if ($pass -eq 1) { $seed = $book.game.seed }
                if ($book.game.seed -ne $seed) { throw 'The reopened campaign does not match.' }
                Write-Host "Verified GPUI frame $pass, campaign seed $seed, 29 units."
            }
        } finally {
            $env:IRON_HARBOR_SAVE_DIR = $previousSave
            $env:IRON_HARBOR_SILENT = $previousSilent
        }
    }
} finally {
    $env:PATH = $previousPath
    $env:GPUI_FXC_PATH = $previousSdk
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $previousFlags
    Pop-Location
}
