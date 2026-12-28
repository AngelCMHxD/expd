#!/usr/bin/env bash
set -euo pipefail

REPO="AngelCMHxD/expd"
PREFIX="${PREFIX:-$HOME/.local}"
VERSION="${EXPD_VERSION:-}"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
err()  { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

need() {
    command -v "$1" >/dev/null 2>&1 || err "missing required command: $1"
}

need curl
need tar

ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)  ARCH="x86_64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    *) err "unsupported architecture: $ARCH" ;;
esac

DISTRO="other"
if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    ID_ALL="${ID:-} ${ID_LIKE:-}"
    case " $ID_ALL " in
        *" arch "*|*" cachyos "*|*" endeavouros "*|*" manjaro "*) DISTRO="arch" ;;
        *" fedora "*) DISTRO="fedora" ;;
        *" ubuntu "*|*" pop "*|*" linuxmint "*) DISTRO="ubuntu" ;;
        *" debian "*) DISTRO="debian" ;;
        *" opensuse"*|*" suse "*) DISTRO="opensuse" ;;
    esac
fi

if [ -z "$VERSION" ]; then
    info "Fetching latest expd release..."
    VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"
    [ -n "$VERSION" ] || err "could not determine latest release tag from GitHub"
fi

TARGET=""
USE_APPIMAGE=0
if [ "$ARCH" = "x86_64" ]; then
    case "$DISTRO" in
        arch)     TARGET="arch-x86_64" ;;
        fedora)   TARGET="fedora-x86_64" ;;
        ubuntu)   TARGET="ubuntu-24.04-x86_64" ;;
        debian)   TARGET="debian-trixie-x86_64" ;;
        opensuse) TARGET="opensuse-tumbleweed-x86_64" ;;
        *)        USE_APPIMAGE=1 ;;
    esac
elif [ "$ARCH" = "arm64" ]; then
    TARGET="ubuntu-24.04-arm64"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"

if [ "$USE_APPIMAGE" -eq 1 ]; then
    ASSET="expd-${VERSION}-x86_64.AppImage"
    info "Downloading portable AppImage (${ASSET})..."
    curl -fSL -o "${TMPDIR}/${ASSET}" "${BASE_URL}/${ASSET}"
    install -Dm755 "${TMPDIR}/${ASSET}" "${PREFIX}/bin/expd"
else
    PKG="expd-${VERSION}-${TARGET}"
    ASSET="${PKG}.tar.gz"
    info "Downloading ${ASSET}..."
    curl -fSL -o "${TMPDIR}/${ASSET}" "${BASE_URL}/${ASSET}"
    tar -C "$TMPDIR" -xzf "${TMPDIR}/${ASSET}"
    install -Dm755 "${TMPDIR}/${PKG}/expd" "${PREFIX}/bin/expd"
    mkdir -p "${PREFIX}/share/expd"
    rm -rf "${PREFIX}/share/expd/qml"
    cp -r "${TMPDIR}/${PKG}/qml" "${PREFIX}/share/expd/qml"

    # Install shell completions if present
    if [ -d "${TMPDIR}/${PKG}/completions" ]; then
        if [ -f "${TMPDIR}/${PKG}/completions/expd.fish" ] && command -v fish >/dev/null 2>&1; then
            install -Dm644 "${TMPDIR}/${PKG}/completions/expd.fish" \
                "${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions/expd.fish"
        fi
        if [ -f "${TMPDIR}/${PKG}/completions/expd.bash" ]; then
            install -Dm644 "${TMPDIR}/${PKG}/completions/expd.bash" \
                "${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions/expd"
        fi
        if [ -f "${TMPDIR}/${PKG}/completions/_expd" ]; then
            install -Dm644 "${TMPDIR}/${PKG}/completions/_expd" \
                "${XDG_DATA_HOME:-$HOME/.local/share}/zsh/site-functions/_expd"
        fi
    fi
fi

info "Installed expd ${VERSION} to ${PREFIX}/bin/expd"
case ":${PATH}:" in
    *":${PREFIX}/bin:"*) ;;
    *)
        if command -v fish >/dev/null 2>&1; then
            fish -c "fish_add_path -g '${PREFIX}/bin'" 2>/dev/null || true
        fi
        for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
            if [ -f "$rc" ] && ! grep -qs "${PREFIX}/bin" "$rc"; then
                printf '\n# Added by expd installer\nexport PATH="%s/bin:$PATH"\n' "$PREFIX" >> "$rc"
                info "Added ${PREFIX}/bin to ${rc}"
            fi
        done
        printf '\nRestart your shell (or run: export PATH="%s/bin:$PATH") to use `expd`.\n' "$PREFIX"
        ;;
esac
