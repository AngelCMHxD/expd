#!/usr/bin/env bash
set -euo pipefail

REPO="AngelCMHxD/expd"
PREFIX="${PREFIX:-$HOME/.local}"
VERSION="${EXPD_VERSION:-}"
FORCE_APPIMAGE="${EXPD_APPIMAGE:-0}"

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
    C_RESET=$'\033[0m'
    C_BOLD=$'\033[1m'
    C_DIM=$'\033[2m'
    C_ACCENT=$'\033[1;35m'
    C_BLUE=$'\033[1;34m'
    C_GREEN=$'\033[1;32m'
    C_YELLOW=$'\033[1;33m'
    C_RED=$'\033[1;31m'
else
    C_RESET="" C_BOLD="" C_DIM="" C_ACCENT="" C_BLUE="" C_GREEN="" C_YELLOW="" C_RED=""
fi

banner() {
    printf '%s' "$C_ACCENT"
    cat << 'EOF'
                      _
                     | |
   _____  ___ __   __| |
  / _ \ \/ / '_ \ / _` |
 |  __/>  <| |_) | (_| |
  \___/_/\_\ .__/ \__,_|
           | |
           |_|
EOF
    printf '%s  %sLightweight Wayland desktop shell installer%s\n\n' "$C_RESET" "$C_DIM" "$C_RESET"
}

info() { printf '%s▸%s %s\n' "$C_BLUE" "$C_RESET" "$*"; }
ok()   { printf '%s✓%s %s\n' "$C_GREEN" "$C_RESET" "$*"; }
warn() { printf '%s!%s %s%s%s\n' "$C_YELLOW" "$C_RESET" "$C_YELLOW" "$*" "$C_RESET" >&2; }
err()  { printf '%s✗%s %serror:%s %s\n' "$C_RED" "$C_RESET" "$C_RED" "$C_RESET" "$*" >&2; exit 1; }

banner

need() {
    command -v "$1" >/dev/null 2>&1 || err "missing required command: $1"
}

need curl
need tar
need install

ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)  ARCH="x86_64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    *) err "unsupported architecture: $ARCH" ;;
esac

DISTRO="other"
DISTRO_VER=""
if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    DISTRO_VER="${VERSION_ID:-}"
    ID_ALL=" $(printf '%s %s' "${ID:-}" "${ID_LIKE:-}" | tr '[:upper:]' '[:lower:]') "
    case "$ID_ALL" in
        *" arch "*|*" cachyos "*|*" endeavouros "*|*" manjaro "*|*" garuda "*|*" artix "*) DISTRO="arch" ;;
        *" fedora "*) DISTRO="fedora" ;;
        *" ubuntu "*|*" pop "*|*" linuxmint "*|*" elementary "*|*" zorin "*) DISTRO="ubuntu" ;;
        *" debian "*) DISTRO="debian" ;;
        *" opensuse"*|*" suse "*) DISTRO="opensuse" ;;
    esac
fi

if [ -z "$VERSION" ]; then
    info "Resolving latest expd release..."
    # Follow redirect on /releases/latest to avoid GitHub API rate limits
    LATEST_URL="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest" || true)"
    case "$LATEST_URL" in
        */releases/tag/*) VERSION="${LATEST_URL##*/releases/tag/}" ;;
    esac
    if [ -z "$VERSION" ]; then
        VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
            | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"
    fi
    [ -n "$VERSION" ] || err "could not determine latest release tag from GitHub"
fi

TARGET=""
USE_APPIMAGE=0
if [ "$FORCE_APPIMAGE" = "1" ]; then
    [ "$ARCH" = "x86_64" ] || err "AppImage is only available for x86_64 (detected: $ARCH)"
    USE_APPIMAGE=1
elif [ "$ARCH" = "x86_64" ]; then
    case "$DISTRO" in
        arch)     TARGET="arch-x86_64" ;;
        fedora)   TARGET="fedora-x86_64" ;;
        ubuntu)
            UBUNTU_MAJOR="${DISTRO_VER%%.*}"
            if [ -n "$UBUNTU_MAJOR" ] && [ "$UBUNTU_MAJOR" -ge 26 ] 2>/dev/null; then
                TARGET="ubuntu-26.04-x86_64"
            else
                # Ubuntu 24.04 and older ship Qt < 6.5 (no QtQuick.Effects); use portable AppImage
                USE_APPIMAGE=1
            fi
            ;;
        debian)   TARGET="debian-trixie-x86_64" ;;
        opensuse) TARGET="opensuse-tumbleweed-x86_64" ;;
        *)        USE_APPIMAGE=1 ;;
    esac
