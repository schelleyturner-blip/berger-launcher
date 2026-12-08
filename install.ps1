# Berger Launcher: install or update on Windows. Safe to run again any time.
$ErrorActionPreference = 'Stop'
$Repo = 'https://github.com/schelleyturner-blip/berger-launcher.git'
$Dir  = Join-Path $HOME 'berger-launcher'
$VsDir = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer"

function Refresh-Path {
  $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ";$HOME\.cargo\bin;$env:APPDATA\npm"
}
function Have($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }

# winget returns odd codes for "already installed", so its result is not checked.
function Install-Pkg($id, $extra = @()) {
  Write-Host "Installing $id ..."
  winget install --id $id -e --silent --accept-package-agreements --accept-source-agreements @extra
}

# Run a command and stop with a clear message if it fails.
function Step($what, [scriptblock]$run) {
  Write-Host "`n== $what" -ForegroundColor Cyan
  $global:LASTEXITCODE = 0
  & $run
  if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)." }
}

function Cpp-Path {
  if (-not (Test-Path "$VsDir\vswhere.exe")) { return $null }
  & "$VsDir\vswhere.exe" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
}

function Shortcut($lnk, $target, $icon) {
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
  $s.TargetPath = $target; $s.WorkingDirectory = $Dir; $s.IconLocation = "$icon,0"; $s.Save()
}

try {
  if (-not (Have winget)) { throw 'winget is missing. Update "App Installer" from the Microsoft Store, then run this again.' }
  Refresh-Path

  if (-not (Have git))    { Install-Pkg 'Git.Git' }
  if (-not (Have node))   { Install-Pkg 'OpenJS.NodeJS.LTS' }
  if (-not (Have rustup)) { Install-Pkg 'Rustlang.Rustup' }
  Install-Pkg 'Microsoft.EdgeWebView2Runtime'
  Refresh-Path

  # Rust on Windows needs the C++ build tools for its linker.
  if (-not (Cpp-Path)) {
    $vs = if (Test-Path "$VsDir\vswhere.exe") { & "$VsDir\vswhere.exe" -products * -property installationPath | Select-Object -First 1 }
    if ($vs) {
      Write-Host 'Adding the C++ tools to Visual Studio (a few GB, 5 to 15 minutes) ...'
      Start-Process -Wait -FilePath "$VsDir\setup.exe" -ArgumentList "modify --installPath `"$vs`" --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --passive --norestart --wait"
    } else {
      Install-Pkg 'Microsoft.VisualStudio.2022.BuildTools' @('--override', '--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
    }
    if (-not (Cpp-Path)) { throw 'The C++ build tools did not install. Open Visual Studio Installer, click Modify, tick "Desktop development with C++", then run this again.' }
  }

  Step 'Setting up Rust' { rustup default stable }
  if (-not (Have pnpm)) { Step 'Installing pnpm' { npm install -g pnpm }; Refresh-Path }
  if (-not (Have cargo-tauri)) { Step 'Installing the Tauri build tool (about 5 minutes)' { cargo install tauri-cli --version '^2' --locked } }

  $old = ''
  if (Test-Path "$Dir\.git") {
    $old = git -C $Dir rev-parse HEAD
    Step 'Getting the latest code' { git -C $Dir pull --ff-only }
  } else {
    Step 'Downloading the code' { git clone $Repo $Dir }
  }
  $new = git -C $Dir rev-parse HEAD
  $exe = Join-Path $Dir 'target\release\berger-launcher.exe'

  if (($old -eq $new) -and (Test-Path $exe)) {
    Write-Host "`nAlready up to date." -ForegroundColor Green
  } else {
    Get-Process berger-launcher -ErrorAction SilentlyContinue | Stop-Process -Force
    Push-Location $Dir
    Step 'Installing UI packages' { pnpm --dir ui install }
    Step 'Building the UI' { pnpm --dir ui build }
    Step 'Building the app (the first time takes 5 to 15 minutes)' { cargo tauri build --no-bundle }
    Pop-Location
  }

  $menu = [Environment]::GetFolderPath('Programs')
  Shortcut (Join-Path $menu 'Berger Launcher.lnk') $exe $exe
  Shortcut (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Berger Launcher.lnk') $exe $exe
  Shortcut (Join-Path $menu 'Update Berger Launcher.lnk') (Join-Path $Dir 'update.bat') $exe

  Write-Host "`nDone. Opening Berger Launcher." -ForegroundColor Green
  Start-Process explorer.exe $exe   # opens it without admin rights
} catch {
  Write-Host "`nSomething went wrong:" -ForegroundColor Red
  Write-Host $_.Exception.Message -ForegroundColor Red
}
Read-Host "`nPress Enter to close"
