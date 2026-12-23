#!/usr/bin/env bash
# Builds LumeRust release artifacts into dist/:
#   lumerust_<ver>_amd64.deb           (Ubuntu, Debian, Mint, Pop!_OS)
#   lumerust-<ver>-1.x86_64.rpm        (Fedora, openSUSE, Nobara)
#   LumeRust-<ver>-x86_64.AppImage     (Any distro, no install)
#   lumerust-<ver>-x86_64-linux.tar.gz (Arch / manual install)
# Uses native dpkg-deb, rpmbuild, tar, and appimagetool (zero Ruby/gem dependencies).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
VERSION="${VERSION:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}"
UUID="lumerust-bridge@putrarawr.github.io"
DIST="${ROOT}/dist"
STAGE="${ROOT}/target/stage"

echo "==> Building LumeRust ${VERSION}"
if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
    cargo build --release --workspace
fi

rm -rf "${DIST}" "${STAGE}"
mkdir -p "${DIST}"

# ---------- Shared filesystem layout (/usr prefix) ----------
mkdir -p \
    "${STAGE}/usr/bin" \
    "${STAGE}/usr/share/applications" \
    "${STAGE}/usr/share/icons/hicolor/scalable/apps" \
    "${STAGE}/usr/lib/systemd/user" \
    "${STAGE}/usr/share/gnome-shell/extensions/${UUID}" \
    "${STAGE}/usr/share/doc/lumerust"

install -m 755 target/release/lumerustd   "${STAGE}/usr/bin/lumerustd"
install -m 755 target/release/lumerust    "${STAGE}/usr/bin/lumerust"
install -m 755 target/release/lumerust-ui "${STAGE}/usr/bin/lumerust-ui"
sed 's|^Exec=.*|Exec=/usr/bin/lumerust-ui|' packaging/lumerust.desktop \
    > "${STAGE}/usr/share/applications/lumerust.desktop"
chmod 644 "${STAGE}/usr/share/applications/lumerust.desktop"
install -m 644 packaging/lumerust.svg     "${STAGE}/usr/share/icons/hicolor/scalable/apps/lumerust.svg"
sed 's|%h/.local/bin/lumerustd|/usr/bin/lumerustd|' packaging/lumerustd.service \
    > "${STAGE}/usr/lib/systemd/user/lumerustd.service"
