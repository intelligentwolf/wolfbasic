#!/usr/bin/env bash
# Publish signed Wolf Basic Linux package repositories (apt, rpm, pacman, aur) to https://wolfbasic.com/linux/
# Modeled directly on WolfViewer's ~/wolfviewer-releases/{make_aur.sh,publish_linux_repos.sh}:
#   - APT:    dists/stable/InRelease (clearsigned) + Release.gpg (detached) over Release
#   - RPM:    every .rpm rpmsign'd + repodata/repomd.xml.asc + repodata/repomd.xml.key (DNF & openSUSE Zypper)
#   - Pacman: every .pkg.tar.zst .sig + signed database (repo-add --sign, SigLevel = Required DatabaseRequired)
#   - AUR:    aur/wolfbasic-bin/{PKGBUILD,.SRCINFO,wolfbasic.install} -> aur/wolfbasic-bin.tar.gz + .sig
#   - Upload: staged to /public_html/linux.new, byte-size verified against local tree, and atomically swapped in
#
# Usage:
#   FTP_PASS=... ./publish-linux-repos.sh <version, e.g. 0.4.0> [release-dir, default ~/wolfbasic-releases]
set -euo pipefail

VERSION="${1:?version (e.g. 0.4.0)}"
REL_HOME="${2:-$HOME/wolfbasic-releases}"
[[ -n "${FTP_PASS:-}" ]] || { echo "Error: FTP_PASS environment variable is required." >&2; exit 1; }

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if [[ -f "$SCRIPT_DIR/setup.sh" && -f "$SCRIPT_DIR/wolfbasic.repo" ]]; then
    LINUX_SRC="$SCRIPT_DIR"
else
    LINUX_SRC="/home/paulc/NetBeansProjects/wb/packaging/linux"
fi

HERE="$(cd "$REL_HOME" && pwd)"
export GNUPGHOME="$HERE/keys/gnupg"
FPR="$(tr -d '[:space:]' < "$HERE/keys/linux-repo-key.fpr")"
PKGDIR="$HERE/packages/$VERSION"
STAGE="$HERE/linux-repo-staging"
AUR_ROOT="$HERE/aur"
AURSRC="$AUR_ROOT/wolfbasic-bin"
URLBASE="https://wolfbasic.com/linux"
GH_REPO="intelligentwolf/wolfbasic"

DEB_NAME="wolfbasic_${VERSION}_amd64.deb"
RPM_NAME="wolfbasic-${VERSION}-1.x86_64.rpm"
ARCH_NAME="wolfbasic-${VERSION}-1-x86_64.pkg.tar.zst"
TGZ_NAME="wolfbasic-${VERSION}-linux-x86_64.tar.gz"

mkdir -p "$PKGDIR"
echo "== Downloading v${VERSION} Linux release assets from GitHub ($GH_REPO)"
gh release download "v${VERSION}" --repo "$GH_REPO" \
  --dir "$PKGDIR" --clobber \
  -p "$DEB_NAME" -p "$RPM_NAME" -p "$ARCH_NAME" -p "$TGZ_NAME"

DEB="$PKGDIR/$DEB_NAME"
RPM="$PKGDIR/$RPM_NAME"
ARCHPKG="$PKGDIR/$ARCH_NAME"
TGZ="$PKGDIR/$TGZ_NAME"
for f in "$DEB" "$RPM" "$ARCHPKG" "$TGZ"; do
    [[ -s "$f" ]] || { echo "MISSING $f" >&2; exit 1; }
done

rm -rf "$STAGE" "$AURSRC"
mkdir -p "$STAGE"/{apt/pool/main,apt/dists/stable/main/binary-amd64,rpm,arch/x86_64,aur} "$AURSRC"