elif [ "$ARCH" = "arm64" ]; then
    TARGET="ubuntu-26.04-arm64"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"

verify_checksum() {
    local asset="$1"
    if ! command -v sha256sum >/dev/null 2>&1; then
        return 0
    fi
    if curl -fsSL -o "${TMPDIR}/SHA256SUMS.txt" "${BASE_URL}/SHA256SUMS.txt" 2>/dev/null; then
        local expected
        expected="$(awk -v f="$asset" '$2 == f || $2 == ("*" f) { print $1; exit }' "${TMPDIR}/SHA256SUMS.txt")"
        if [ -n "$expected" ]; then
            local actual
            actual="$(sha256sum "${TMPDIR}/${asset}" | awk '{ print $1 }')"
            if [ "$expected" != "$actual" ]; then
                err "SHA-256 checksum mismatch for ${asset} (expected ${expected}, got ${actual})"
            fi
            ok "Verified SHA-256 checksum"
        fi
    fi
}

install_completions_from_dir() {
    local comp_dir="$1"
    [ -d "$comp_dir" ] || return 0
    mkdir -p "${PREFIX}/share/expd/completions"
    cp -f "${comp_dir}"/* "${PREFIX}/share/expd/completions/" 2>/dev/null || true

    if [ -f "${comp_dir}/expd.fish" ] && command -v fish >/dev/null 2>&1; then
        install -Dm644 "${comp_dir}/expd.fish" \
            "${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions/expd.fish"
    fi
    if [ -f "${comp_dir}/expd.bash" ]; then
        install -Dm644 "${comp_dir}/expd.bash" \
            "${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions/expd"
    fi
    if [ -f "${comp_dir}/_expd" ]; then
        install -Dm644 "${comp_dir}/_expd" \
            "${XDG_DATA_HOME:-$HOME/.local/share}/zsh/site-functions/_expd"
    fi
    ok "Installed shell completions (fish, bash, zsh)"
}

if [ "$USE_APPIMAGE" -eq 1 ]; then
    ASSET="expd-${VERSION}-x86_64.AppImage"
    info "Downloading portable AppImage (${ASSET})..."
    curl -fSL --progress-bar -o "${TMPDIR}/${ASSET}" "${BASE_URL}/${ASSET}"
    verify_checksum "$ASSET"
    install -Dm755 "${TMPDIR}/${ASSET}" "${PREFIX}/bin/expd"
else
    PKG="expd-${VERSION}-${TARGET}"
    ASSET="${PKG}.tar.gz"
    info "Downloading ${ASSET}..."
    curl -fSL --progress-bar -o "${TMPDIR}/${ASSET}" "${BASE_URL}/${ASSET}"
    verify_checksum "$ASSET"
    tar -C "$TMPDIR" -xzf "${TMPDIR}/${ASSET}"

    install -Dm755 "${TMPDIR}/${PKG}/expd" "${PREFIX}/bin/expd"
    mkdir -p "${PREFIX}/share/expd"
    rm -rf "${PREFIX}/share/expd/qml.new"
    cp -r "${TMPDIR}/${PKG}/qml" "${PREFIX}/share/expd/qml.new"
    rm -rf "${PREFIX}/share/expd/qml"
    mv "${PREFIX}/share/expd/qml.new" "${PREFIX}/share/expd/qml"

    install_completions_from_dir "${TMPDIR}/${PKG}/completions"

    # Check for missing runtime libraries or QML modules and offer to install them
    check_and_install_deps() {
        local missing_libs=""
        if command -v ldd >/dev/null 2>&1; then
            missing_libs="$(ldd "${PREFIX}/bin/expd" 2>/dev/null | awk '/not found/ { print $1 }' | sort -u || true)"
        fi

        local missing_qml=0
        if [ "$DISTRO" = "ubuntu" ] || [ "$DISTRO" = "debian" ]; then
            if ! find /usr/lib -maxdepth 4 -path '*/qt6/qml/QtQuick/Effects' 2>/dev/null | grep -q .; then
                missing_qml=1
            fi
        fi

        if [ -z "$missing_libs" ] && [ "$missing_qml" -eq 0 ] && [ "${EXPD_INSTALL_DEPS:-0}" != "1" ]; then
            ok "All runtime dependencies are present"
            return 0
        fi

        if [ -n "$missing_libs" ]; then
            warn "Missing shared libraries required by expd:"
            printf '  %s\n' $missing_libs >&2
        elif [ "$missing_qml" -eq 1 ]; then
            warn "Missing Qt6 QML runtime modules (QtQuick.Effects / QtQuick.Layouts / QtQuick.Controls)"
        fi

        local pm_label=""
        local -a dep_cmd=()
        case "$DISTRO" in
            arch)
                pm_label="pacman"
                dep_cmd=(pacman -S --needed --noconfirm qt6-base qt6-declarative qt6-svg layer-shell-qt pipewire libpulse pam libxkbcommon bzip2 xz ffmpeg)
                ;;
            fedora)
                pm_label="dnf"
                dep_cmd=(dnf install -y qt6-qtbase qt6-qtdeclarative qt6-qtsvg layer-shell-qt pipewire-libs pulseaudio-libs pam libxkbcommon bzip2-libs xz-libs libavformat-free libavcodec-free libswscale-free libavutil-free)
                ;;
            ubuntu|debian)
                pm_label="apt"
                dep_cmd=(apt-get install -y libqt6svg6 qml6-module-qtquick qml6-module-qtquick-layouts qml6-module-qtquick-controls qml6-module-qtquick-effects qml6-module-qtquick-window liblayershellqtinterface6 pipewire libpulse0 libxkbcommon0 libbz2-1.0 liblzma5 ffmpeg)
                ;;
            opensuse)
                pm_label="zypper"
                dep_cmd=(zypper --non-interactive install libQt6Core6 libQt6Quick6 libQt6Svg6 qt6-declarative-imports layer-shell-qt6 libpipewire-0_3-0 libpulse0 libxkbcommon0 libbz2-1 liblzma5 ffmpeg)
                ;;
        esac

        if [ "${#dep_cmd[@]}" -eq 0 ]; then
            if [ "$ARCH" = "x86_64" ]; then
                warn "Install the self-contained AppImage instead: curl -fsSL https://raw.githubusercontent.com/${REPO}/main/install.sh | EXPD_APPIMAGE=1 bash"
            fi
            return 0
        fi

        local do_install=0
        if [ "${EXPD_INSTALL_DEPS:-}" = "1" ]; then
            do_install=1
        elif [ "${EXPD_INSTALL_DEPS:-}" = "0" ]; then
            do_install=0
        elif [ -r /dev/tty ]; then
            local ans=""
            printf '%s?%s Install missing runtime dependencies via %s? [Y/n] ' "$C_BLUE" "$C_RESET" "$pm_label" > /dev/tty
            read -r ans < /dev/tty || ans="n"
            case "$ans" in
                ""|y|Y|yes|YES) do_install=1 ;;
            esac
        fi

        if [ "$do_install" -eq 1 ]; then
            local -a priv=()
            if [ "$(id -u)" -ne 0 ]; then
                if command -v sudo >/dev/null 2>&1; then
                    priv=(sudo)
                elif command -v doas >/dev/null 2>&1; then
                    priv=(doas)
                elif command -v pkexec >/dev/null 2>&1; then
                    priv=(pkexec)
                else
                    err "need root privileges (sudo/doas/pkexec) to install dependencies"
                fi
            fi
            info "Installing runtime dependencies via ${pm_label}..."
            if [ "$pm_label" = "apt" ]; then
                "${priv[@]}" apt-get update
            fi
            "${priv[@]}" "${dep_cmd[@]}"
            ok "Runtime dependencies installed"
        else
            warn "To install manually, run: sudo ${dep_cmd[*]}"
            if [ "$ARCH" = "x86_64" ]; then
                warn "Or install the self-contained AppImage: curl -fsSL https://raw.githubusercontent.com/${REPO}/main/install.sh | EXPD_APPIMAGE=1 bash"
            fi
        fi
    }

    check_and_install_deps
