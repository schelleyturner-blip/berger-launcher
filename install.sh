#!/usr/bin/env bash
# Berger Launcher: install or update on Linux (Arch and Debian/Ubuntu families).
# Run:  curl -fsSL https://raw.githubusercontent.com/schelleyturner-blip/berger-launcher/main/install.sh | bash
# Run it again any time to update.
set -euo pipefail
REPO="https://github.com/schelleyturner-blip/berger-launcher.git"
DIR="$HOME/berger-launcher"

have() { command -v "$1" >/dev/null 2>&1; }

if have pacman; then
  sudo pacman -S --needed --noconfirm git base-devel curl wget file openssl webkit2gtk-4.1 \
    libappindicator-gtk3 librsvg xdotool nodejs pnpm rustup
elif have apt-get; then
  sudo apt-get update
  sudo apt-get install -y git build-essential curl wget file libssl-dev libwebkit2gtk-4.1-dev \
    libayatana-appindicator3-dev librsvg2-dev libxdo-dev nodejs npm
  have pnpm || sudo npm install -g pnpm
  have rustup || { curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y; }
else
  echo "Unsupported distro. Install the Tauri prerequisites by hand: https://v2.tauri.app/start/prerequisites/"; exit 1
fi

export PATH="$HOME/.cargo/bin:$PATH"
rustup default stable >/dev/null
have cargo-tauri || cargo install tauri-cli --version '^2' --locked

if [ -d "$DIR/.git" ]; then git -C "$DIR" pull --ff-only; else git clone "$REPO" "$DIR"; fi

cd "$DIR"
pnpm --dir ui install
pnpm --dir ui build
cargo tauri build --no-bundle

# Put the app on PATH and in the app menu
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons"
install -m 755 target/release/berger-launcher "$HOME/.local/bin/berger-launcher"
cp src-tauri/icons/icon.png "$HOME/.local/share/icons/berger-launcher.png"
cat > "$HOME/.local/share/applications/berger-launcher.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Berger Launcher
Exec=$HOME/.local/bin/berger-launcher
Icon=$HOME/.local/share/icons/berger-launcher.png
Categories=Game;
DESKTOP

echo "Done. Launch 'Berger Launcher' from your app menu, or run: berger-launcher"
