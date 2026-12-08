#!/usr/bin/env bash
# Installs neoc, neocloud or both from a GitHub release, after checking each download against the release's SHA256SUMS.
#
#   curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash -s -- neoc neocloud
#
# Arguments: the binaries to install, `neoc` and/or `neocloud` (default: neoc).
# Platforms: the release targets, Linux x86_64 and arm64 (glibc 2.35 or later) and macOS arm64 (not Intel Macs: decision 039). On Windows,
# use install.ps1 (neoc only).
#
# Environment variables:
#   NEOC_INSTALL_DIR  where to install (default: ~/.neoc/bin)
#   NEOC_VERSION      the release to install, such as v0.3.0 or 0.3.0 (default: the latest release)

set -euo pipefail

REPO="flying-dice/neoc"
INSTALL_DIR="${NEOC_INSTALL_DIR:-$HOME/.neoc/bin}"
VERSION="${NEOC_VERSION:-latest}"

fail() {
    echo "error: $*" >&2
    exit 1
}

# The release target this machine runs: the suffix of the release's asset names.
detect_target() {
    local os arch
    os="$(uname -s)"
    arch="$(uname -m)"
    case "$arch" in
        x86_64 | amd64) arch="x86_64" ;;
        aarch64 | arm64) arch="aarch64" ;;
        *) fail "unsupported architecture: $arch (releases ship x86_64 and arm64)" ;;
    esac
    case "$os" in
        Linux) echo "$arch-unknown-linux-gnu" ;;
        Darwin)
            # a shell run under Rosetta on an Apple silicon Mac reports x86_64; the hardware is still arm64
            if [ "$arch" = "x86_64" ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = "1" ]; then
                arch="aarch64"
            fi
            [ "$arch" = "aarch64" ] ||
                fail "Intel Macs (x86_64 macOS) are not supported: releases ship macOS arm64 only (Lute v1.0.0 has no Intel macOS binary)"
            echo "$arch-apple-darwin"
            ;;
        *) fail "unsupported OS: $os (releases ship Linux and macOS binaries; on Windows use install.ps1)" ;;
    esac
}

resolve_version() {
    local tag
    if [ "$VERSION" != "latest" ]; then
        echo "v${VERSION#v}"
        return
    fi
    tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" |
        sed -nE 's/.*"tag_name": *"([^"]+)".*/\1/p' | head -n 1)"
    [ -n "$tag" ] || fail "could not resolve the latest release of $REPO"
    echo "$tag"
}

sha256() {
    if command -v sha256sum > /dev/null; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum > /dev/null; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        fail "neither sha256sum nor shasum is installed, so the download cannot be checked"
    fi
}

main() {
    local binaries=("$@") target version base binary asset expected actual
    [ ${#binaries[@]} -gt 0 ] || binaries=(neoc)
    for binary in "${binaries[@]}"; do
        case "$binary" in
            neoc | neocloud) ;;
            *) fail "unknown binary: $binary (choose neoc and/or neocloud)" ;;
        esac
    done

    target="$(detect_target)"
    version="$(resolve_version)"
    base="https://github.com/$REPO/releases/download/$version"
    echo "Installing ${binaries[*]} $version for $target into $INSTALL_DIR"

    tmp="$(mktemp -d)"   # global: the EXIT trap runs after main returns
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" || fail "release $version not found (no $base/SHA256SUMS)"

    mkdir -p "$INSTALL_DIR"
    for binary in "${binaries[@]}"; do
        asset="$binary-$target"
        expected="$(awk -v f="$asset" '$2 == f || $2 == "*" f {print $1}' "$tmp/SHA256SUMS")"
        [ -n "$expected" ] || fail "release $version has no $asset"
        curl -fsSL "$base/$asset" -o "$tmp/$asset" || fail "download of $base/$asset failed"
        actual="$(sha256 "$tmp/$asset")"
        [ "$expected" = "$actual" ] || fail "checksum mismatch for $asset: expected $expected, got $actual"
        chmod +x "$tmp/$asset"
        mv "$tmp/$asset" "$INSTALL_DIR/$binary"
        echo "  $INSTALL_DIR/$binary: $("$INSTALL_DIR/$binary" --version | head -n 1)"
    done

    case ":$PATH:" in
        *":$INSTALL_DIR:"*) ;;
        *)
            echo ""
            echo "$INSTALL_DIR is not on your PATH. Add it, for example in your shell profile:"
            echo "  export PATH=\"$INSTALL_DIR:\$PATH\""
            ;;
    esac
}

main "$@"
