<p align="center"><img src="docs/banner.png" alt="Berger Launcher" width="720"></p>

# Berger Launcher

A free, open-source Minecraft launcher built in Rust. Not an official Minecraft product, not approved by or associated with Mojang or Microsoft.

## What it does

- Packs with their own mods, resource packs, shaders and worlds. Fabric, Quilt, Forge and NeoForge, plus snapshots if you turn them on.
- Modrinth browsing and one-click installs, update checks with changelogs, and an older-version picker.
- Drag files onto a pack: mods, resource packs, shaders, datapacks and zipped worlds go in the right folder.
- Import and export `.mrpack` files, a pack health check, and a "find the crashing mod" helper.
- Automatic backups before every change, with one-click restore.
- Crash and log viewer with plain-language explanations.
- Modpack update tracking, a Timeline of your play time, a "Make it faster" helper and a missing-mods check.
- Optional Discord activity ("Playing Minecraft with Berger Launcher"). Off by default, and it never names your pack unless you say so.
- Shared mods folders, tags, pinned packs, playtime, screenshots gallery, Ctrl K jump.
- Microsoft sign-in (device code) with several accounts, skins and capes, with a 3D skin preview you can turn.
- Import packs from Prism, MultiMC and the CurseForge app. The originals are never touched.
- Pack cover art, rename, notes and copy.
- Update notices for mods and for Berger itself, each with an on/off switch (and a per-pack mute). Notices show inside the app.

Playing needs a Microsoft sign-in. That needs your own Azure app ID (paste it in Settings) and Mojang's approval for that app. Until Mojang approves, sign-in stops with a clear message and Play stays unusable. Berger has no offline accounts.

Not built yet: CurseForge, cloud sync, any online service.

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

## Releases

Push a tag like `v0.1.0`. GitHub Actions builds the Windows installer and Linux packages and attaches them to a draft release.

## Develop

```
cargo test -p berger-core
pnpm --dir ui install
pnpm --dir ui dev          # terminal 1
cargo tauri dev            # terminal 2
```

## License

GPL-3.0