echo "== Exporting GPG public keys & staging setup files (key $FPR)"
gpg --batch --export --armor "$FPR" > "$STAGE/wolfbasic-archive-key.asc"
gpg --batch --export "$FPR" > "$STAGE/wolfbasic-archive-keyring.gpg"
cp "$STAGE/wolfbasic-archive-key.asc" "$HERE/keys/wolfbasic-archive-key.asc"
cp "$STAGE/wolfbasic-archive-keyring.gpg" "$HERE/keys/wolfbasic-archive-keyring.gpg"
cp "$LINUX_SRC/setup.sh" "$STAGE/setup.sh"
cp "$LINUX_SRC/wolfbasic.repo" "$STAGE/wolfbasic.repo"
cp "$LINUX_SRC/linux.htaccess" "$STAGE/.htaccess"
chmod 644 "$STAGE/setup.sh" "$STAGE/wolfbasic.repo" "$STAGE/.htaccess" "$STAGE/"*.asc "$STAGE/"*.gpg

echo "== Building & signing APT repository (InRelease + Release.gpg)"
cp "$DEB" "$STAGE/apt/pool/main/"
UID_GID="$(id -u):$(id -g)"
docker run --rm -v "$STAGE/apt:/repo" ubuntu:22.04 bash -c "set -euo pipefail
  export DEBIAN_FRONTEND=noninteractive
  apt-get update >/dev/null
  apt-get install -y --no-install-recommends apt-utils gzip >/dev/null
  cd /repo
  LC_ALL=C apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
  gzip -9kf dists/stable/main/binary-amd64/Packages
  LC_ALL=C apt-ftparchive \
    -o APT::FTPArchive::Release::Origin='IntelligentWolf Ltd' \
    -o APT::FTPArchive::Release::Label='Wolf Basic' \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Description='Wolf Basic Studio & CLI' \
    release dists/stable > dists/stable/Release
  chown -R $UID_GID /repo"
gpg --batch --yes --local-user "$FPR" --clearsign -o "$STAGE/apt/dists/stable/InRelease" "$STAGE/apt/dists/stable/Release"
gpg --batch --yes --local-user "$FPR" --armor --detach-sign -o "$STAGE/apt/dists/stable/Release.gpg" "$STAGE/apt/dists/stable/Release"
gpg --batch --verify "$STAGE/apt/dists/stable/InRelease" 2>/dev/null
gpg --batch --verify "$STAGE/apt/dists/stable/Release.gpg" "$STAGE/apt/dists/stable/Release" 2>/dev/null

echo "== Signing RPM package (rpmsign) & building signed createrepo_c metadata"
cp "$RPM" "$STAGE/rpm/"
GNUPG_TMP="$(mktemp -d)"
cp -a "$GNUPGHOME/." "$GNUPG_TMP/"
rm -f "$GNUPG_TMP"/S.* "$GNUPG_TMP"/.#lk*
cp "$STAGE/wolfbasic-archive-key.asc" "$GNUPG_TMP/wolfbasic-archive-key.asc"
chmod -R a+rX "$GNUPG_TMP"
docker run --rm -v "$STAGE/rpm:/rpm" -v "$GNUPG_TMP:/gnupg-src:ro" fedora:latest bash -c "set -euo pipefail
  dnf -y -q install rpm-sign createrepo_c >/dev/null
  cp -a /gnupg-src /tmp/gnupg
  chmod 700 /tmp/gnupg
  export GNUPGHOME=/tmp/gnupg
  rpmsign --define '_gpg_name $FPR' --define '__gpg /usr/bin/gpg' --addsign /rpm/$RPM_NAME
  rpm --import /tmp/gnupg/wolfbasic-archive-key.asc
  rpm -K /rpm/$RPM_NAME
  createrepo_c -q /rpm
  chown -R $UID_GID /rpm"
rm -rf "$GNUPG_TMP"
gpg --batch --yes --local-user "$FPR" --armor --detach-sign -o "$STAGE/rpm/repodata/repomd.xml.asc" "$STAGE/rpm/repodata/repomd.xml"
cp "$STAGE/wolfbasic-archive-key.asc" "$STAGE/rpm/repodata/repomd.xml.key"
gpg --batch --verify "$STAGE/rpm/repodata/repomd.xml.asc" "$STAGE/rpm/repodata/repomd.xml" 2>/dev/null

