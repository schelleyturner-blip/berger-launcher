@echo off
:: Install or update Berger Launcher. Double-click this file.
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs" & exit /b)
powershell -NoProfile -ExecutionPolicy Bypass -Command "try { $s = irm ('https://raw.githubusercontent.com/schelleyturner-blip/berger-launcher/main/install.ps1?t=' + (Get-Date).Ticks) } catch { $s = Get-Content -Raw '%~dp0install.ps1' }; iex $s"
