# Berger Launcher: install or update on Windows.
# Run in PowerShell:  irm https://raw.githubusercontent.com/schelleyturner-blip/berger-launcher/main/install.ps1 | iex
# Run it again any time to update.
$ErrorActionPreference = 'Stop'
$Repo = 'https://github.com/schelleyturner-blip/berger-launcher.git'
$Dir  = Join-Path $HOME 'berger-launcher'

function Refresh-Path {
  $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ";$HOME\.cargo\bin"
}
function Have($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }
function Install-Pkg($id, $extra = @()) {
  Write-Host "Installing $id ..."
  winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements @extra
}

if (-not (Have winget)) { throw 'winget is missing. Update "App Installer" from the Microsoft Store, then run this again.' }
Refresh-Path

if (-not (Have git))   { Install-Pkg 'Git.Git' }
if (-not (Have node))  { Install-Pkg 'OpenJS.NodeJS.LTS' }
if (-not (Have rustup)){ Install-Pkg 'Rustlang.Rustup' }
# C++ build tools (Rust needs the Windows linker) and the web view Tauri draws in
if (-not (Test-Path "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2022\BuildTools") -and -not (Test-Path "$env:ProgramFiles\Microsoft Visual Studio\2022")) {
  Install-Pkg 'Microsoft.VisualStudio.2022.BuildTools' @('--override','--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
}
Install-Pkg 'Microsoft.EdgeWebView2Runtime'
Refresh-Path

rustup default stable | Out-Null
if (-not (Have pnpm)) { npm install -g pnpm }
if (-not (Have cargo-tauri)) { cargo install tauri-cli --version '^2' --locked }

if (Test-Path "$Dir\.git") { git -C $Dir pull --ff-only } else { git clone $Repo $Dir }

Push-Location $Dir
pnpm --dir ui install
pnpm --dir ui build
cargo tauri build --no-bundle
Pop-Location

# Start menu shortcut
$exe = Join-Path $Dir 'target\release\berger-launcher.exe'
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Berger Launcher.lnk'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$s.TargetPath = $exe; $s.WorkingDirectory = $Dir; $s.IconLocation = "$exe,0"; $s.Save()

Write-Host "`nDone. Open 'Berger Launcher' from the Start menu, or run: $exe"