echo "== Building & signing Pacman repository (package .sig + repo-add --sign)"
cp "$ARCHPKG" "$STAGE/arch/x86_64/"
gpg --batch --yes --local-user "$FPR" --detach-sign -o "$STAGE/arch/x86_64/${ARCH_NAME}.sig" "$STAGE/arch/x86_64/$ARCH_NAME"
(cd "$STAGE/arch/x86_64" && repo-add --quiet --sign --key "$FPR" wolfbasic.db.tar.gz "$ARCH_NAME")
(cd "$STAGE/arch/x86_64" && for l in wolfbasic.db wolfbasic.db.sig wolfbasic.files wolfbasic.files.sig; do
    [[ -L "$l" ]] && cp --remove-destination "$(readlink "$l")" "$l"
done)
gpg --batch --verify "$STAGE/arch/x86_64/${ARCH_NAME}.sig" "$STAGE/arch/x86_64/$ARCH_NAME" 2>/dev/null
gpg --batch --verify "$STAGE/arch/x86_64/wolfbasic.db.sig" "$STAGE/arch/x86_64/wolfbasic.db" 2>/dev/null
gpg --batch --verify "$STAGE/arch/x86_64/wolfbasic.files.sig" "$STAGE/arch/x86_64/wolfbasic.files" 2>/dev/null

echo "== Building & signing AUR makepkg bundle (wolfbasic-bin.tar.gz + .sig)"
TGZ_SHA256="$(sha256sum "$TGZ" | awk '{print $1}')"
ARCH_DEPS="$(tar --zstd -xOf "$ARCHPKG" .PKGINFO | sed -n 's/^depend = //p' | sort -u | sed "s/.*/'&'/" | paste -sd' ')"
[[ -n "$ARCH_DEPS" ]] || { echo "Error: could not extract depends=() from $ARCHPKG" >&2; exit 1; }

cat > "$AURSRC/PKGBUILD" <<EOF
# Maintainer: IntelligentWolf Ltd <paul@wolf.uk.com>
pkgname=wolfbasic-bin
pkgver=${VERSION}
pkgrel=1
pkgdesc="VB6-compatible visual IDE, compiler, and native Rust runtime"
arch=('x86_64')
url="https://wolfbasic.com/"
license=('GPL-3.0-or-later' 'MIT' 'Apache-2.0')
depends=(${ARCH_DEPS})
provides=('wolfbasic')
conflicts=('wolfbasic')
options=('!strip' '!debug' '!lto' '!emptydirs')
install=wolfbasic.install
source=("wolfbasic-\${pkgver}-linux-x86_64.tar.gz::https://github.com/intelligentwolf/wolfbasic/releases/download/v\${pkgver}/${TGZ_NAME}")
sha256sums=('${TGZ_SHA256}')

package() {
  cd "\$srcdir/wolfbasic-\${pkgver}-linux-x86_64"
  install -dm755 "\$pkgdir/opt/wolfbasic"
  cp -a . "\$pkgdir/opt/wolfbasic/"
  install -Dm755 /dev/stdin "\$pkgdir/usr/bin/wolfbasic" <<'SH'
#!/bin/sh
exec /opt/wolfbasic/wolfbasic "\$@"
SH
  install -Dm755 /dev/stdin "\$pkgdir/usr/bin/wb" <<'SH'
#!/bin/sh
exec /opt/wolfbasic/wb "\$@"
SH
  install -Dm644 /dev/stdin "\$pkgdir/usr/share/applications/wolfbasic.desktop" <<'DE'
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
DE
  install -Dm644 /dev/stdin "\$pkgdir/usr/share/mime/packages/wolfbasic.xml" <<'MI'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-wolfbasic-project">
    <comment>Wolf Basic Project</comment>
    <glob pattern="*.vbp"/>
  </mime-type>
</mime-info>
MI
  install -Dm644 assets/wolfbasic.png "\$pkgdir/usr/share/icons/hicolor/256x256/apps/wolfbasic.png"
}
EOF

cat > "$AURSRC/wolfbasic.install" <<'EOF'
post_install() {
  update-desktop-database -q /usr/share/applications 2>/dev/null || true
  update-mime-database /usr/share/mime >/dev/null 2>&1 || true
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor 2>/dev/null || true
}
post_upgrade() { post_install; }
post_remove() { post_install; }
EOF

