#!/bin/bash
# Build Wolf Basic Linux packages (.deb, .rpm, .pkg.tar.zst) from the linux-x86_64 release tarball.
# Modeled on WolfViewer's .github/scripts/wolfviewer-linux-packages.sh.
#
#   wolfbasic-linux-packages.sh deb|rpm|arch <tarball.tar.gz> <version> <out dir>
set -euo pipefail

KIND="${1:?deb|rpm|arch}"
TARBALL="$(readlink -f "${2:?release tarball}")"
VERSION="${3:?version}"
OUT="$(mkdir -p "${4:?out dir}" && cd "$4" && pwd)"
[[ "$VERSION" =~ ^[0-9]+(\.[0-9]+)*$ ]] || { echo "bad version '$VERSION'" >&2; exit 1; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$WORK/x" "$WORK/root/opt"
tar -C "$WORK/x" -xzf "$TARBALL"
shopt -s nullglob; TOPS=("$WORK"/x/*); shopt -u nullglob
[ "${#TOPS[@]}" -eq 1 ] || { echo "expected one folder in the tarball" >&2; exit 1; }
mv "${TOPS[0]}" "$WORK/root/opt/wolfbasic"
APP="$WORK/root/opt/wolfbasic"

for f in wb-ide wb wb-stub wolfbasic assets/wolfbasic.png; do
    [ -e "$APP/$f" ] || { echo "missing expected file in tarball: $f" >&2; exit 1; }
done
chmod 755 "$APP/wb-ide" "$APP/wb" "$APP/wb-stub" "$APP/wolfbasic"

install -Dm755 /dev/stdin "$WORK/root/usr/bin/wolfbasic" <<'EOF'
#!/bin/sh
exec /opt/wolfbasic/wolfbasic "$@"
EOF

install -Dm755 /dev/stdin "$WORK/root/usr/bin/wb" <<'EOF'
#!/bin/sh
exec /opt/wolfbasic/wb "$@"
EOF

install -Dm644 /dev/stdin "$WORK/root/usr/share/applications/wolfbasic.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Version=1.0
Name=Wolf Basic Studio
GenericName=VB6-Compatible IDE
Comment=VB6-compatible visual IDE, compiler, and native Rust runtime by IntelligentWolf Ltd
Exec=/usr/bin/wolfbasic %f
Icon=wolfbasic
Terminal=false
Categories=Development;IDE;
Keywords=wolfbasic;vb6;ide;rust;compiler;intelligentwolf;
MimeType=application/x-wolfbasic-project;
StartupNotify=true
StartupWMClass=Wolf Basic Studio
EOF

install -Dm644 /dev/stdin "$WORK/root/usr/share/mime/packages/wolfbasic.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-wolfbasic-project">
    <comment>Wolf Basic Project</comment>
    <glob pattern="*.vbp"/>
  </mime-type>
</mime-info>
EOF

install -Dm644 "$APP/assets/wolfbasic.png" "$WORK/root/usr/share/icons/hicolor/256x256/apps/wolfbasic.png"

ELF64=("$APP/wb-ide" "$APP/wb" "$APP/wb-stub")

POSTINST='if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
if command -v update-mime-database >/dev/null 2>&1; then update-mime-database /usr/share/mime >/dev/null 2>&1 || true; fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true; fi'

DESC_SHORT="VB6-compatible visual IDE, compiler, and native Rust runtime"
DESC_LONG="Wolf Basic is a VB6-compatible visual IDE (Wolf Basic Studio), compiler, pure-Rust bytecode VM, two-way data binding runtime, and windowless console application builder by IntelligentWolf Ltd."

case "$KIND" in
deb)
    PKG="$WORK/root"
    mkdir -p "$PKG/DEBIAN" "$WORK/shlib/debian"
    printf 'Source: wolfbasic\n\nPackage: wolfbasic\nArchitecture: amd64\n' > "$WORK/shlib/debian/control"
    DEPENDS="$(cd "$WORK/shlib" && dpkg-shlibdeps -O --ignore-missing-info -e "${ELF64[@]}" 2>"$WORK/shlibdeps.log" \
               | sed -n 's/^shlibs:Depends=//p')" || { cat "$WORK/shlibdeps.log" >&2; exit 1; }
    [ -n "$DEPENDS" ] || { echo "dpkg-shlibdeps produced no dependencies" >&2; exit 1; }
    SIZE_KB="$(du -sk --exclude=DEBIAN "$PKG" | cut -f1)"
    cat > "$PKG/DEBIAN/control" <<EOF
Package: wolfbasic
Version: ${VERSION}
Architecture: amd64
Maintainer: IntelligentWolf Ltd <paul@wolf.uk.com>
Section: devel
Priority: optional
Homepage: https://wolfbasic.com/
Installed-Size: ${SIZE_KB}
Depends: ${DEPENDS}, libgl1, libxkbcommon0, libx11-6
Recommends: libwayland-client0, libgtk-3-0, xdg-desktop-portal
Description: ${DESC_SHORT}
 ${DESC_LONG}
EOF
    printf '#!/bin/sh\nset -e\n%s\nexit 0\n' "$POSTINST" > "$PKG/DEBIAN/postinst"
    printf '#!/bin/sh\nset -e\n%s\nexit 0\n' "$POSTINST" > "$PKG/DEBIAN/postrm"
    chmod 755 "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"
    dpkg-deb --root-owner-group -Zxz --build "$PKG" "$OUT/wolfbasic_${VERSION}_amd64.deb"
    dpkg-deb --info "$OUT/wolfbasic_${VERSION}_amd64.deb" | sed -n '/Depends/p'
    ;;
rpm)
    mkdir -p "$WORK/rpm/"{BUILD,RPMS,SOURCES,SPECS,SRPMS,BUILDROOT}
    cat > "$WORK/rpm/SPECS/wolfbasic.spec" <<EOF
%global debug_package %{nil}
%global __os_install_post %{nil}
%global __brp_mangle_shebangs %{nil}
%global _build_id_links none
%global __provides_exclude_from ^/opt/wolfbasic/.*\$

Name:           wolfbasic
Version:        ${VERSION}
Release:        1
Summary:        ${DESC_SHORT}
License:        GPL-3.0-or-later AND (MIT OR Apache-2.0)
URL:            https://wolfbasic.com/
ExclusiveArch:  x86_64
Requires:       libGL.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libX11.so.6()(64bit)

%description
${DESC_LONG}

%install
cp -a "${WORK}/root/." "%{buildroot}/"

%post
${POSTINST}

%postun
${POSTINST}

%files
/opt/wolfbasic
/usr/bin/wolfbasic
/usr/bin/wb
/usr/share/applications/wolfbasic.desktop
/usr/share/mime/packages/wolfbasic.xml
/usr/share/icons/hicolor/256x256/apps/wolfbasic.png
EOF
    rpmbuild --define "_topdir $WORK/rpm" -bb "$WORK/rpm/SPECS/wolfbasic.spec" >"$WORK/rpmbuild.log" 2>&1 \
        || { tail -40 "$WORK/rpmbuild.log" >&2; exit 1; }
    RPM="$(find "$WORK/rpm/RPMS" -name 'wolfbasic-*.rpm' | sed -n 1p)"
    [ -n "$RPM" ] || { echo "rpmbuild made no package" >&2; exit 1; }
    cp "$RPM" "$OUT/"
    echo "Requires:"; rpm -qp --requires "$RPM" | grep -v '^rpmlib(' | sed -n 1,80p
    ;;
arch)
    declare -A NEED=()
    for f in "${ELF64[@]}"; do
        while read -r so; do
            [ -n "$so" ] && NEED["$so"]=1
        done < <(readelf -d "$f" 2>/dev/null | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
    done
    declare -A PKGS=(); MISSING=()
    for so in "${!NEED[@]}"; do
        owner="$(pacman -Fq "usr/lib/$so" 2>/dev/null | sed -n 1p)"
        if [ -z "$owner" ]; then
            owner="$(pacman -Fq "$so" 2>/dev/null | sed -n 1p)"
        fi
        if [ -n "$owner" ]; then PKGS["${owner##*/}"]=1; else MISSING+=("$so"); fi
    done
    [ "${#MISSING[@]}" -eq 0 ] || { echo "no Arch package provides: ${MISSING[*]}" >&2; exit 1; }
    DEPS="$(printf "'%s' " $(printf '%s\n' "${!PKGS[@]}" | sort))"
    mkdir -p "$WORK/arch"
    cat > "$WORK/arch/PKGBUILD" <<EOF
pkgname=wolfbasic
pkgver=${VERSION}
pkgrel=1
pkgdesc="${DESC_SHORT}"
arch=('x86_64')
url="https://wolfbasic.com/"
license=('GPL-3.0-or-later' 'MIT' 'Apache-2.0')
depends=(${DEPS} 'libglvnd' 'libxkbcommon' 'libx11')
options=('!strip' '!debug' '!lto' '!emptydirs')
install=wolfbasic.install
package() {
    cp -a "${WORK}/root/." "\$pkgdir/"
}
EOF
    printf 'post_install() {\n%s\n}\npost_upgrade() {\n  post_install\n}\npost_remove() {\n  post_install\n}\n' "$POSTINST" > "$WORK/arch/wolfbasic.install"
    (cd "$WORK/arch" && PKGDEST="$OUT" makepkg --nodeps --noconfirm -f >"$WORK/makepkg.log" 2>&1) \
        || { tail -40 "$WORK/makepkg.log" >&2; exit 1; }
    echo "depends: ${DEPS}"
    ;;
*)
    echo "unknown kind $KIND" >&2; exit 1 ;;
esac
ls -la "$OUT"