fi

printf '\n'
ok "${C_BOLD}Installed expd ${VERSION}${C_RESET}"
printf '  %sBinary:%s  %s/bin/expd\n' "$C_DIM" "$C_RESET" "$PREFIX"
if [ "$USE_APPIMAGE" -eq 0 ]; then
    printf '  %sQML:%s     %s/share/expd/qml\n' "$C_DIM" "$C_RESET" "$PREFIX"
fi
printf '  %sTarget:%s  %s (%s)\n' "$C_DIM" "$C_RESET" "$([ "$USE_APPIMAGE" -eq 1 ] && printf 'AppImage' || printf '%s' "$TARGET")" "$ARCH"

# Ensure ${PREFIX}/bin is on PATH for the user's shell(s)
BIN_DIR="${PREFIX}/bin"
case ":${PATH}:" in
    *":${BIN_DIR}:"*) ;;
    *)
        SHELL_NAME="$(basename "${SHELL:-sh}")"

        # Persist in Fish using universal fish_user_paths (takes effect in all Fish shells immediately)
        if command -v fish >/dev/null 2>&1; then
            if fish -c 'fish_add_path -U -- "$argv[1]"' -- "$BIN_DIR" 2>/dev/null; then
                ok "Added ${BIN_DIR} to Fish universal PATH (fish_user_paths)"
            fi
        fi

        # Persist in Bash / Zsh / POSIX profile
        UPDATED_POSIX=0
        for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
            if [ -f "$rc" ]; then
                ALREADY=0
                if grep -Fq "$BIN_DIR" "$rc"; then
                    ALREADY=1
                elif [ "$BIN_DIR" = "$HOME/.local/bin" ] && grep -Fq '$HOME/.local/bin' "$rc"; then
                    ALREADY=1
                fi
                if [ "$ALREADY" -eq 0 ]; then
                    printf '\n# Added by expd installer\nexport PATH="%s:$PATH"\n' "$BIN_DIR" >> "$rc"
                    ok "Added ${BIN_DIR} to ${rc}"
                fi
                UPDATED_POSIX=1
            fi
        done
        if [ "$UPDATED_POSIX" -eq 0 ] && [ "$SHELL_NAME" != "fish" ]; then
            if [ ! -f "$HOME/.profile" ] || ! grep -Fq "$BIN_DIR" "$HOME/.profile"; then
                printf '\n# Added by expd installer\nexport PATH="%s:$PATH"\n' "$BIN_DIR" >> "$HOME/.profile"
                ok "Added ${BIN_DIR} to ~/.profile"
            fi
        fi

        case "$SHELL_NAME" in
            fish)
                printf '\n%sRun `expd` to start, or `expd --help` to see all commands.%s\n' "$C_DIM" "$C_RESET"
                ;;
            *)
                printf '\n%sRestart your shell (or run: export PATH="%s:$PATH"), then run `expd`.%s\n' "$C_DIM" "$BIN_DIR" "$C_RESET"
                ;;
        esac
        ;;
esac

# Warn if another `expd` binary earlier in PATH shadows this installation
RESOLVED_EXPD="$(command -v expd 2>/dev/null || true)"
if [ -n "$RESOLVED_EXPD" ]; then
    INSTALLED_REAL="$(readlink -f "${PREFIX}/bin/expd" 2>/dev/null || printf '%s' "${PREFIX}/bin/expd")"
    RESOLVED_REAL="$(readlink -f "$RESOLVED_EXPD" 2>/dev/null || printf '%s' "$RESOLVED_EXPD")"
    if [ "$RESOLVED_REAL" != "$INSTALLED_REAL" ]; then
        warn "Another expd binary at ${RESOLVED_EXPD} shadows ${PREFIX}/bin/expd in PATH."
        warn "Remove ${RESOLVED_EXPD} or place ${PREFIX}/bin earlier in PATH so 'expd' runs this install."
    fi
fi

case ":${PATH}:" in
    *":${BIN_DIR}:"*)
        printf '\n%sRun `expd` to start, or `expd --help` to see all commands.%s\n' "$C_DIM" "$C_RESET"
        ;;
esac