(cd "$AURSRC" && makepkg --printsrcinfo > .SRCINFO)
cp "$AURSRC/PKGBUILD" "$STAGE/aur/PKGBUILD"
tar -C "$AUR_ROOT" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@0" \
    -czf "$STAGE/aur/wolfbasic-bin.tar.gz" wolfbasic-bin/PKGBUILD wolfbasic-bin/.SRCINFO wolfbasic-bin/wolfbasic.install
gpg --batch --yes --local-user "$FPR" --detach-sign -o "$STAGE/aur/wolfbasic-bin.tar.gz.sig" "$STAGE/aur/wolfbasic-bin.tar.gz"
gpg --batch --verify "$STAGE/aur/wolfbasic-bin.tar.gz.sig" "$STAGE/aur/wolfbasic-bin.tar.gz" 2>/dev/null

echo "== Computing signed repository SHA-256 manifest"
(cd "$STAGE" && find . -type f ! -name 'SHA256SUMS*' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum) > "$STAGE/SHA256SUMS"
cp "$STAGE/SHA256SUMS" "$HERE/linux-repo.sha256"
gpg --batch --yes --local-user "$FPR" --armor --detach-sign -o "$STAGE/SHA256SUMS.asc" "$STAGE/SHA256SUMS"
gpg --batch --verify "$STAGE/SHA256SUMS.asc" "$STAGE/SHA256SUMS" 2>/dev/null

echo "== Uploading signed RPM & Arch .sig back to GitHub Release v${VERSION}"
gh release upload "v${VERSION}" \
  "$STAGE/rpm/$RPM_NAME" \
  "$STAGE/arch/x86_64/${ARCH_NAME}.sig" \
  --repo "$GH_REPO" --clobber

echo "== Staging atomically to ftp.gb.stackcp.com:/public_html/linux.new and swapping live"
STAGE_DIR="$STAGE" python3 -B - <<'PYEOF'
import ftplib
import os
from pathlib import Path

host = "ftp.gb.stackcp.com"
user = "wolfbasic.com"
passwd = os.environ["FTP_PASS"]
stage = Path(os.environ["STAGE_DIR"])
remote_live = "/public_html/linux"
remote_new = "/public_html/linux.new"
remote_old = "/public_html/linux.old"

ftps = ftplib.FTP_TLS()
ftps.connect(host, 21, timeout=30)
ftps.login(user, passwd)
ftps.prot_p()
ftps.set_pasv(True)
ftps.voidcmd("TYPE I")

def rm_tree(ftp_obj, path):
    try:
        entries = list(ftp_obj.mlsd(path))
    except ftplib.error_perm:
        return
    for name, facts in entries:
        if name in (".", ".."):
            continue
        full = f"{path}/{name}"
        if facts.get("type") == "dir":
            rm_tree(ftp_obj, full)
            ftp_obj.rmd(full)
        else:
            ftp_obj.delete(full)

def dir_exists(ftp_obj, path):
    try:
        ftp_obj.cwd(path)
        return True
    except ftplib.error_perm:
        return False

def ensure_dir(ftp_obj, path):
    parts = [p for p in path.split("/") if p]
    cur = ""
    for part in parts:
        cur += "/" + part
        try:
            ftp_obj.cwd(cur)
        except ftplib.error_perm:
            ftp_obj.mkd(cur)
            ftp_obj.cwd(cur)

if dir_exists(ftps, remote_new):
    rm_tree(ftps, remote_new)
    ftps.rmd(remote_new)
if dir_exists(ftps, remote_old):
    rm_tree(ftps, remote_old)
    ftps.rmd(remote_old)

local_files = sorted(p for p in stage.rglob("*") if p.is_file())
print(f"Uploading {len(local_files)} files to {remote_new}...")
for lp in local_files:
    rel = lp.relative_to(stage).as_posix()
    rpath = f"{remote_new}/{rel}"
    ensure_dir(ftps, os.path.dirname(rpath))
    with lp.open("rb") as fh:
        ftps.storbinary(f"STOR {rpath}", fh)
    rsize = ftps.size(rpath)
    lsize = lp.stat().st_size
    if rsize != lsize:
        raise RuntimeError(f"Size mismatch for {rpath}: remote={rsize}, local={lsize}")

