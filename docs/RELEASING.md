# Releasing Berger Launcher

Friends install from one **Setup.exe** with a normal install window. After that, Berger updates itself from inside
the app with a progress bar. Releases are built and signed by GitHub, so nobody needs Rust or Node.

## One time setup

1. On your PC, in a terminal, make the signing key. Pick a password and keep it.

   ```
   cargo tauri signer generate -w %USERPROFILE%\.tauri\berger.key
   ```

   It prints a **public key** and writes two files: `berger.key` (private) and `berger.key.pub`.

2. Put the **public key** (the text inside `berger.key.pub`) into `src-tauri/updater.pub`. Replace the whole
   placeholder line with that one line of text, then commit it.

3. On GitHub open the repo, then Settings, Secrets and variables, Actions, and add two repository secrets:
   - `TAURI_SIGNING_PRIVATE_KEY`: the full contents of `berger.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password you picked

4. **Back up `berger.key` and its password somewhere safe.** Every future update must be signed with this same key.
   If it is lost, installed copies of Berger can never update again and people would have to reinstall.
   Never put the private key in the repo.

## Every release

1. Change `version` in the root `Cargo.toml` (for example `0.2.0`) and commit.
2. Tag it with a leading v and push the tag:

   ```
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. GitHub builds the Windows installer and the Linux packages and creates a **draft** release. The build stops with a
   plain message if the tag does not match `Cargo.toml` or the signing key is missing.
4. Open the draft, edit the notes (people see them in the update window), and click **Publish release**.
   Updates only reach people once the release is published.

## What people see

- First install: download `Berger Launcher_x64-setup.exe` from the release page and run it. It installs for the
  current user only, with no admin prompt, and adds a Start menu entry.
- After that: the bell says "Berger 0.2.0 is out". Clicking it opens the update window with the notes, a download
  progress bar, and then the installer's own small progress bar. Berger reopens on the new version by itself.
- Updating is refused while a game is running, a pack upgrade is running, or the data folder is being moved.
- Their packs, worlds, accounts and settings live in the data folder and are never touched by an update.

## Developer builds

`update.bat` and `install.ps1` still build from source for you. Those builds have no update key, so the update
window tells you to use the download page. Use the installer from a release to test the real update path.