chmod 644 "${STAGE}/usr/lib/systemd/user/lumerustd.service"
cp gnome-extension/${UUID}/* "${STAGE}/usr/share/gnome-shell/extensions/${UUID}/"
install -m 644 README.md LICENSE "${STAGE}/usr/share/doc/lumerust/"

# ---------- .deb (native dpkg-deb) ----------
if command -v dpkg-deb >/dev/null 2>&1; then
    echo "==> Packaging .deb"
    DEB_ROOT="${ROOT}/target/deb-pkg"
    rm -rf "${DEB_ROOT}"
    mkdir -p "${DEB_ROOT}/DEBIAN"
    cp -a "${STAGE}/usr" "${DEB_ROOT}/usr"
    INSTALLED_KB="$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')"
    cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: lumerust
Version: ${VERSION}
Section: x11
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Depends: ffmpeg
Recommends: gstreamer1.0-tools, gstreamer1.0-plugins-good, gstreamer1.0-vaapi, zenity
Maintainer: putrarawr <septiyanbintangramadhanputra@gmail.com>
Homepage: https://github.com/putrarawr/LumeRust
Description: Lightweight live wallpaper engine for Linux written in Rust
 LumeRust renders hardware-accelerated video, GIF, image, and WGSL shader
 wallpapers behind your Linux desktop with smart auto-pause and a monochrome UI.
EOF
    dpkg-deb --root-owner-group --build "${DEB_ROOT}" "${DIST}/lumerust_${VERSION}_amd64.deb"
else
    echo "!! dpkg-deb not found, skipping .deb"
fi

# ---------- .rpm (native rpmbuild) ----------
if command -v rpmbuild >/dev/null 2>&1; then
    echo "==> Packaging .rpm"
    RPM_TOP="${ROOT}/target/rpmbuild"
    rm -rf "${RPM_TOP}"
    mkdir -p "${RPM_TOP}"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
    cat > "${RPM_TOP}/SPECS/lumerust.spec" <<EOF
%global debug_package %{nil}

Name:           lumerust
Version:        ${VERSION}
Release:        1
Summary:        Lightweight live wallpaper engine for Linux written in Rust
License:        MIT
URL:            https://github.com/putrarawr/LumeRust
Requires:       ffmpeg

%description
LumeRust renders hardware-accelerated video, GIF, image, and WGSL shader
wallpapers behind your Linux desktop with smart auto-pause and a monochrome UI.

%install
mkdir -p %{buildroot}/usr
cp -a "${STAGE}/usr/." %{buildroot}/usr/

%files
/usr/bin/lumerust
/usr/bin/lumerustd
/usr/bin/lumerust-ui
/usr/share/applications/lumerust.desktop
/usr/share/icons/hicolor/scalable/apps/lumerust.svg
/usr/lib/systemd/user/lumerustd.service
/usr/share/gnome-shell/extensions/${UUID}/extension.js
/usr/share/gnome-shell/extensions/${UUID}/metadata.json
/usr/share/doc/lumerust/README.md
/usr/share/doc/lumerust/LICENSE
EOF
    rpmbuild --define "_topdir ${RPM_TOP}" --target x86_64 -bb "${RPM_TOP}/SPECS/lumerust.spec"
    cp "${RPM_TOP}"/RPMS/x86_64/lumerust-*.rpm "${DIST}/"
else
    echo "!! rpmbuild not found, skipping .rpm"
fi

# ---------- tar.gz (Arch / manual) ----------
echo "==> Packaging tar.gz"
TARDIR="${ROOT}/target/lumerust-${VERSION}-x86_64-linux"
rm -rf "${TARDIR}"
mkdir -p "${TARDIR}"
cp -a "${STAGE}/usr" "${TARDIR}/usr"
cat > "${TARDIR}/install.sh" <<'EOF'
#!/usr/bin/env bash
# Installs prebuilt LumeRust binaries into ~/.local (no root needed).
set -euo pipefail
cd "$(dirname "$0")"
UUID="lumerust-bridge@putrarawr.github.io"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps \
         ~/.config/systemd/user ~/.local/share/gnome-shell/extensions/${UUID}
install -m 755 usr/bin/lumerustd usr/bin/lumerust usr/bin/lumerust-ui ~/.local/bin/
install -m 644 usr/share/icons/hicolor/scalable/apps/lumerust.svg ~/.local/share/icons/hicolor/scalable/apps/
sed "s|^Exec=.*|Exec=${HOME}/.local/bin/lumerust-ui|" usr/share/applications/lumerust.desktop > ~/.local/share/applications/lumerust.desktop
sed "s|/usr/bin/lumerustd|${HOME}/.local/bin/lumerustd|" usr/lib/systemd/user/lumerustd.service > ~/.config/systemd/user/lumerustd.service
cp usr/share/gnome-shell/extensions/${UUID}/* ~/.local/share/gnome-shell/extensions/${UUID}/
command -v gnome-extensions >/dev/null 2>&1 && gnome-extensions enable "${UUID}" 2>/dev/null || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database ~/.local/share/applications 2>/dev/null || true
systemctl --user daemon-reload 2>/dev/null || true
echo "LumeRust installed. Launch from your app grid or run: lumerust-ui"
echo "On GNOME Wayland, log out and back in once to activate the bridge extension."
EOF
chmod +x "${TARDIR}/install.sh"
tar -C "${ROOT}/target" -czf "${DIST}/lumerust-${VERSION}-x86_64-linux.tar.gz" "lumerust-${VERSION}-x86_64-linux"

# ---------- AppImage ----------
echo "==> Packaging AppImage"
APPDIR="${ROOT}/target/LumeRust.AppDir"
rm -rf "${APPDIR}"
mkdir -p "${APPDIR}"
cp -a "${STAGE}/usr" "${APPDIR}/usr"
cp packaging/lumerust.desktop "${APPDIR}/lumerust.desktop"
cp packaging/lumerust.svg "${APPDIR}/lumerust.svg"
cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="${HERE}/usr/bin:${PATH}"
case "${1:-}" in
    daemon|lumerustd) shift; exec "${HERE}/usr/bin/lumerustd" "$@" ;;
    cli|lumerust)     shift; exec "${HERE}/usr/bin/lumerust" "$@" ;;
    *)                exec "${HERE}/usr/bin/lumerust-ui" "$@" ;;
esac
EOF
chmod +x "${APPDIR}/AppRun"

APPIMAGETOOL="${ROOT}/target/appimagetool"
if [[ ! -x "${APPIMAGETOOL}" ]]; then
    wget -q -O "${APPIMAGETOOL}" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
    chmod +x "${APPIMAGETOOL}"
fi
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "${APPIMAGETOOL}" --no-appstream \
    "${APPDIR}" "${DIST}/LumeRust-${VERSION}-x86_64.AppImage"

# ---------- Checksums ----------
(cd "${DIST}" && sha256sum * > SHA256SUMS.txt)

echo ""
echo "==> Artifacts in ${DIST}:"
ls -lh "${DIST}"
