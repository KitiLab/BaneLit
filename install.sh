#!/bin/sh
set -eu

REPO="KitiLab/BaneLit"
PUBKEY="RWTqxBkPj/ULpKn0pS3oug1oUPbSAD8MgrbrYwU+zEqRzaf6uM1TrjWU"
INSTALL_ROOT="${HOME}/.banelit"
VERIFY_MODE="${BANELIT_VERIFY:-auto}"

if [ "${1:-}" = "--uninstall" ] || [ "${BANELIT_UNINSTALL:-}" = "1" ]; then
  if [ -d "$INSTALL_ROOT" ]; then
    rm -rf "$INSTALL_ROOT"
    echo "Removed $INSTALL_ROOT"
  else
    echo "BaneLit is not installed at $INSTALL_ROOT"
  fi
  exit 0
fi

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS" in
  Darwin) OS_NAME="darwin" ;;
  Linux)  OS_NAME="linux" ;;
  *) echo "error: unsupported OS: $OS" >&2; exit 1 ;;
esac
case "$ARCH" in
  x86_64|amd64) ARCH_NAME="amd64" ;;
  arm64|aarch64) ARCH_NAME="arm64" ;;
  *) echo "error: unsupported architecture: $ARCH" >&2; exit 1 ;;
esac
TARGET="${OS_NAME}-${ARCH_NAME}"

for cmd in curl tar; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "error: required tool '$cmd' not found" >&2
    exit 1
  fi
done

HAS_MINISIGN=0
if command -v minisign >/dev/null 2>&1; then
  HAS_MINISIGN=1
elif [ "$VERIFY_MODE" = "strict" ]; then
  echo "error: 'minisign' is required when BANELIT_VERIFY=strict" >&2
  exit 1
else
  echo "warning: minisign not found; falling back to SHA256 checksum verification (set BANELIT_VERIFY=strict to require minisign)" >&2
fi

if [ -n "${BANELIT_RELEASE_BASE_URL:-}" ]; then
  BASE_URL="${BANELIT_RELEASE_BASE_URL%/}"
  VERSION="${BANELIT_VERSION:-custom}"
else
  VERSION="${BANELIT_VERSION:-}"
  if [ -z "$VERSION" ]; then
    ATOM="$(curl -fsSL "https://github.com/${REPO}/releases.atom")" || {
      echo "error: failed to fetch https://github.com/${REPO}/releases.atom" >&2
      exit 1
    }
    VERSION="$(printf '%s' "$ATOM" | sed -n 's|.*releases/tag/\([^"]*\)".*|\1|p' | head -n 1)"
    if [ -z "$VERSION" ]; then
      echo "error: no releases found for ${REPO}" >&2
      exit 1
    fi
  fi
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

ARCHIVE="banelit-${VERSION}-${TARGET}.tar.gz"
TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

echo "Downloading BaneLit ${VERSION} (${TARGET})..."
curl -fsSL -o "${TMPDIR}/${ARCHIVE}" "${BASE_URL}/${ARCHIVE}" || {
  echo "error: failed to download ${BASE_URL}/${ARCHIVE}" >&2
  exit 1
}
curl -fsSL -o "${TMPDIR}/SHA256SUMS" "${BASE_URL}/SHA256SUMS" || {
  echo "error: failed to download ${BASE_URL}/SHA256SUMS" >&2
  exit 1
}

if [ "$HAS_MINISIGN" -eq 1 ]; then
  curl -fsSL -o "${TMPDIR}/SHA256SUMS.minisig" "${BASE_URL}/SHA256SUMS.minisig" || {
    echo "error: failed to download ${BASE_URL}/SHA256SUMS.minisig" >&2
    exit 1
  }
  echo "Verifying minisign signature..."
  minisign -Vm "${TMPDIR}/SHA256SUMS" -P "$PUBKEY" >/dev/null || {
    echo "error: minisign signature verification failed for SHA256SUMS" >&2
    exit 1
  }
fi

echo "Verifying SHA256 checksum..."
EXPECTED="$(awk -v f="$ARCHIVE" '{sub(/^\*/, "", $2); if ($2 == f) print $1}' "${TMPDIR}/SHA256SUMS")"
if [ -z "$EXPECTED" ]; then
  echo "error: ${ARCHIVE} not found in SHA256SUMS" >&2
  exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "${TMPDIR}/${ARCHIVE}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL="$(shasum -a 256 "${TMPDIR}/${ARCHIVE}" | awk '{print $1}')"
else
  echo "error: sha256sum or shasum is required" >&2
  exit 1
fi
if [ "$EXPECTED" != "$ACTUAL" ]; then
  echo "error: checksum mismatch for ${ARCHIVE} (expected $EXPECTED, got $ACTUAL)" >&2
  exit 1
fi

STAGE="${TMPDIR}/stage"
mkdir -p "$STAGE"
tar -xzf "${TMPDIR}/${ARCHIVE}" -C "$STAGE"

mkdir -p "${INSTALL_ROOT}/bin" "${INSTALL_ROOT}/fonts"
cp -f "${STAGE}/bin/banelit" "${INSTALL_ROOT}/bin/banelit.new"
cp -f "${STAGE}/bin/banelit-runtime" "${INSTALL_ROOT}/bin/banelit-runtime.new"
chmod +x "${INSTALL_ROOT}/bin/banelit.new" "${INSTALL_ROOT}/bin/banelit-runtime.new"
mv -f "${INSTALL_ROOT}/bin/banelit.new" "${INSTALL_ROOT}/bin/banelit"
mv -f "${INSTALL_ROOT}/bin/banelit-runtime.new" "${INSTALL_ROOT}/bin/banelit-runtime"
if [ -d "${STAGE}/fonts" ]; then
  cp -f "${STAGE}/fonts/"* "${INSTALL_ROOT}/fonts/"
fi

echo "Installed BaneLit ${VERSION} to ${INSTALL_ROOT}/bin"
echo "Add to PATH:"
echo "  export PATH=\"\$HOME/.banelit/bin:\$PATH\""
