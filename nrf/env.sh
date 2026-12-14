# Sourced by the nrf/*.sh scripts. Sets up the tools on any Linux distribution.
#
# With Nix:    re-runs the script inside the pinned shell from nrf/flake.nix.
# Without Nix: uses Python 3 from the system with a private venv (nrf/.venv), and,
#              for builds, a pinned Rust toolchain from rustup.
# NRF_NO_NIX=1 forces the second path.

NRF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(dirname "$NRF")"
NRF_NIGHTLY="nightly-2026-12-13"   # keep equal to nrf/flake.nix
NRF_STABLE_TC="1.100.1"

die() { echo "ERROR: $*" >&2; exit 1; }

# nrf_enter SHELL_ATTR SCRIPT ARGS...  (sets PY)
nrf_enter() {
  local attr="$1" script="$2"; shift 2
  if [ -n "${IN_NRF_DEVSHELL:-}" ]; then PY=python3; return; fi
  if [ -z "${NRF_NO_NIX:-}" ] && command -v nix >/dev/null 2>&1; then
    # The Nix shell breaks if started from a path with spaces, so start it from REPO.
    cd "$REPO" && exec nix develop "path:$NRF#$attr" -c "$script" "$@"
  fi
  local venv="$NRF/.venv"
  if ! "$venv/bin/python3" -c 'import serial, capstone' 2>/dev/null; then
    command -v python3 >/dev/null || die "Install Python 3 (package python3)."
    echo "Setting up the Python tools in nrf/.venv (one time)..."
    python3 -m venv "$venv" || die "Install the Python venv module (Debian/Ubuntu: python3-venv)."
    "$venv/bin/pip" install -q --disable-pip-version-check pyserial==3.5 capstone==5.0.7 || die "pip install failed. Check the internet connection."
  fi
  PY="$venv/bin/python3"
}

# nrf_rust TOOLCHAIN  (without Nix only; sets RUSTUP_TOOLCHAIN and NM)
nrf_rust() {
  NM=nm
  [ -n "${IN_NRF_DEVSHELL:-}" ] && return
  command -v rustup >/dev/null || die "Install rustup from https://rustup.rs (or your distribution's rustup package)."
  command -v cc >/dev/null || die "Install a C compiler (Debian/Ubuntu: build-essential, Fedora: gcc)."
  if ! rustup run "$1" rustc --print sysroot >/dev/null 2>&1 ||
     ! rustup component list --toolchain "$1" --installed 2>/dev/null | grep -q '^llvm-tools'; then
    echo "Installing Rust $1 (one time)..."
    rustup toolchain install "$1" --profile minimal --target thumbv7em-none-eabi \
      --component rust-src --component llvm-tools || die "rustup failed."
  fi
  export RUSTUP_TOOLCHAIN="$1"
  NM="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-nm"
}
