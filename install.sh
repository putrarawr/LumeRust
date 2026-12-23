#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${HOME}/.local/bin"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
GNOME_EXT_UUID="lumerust-bridge@putrarawr.github.io"
GNOME_EXT_DIR="${HOME}/.local/share/gnome-shell/extensions/${GNOME_EXT_UUID}"

echo "==> Building LumeRust release binaries..."
cargo build --release --workspace

echo "==> Installing binaries to ${BIN_DIR}..."
mkdir -p "${BIN_DIR}"
install -m 755 target/release/lumerustd "${BIN_DIR}/lumerustd"
install -m 755 target/release/lumerust "${BIN_DIR}/lumerust"
install -m 755 target/release/lumerust-ui "${BIN_DIR}/lumerust-ui"

echo "==> Installing systemd user service..."
mkdir -p "${SYSTEMD_DIR}"
install -m 644 packaging/lumerustd.service "${SYSTEMD_DIR}/lumerustd.service"
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload || true
    echo "    Enable autostart with: systemctl --user enable --now lumerustd.service"
fi

if [[ "${XDG_CURRENT_DESKTOP:-}" == *"GNOME"* ]] || command -v gnome-shell >/dev/null 2>&1; then
    echo "==> Installing GNOME Shell bridge extension (${GNOME_EXT_UUID})..."
    mkdir -p "${GNOME_EXT_DIR}"
    cp -r "gnome-extension/${GNOME_EXT_UUID}/." "${GNOME_EXT_DIR}/"
    if command -v gnome-extensions >/dev/null 2>&1; then
        gnome-extensions enable "${GNOME_EXT_UUID}" || true
    fi
    echo "    If GNOME Shell does not immediately pick up the extension, log out and back in once."
fi

echo ""
echo "LumeRust installed successfully!"
echo "Make sure ${BIN_DIR} is in your PATH, then run:"
echo "  lumerustd &          # Start background wallpaper daemon"
echo "  lumerust-ui          # Launch GUI + System Tray"
echo "  lumerust shader list # Control via CLI"
