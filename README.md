# Berger Launcher

A free, open-source Minecraft launcher built in Rust. Not an official Minecraft product, not approved by or associated with Mojang or Microsoft.

## Layout

- `crates/core` Rust core: Mojang versions, Modrinth client, instances, Upgrade Center logic (no UI, fully tested)
- `src-tauri` Tauri 2 shell that exposes the core to the UI
- `ui` Svelte UI

## Install or update

Windows: double-click `update.bat` (it asks for admin, installs what is missing, builds, and adds Start menu and Desktop shortcuts). Or in PowerShell:

```
irm https://raw.githubusercontent.com/schelleyturner-blip/berger-launcher/main/install.ps1 | iex
```

Linux (Arch, Debian, Ubuntu):

```
curl -fsSL https://raw.githubusercontent.com/schelleyturner-blip/berger-launcher/main/install.sh | bash
```

Run it again, or use the "Update Berger Launcher" Start menu shortcut, to update.

## Develop

```
cargo test -p berger-core
pnpm --dir ui install
pnpm --dir ui dev          # terminal 1
cargo tauri dev            # terminal 2
```

## License

GPL-3.0
