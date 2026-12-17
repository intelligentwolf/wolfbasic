#!/bin/bash
# Wolf Basic — add the IntelligentWolf Linux package repository and install Wolf Basic.
#
#   sudo bash -c "$(curl -fsSL https://wolfbasic.com/linux/setup.sh)"
#
# Supported: Debian, Ubuntu, Linux Mint (apt); Fedora, RHEL, Rocky, Alma (dnf);
# openSUSE (zypper); Arch Linux, Manjaro, EndeavourOS (pacman). 64-bit x86 (x86_64) only.
# Signing key fingerprint: D8EF1BDF3436E55C68BB90EA23B4CD5A2BF961F4
set -euo pipefail

BASE="https://wolfbasic.com/linux"
FPR="D8EF1BDF3436E55C68BB90EA23B4CD5A2BF961F4"

say() { printf '\033[1m%s\033[0m\n' "$*"; }
die() { printf '\033[31m%s\033[0m\n' "$*" >&2; exit 1; }

[ "$(id -u)" = 0 ] || die "Run this as root: sudo bash -c \"\$(curl -fsSL $BASE/setup.sh)\""
[ "$(uname -m)" = x86_64 ] || die "Wolf Basic binary packages require 64-bit x86 (x86_64); this machine is $(uname -m)."
command -v curl >/dev/null || die "curl is required."

. /etc/os-release
FAMILY=""
for id in ${ID:-} ${ID_LIKE:-}; do
    case "$id" in
        debian|ubuntu|linuxmint|pop)           FAMILY=apt; break ;;
        fedora|rhel|centos|rocky|almalinux)    FAMILY=dnf; break ;;
        opensuse*|suse|sles)                   FAMILY=zypper; break ;;
        arch|archlinux|manjaro|endeavouros)    FAMILY=pacman; break ;;
    esac
done
[ -n "$FAMILY" ] || die "No package repository for ${PRETTY_NAME:-this system}. Download the tarball from https://wolfbasic.com/#download instead."
say "Setting up Wolf Basic repository for ${PRETTY_NAME:-$ID} ($FAMILY)"

TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
curl -fsSL "$BASE/wolfbasic-archive-key.asc" -o "$TMP/key.asc"
if command -v gpg >/dev/null; then
    got="$(gpg --batch --with-colons --show-keys "$TMP/key.asc" 2>/dev/null | awk -F: '/^fpr/{print $10; exit}')" || true
    [ "$got" = "$FPR" ] || die "Downloaded signing key fingerprint '$got' does not match expected '$FPR'. Aborting."
fi

case "$FAMILY" in
apt)
    install -d -m 0755 /etc/apt/keyrings
    if command -v gpg >/dev/null; then
        gpg --batch --yes --dearmor -o /etc/apt/keyrings/wolfbasic.gpg "$TMP/key.asc"
    else
        curl -fsSL "$BASE/wolfbasic-archive-keyring.gpg" -o /etc/apt/keyrings/wolfbasic.gpg
    fi
    chmod 0644 /etc/apt/keyrings/wolfbasic.gpg
    cat > /etc/apt/sources.list.d/wolfbasic.sources <<EOF
Types: deb
URIs: $BASE/apt
Suites: stable
Components: main
Architectures: amd64
Signed-By: /etc/apt/keyrings/wolfbasic.gpg
EOF
    apt-get update
    apt-get install -y wolfbasic
    ;;
dnf)
    curl -fsSL "$BASE/wolfbasic.repo" -o /etc/yum.repos.d/wolfbasic.repo
    rpm --import "$TMP/key.asc"
    dnf install -y wolfbasic
    ;;
zypper)
    rpm --import "$TMP/key.asc"
    zypper --non-interactive removerepo wolfbasic >/dev/null 2>&1 || true
    zypper --non-interactive addrepo --refresh --check "$BASE/rpm" wolfbasic
    zypper --non-interactive --gpg-auto-import-keys refresh wolfbasic
    zypper --non-interactive install wolfbasic
    ;;
pacman)
    if [ ! -d /etc/pacman.d/gnupg ]; then
        pacman-key --init
    fi
    pacman-key --add "$TMP/key.asc"
    pacman-key --lsign-key "$FPR"
    if ! grep -q '^\[wolfbasic\]' /etc/pacman.conf; then
        cat >> /etc/pacman.conf <<'EOF'

[wolfbasic]
SigLevel = Required DatabaseRequired
Server = https://wolfbasic.com/linux/arch/$arch
EOF
    fi
    pacman -Syu --noconfirm --needed wolfbasic
    ;;
esac

say "Wolf Basic is installed. Launch Wolf Basic Studio from your app menu, or run: wolfbasic / wb"