ftps.cwd("/public_html")
if dir_exists(ftps, remote_live):
    ftps.cwd("/public_html")
    ftps.rename(remote_live, remote_old)
ftps.rename(remote_new, remote_live)
if dir_exists(ftps, remote_old):
    rm_tree(ftps, remote_old)
    ftps.rmd(remote_old)

ftps.quit()
print("Atomic swap /public_html/linux.new -> /public_html/linux complete.")
PYEOF

echo "== Verifying live HTTPS endpoints & GPG signatures across all 4 repository families"
VERIFY_TMP="$(mktemp -d)"
trap 'rm -rf "$VERIFY_TMP"' EXIT

curl -fsS "$URLBASE/apt/dists/stable/InRelease" | gpg --batch --verify 2>/dev/null && echo "  [OK] APT InRelease clearsignature verified"
curl -fsS "$URLBASE/apt/dists/stable/Release" -o "$VERIFY_TMP/Release"
curl -fsS "$URLBASE/apt/dists/stable/Release.gpg" | gpg --batch --verify - "$VERIFY_TMP/Release" 2>/dev/null && echo "  [OK] APT Release.gpg detached signature verified"

curl -fsS "$URLBASE/rpm/repodata/repomd.xml" -o "$VERIFY_TMP/repomd.xml"
curl -fsS "$URLBASE/rpm/repodata/repomd.xml.asc" | gpg --batch --verify - "$VERIFY_TMP/repomd.xml" 2>/dev/null && echo "  [OK] RPM repomd.xml.asc signature verified"

curl -fsS "$URLBASE/arch/x86_64/wolfbasic.db" -o "$VERIFY_TMP/wolfbasic.db"
curl -fsS "$URLBASE/arch/x86_64/wolfbasic.db.sig" | gpg --batch --verify - "$VERIFY_TMP/wolfbasic.db" 2>/dev/null && echo "  [OK] Pacman wolfbasic.db.sig database signature verified"

curl -fsS "$URLBASE/aur/wolfbasic-bin.tar.gz" -o "$VERIFY_TMP/wolfbasic-bin.tar.gz"
curl -fsS "$URLBASE/aur/wolfbasic-bin.tar.gz.sig" | gpg --batch --verify - "$VERIFY_TMP/wolfbasic-bin.tar.gz" 2>/dev/null && echo "  [OK] AUR wolfbasic-bin.tar.gz.sig bundle signature verified"

curl -fsS "$URLBASE/SHA256SUMS" -o "$VERIFY_TMP/SHA256SUMS"
curl -fsS "$URLBASE/SHA256SUMS.asc" | gpg --batch --verify - "$VERIFY_TMP/SHA256SUMS" 2>/dev/null && echo "  [OK] Repository SHA256SUMS.asc signature verified"

for u in setup.sh wolfbasic.repo wolfbasic-archive-key.asc wolfbasic-archive-keyring.gpg \
         SHA256SUMS SHA256SUMS.asc \
         "apt/pool/main/$DEB_NAME" "rpm/$RPM_NAME" "rpm/repodata/repomd.xml.key" \
         "arch/x86_64/$ARCH_NAME" "arch/x86_64/${ARCH_NAME}.sig" "arch/x86_64/wolfbasic.db" \
         aur/PKGBUILD aur/wolfbasic-bin.tar.gz aur/wolfbasic-bin.tar.gz.sig; do
    code="$(curl -sI -o /dev/null -w '%{http_code}' "$URLBASE/$u")"
    printf '  %-58s HTTP %s\n' "$u" "$code"
    [[ "$code" == "200" ]] || { echo "Expected HTTP 200 for $URLBASE/$u" >&2; exit 1; }
done

echo "LINUX REPOSITORIES PUBLISHED & VERIFIED: $VERSION"
