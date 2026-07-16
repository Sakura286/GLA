#!/usr/bin/env bash
# GLA environment doctor. Read-only: reports toolchain versions against the
# repository pins and probes the Linux capture prerequisites needed by later
# phases. It never installs or changes anything.
#
# Exit status is non-zero if a required build tool is missing or a pinned
# version does not match. Runtime services remain warnings; PipeWire development
# metadata is required now that the Phase 3 Linux adapter is compiled.
set -u

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Pinned versions (source of truth: repository files).
pinned_flutter="$(tr -d '[:space:]' < "${repo_root}/.flutter-version" 2>/dev/null || true)"
pinned_rust="$(sed -n 's/^channel = "\(.*\)"/\1/p' "${repo_root}/rust-toolchain.toml" 2>/dev/null || true)"

# System-tool compatibility minimums (documented, not exact Ubuntu pins).
min_cmake="3.13"
min_ninja="1.10"
min_pipewire="1.2.0"

fail=0
warn=0

green() { printf '  \033[32mOK\033[0m    %s\n' "$1"; }
red()   { printf '  \033[31mFAIL\033[0m  %s\n' "$1"; fail=1; }
yellow(){ printf '  \033[33mWARN\033[0m  %s\n' "$1"; warn=1; }

have() { command -v "$1" >/dev/null 2>&1; }

# Compare dotted versions: returns 0 if $1 >= $2.
ver_ge() { [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" = "$2" ]; }

echo "GLA doctor — read-only toolchain and capability check"
echo

echo "Required build toolchain:"

# Flutter (exact pin)
if have flutter; then
  fv="$(flutter --version 2>/dev/null | sed -n '1s/.*Flutter \([0-9.]*\).*/\1/p')"
  if [ -n "$pinned_flutter" ] && [ "$fv" = "$pinned_flutter" ]; then
    green "flutter ${fv} (matches pin)"
  else
    red "flutter ${fv:-not found}; expected pinned ${pinned_flutter:-<unset>} (.flutter-version)"
  fi
else
  red "flutter missing (install pinned ${pinned_flutter:-stable} — see README)"
fi

# Dart (bundled with Flutter)
if have dart; then
  green "dart $(dart --version 2>&1 | sed -n 's/.*version: \([0-9.]*\).*/\1/p')"
else
  red "dart missing"
fi

# Rust (exact pin)
if have rustc; then
  rv="$(rustc --version 2>/dev/null | awk '{print $2}')"
  if [ -n "$pinned_rust" ] && [ "$rv" = "$pinned_rust" ]; then
    green "rustc ${rv} (matches pin)"
  else
    red "rustc ${rv:-not found}; expected pinned ${pinned_rust:-<unset>} (rust-toolchain.toml)"
  fi
else
  red "rustc missing"
fi
have cargo && green "cargo $(cargo --version | awk '{print $2}')" || red "cargo missing"
have rustfmt && green "rustfmt $(rustfmt --version | awk '{print $2}')" || red "rustfmt missing (cargo fmt)"
if cargo clippy --version >/dev/null 2>&1; then
  green "clippy $(cargo clippy --version | awk '{print $2}')"
else
  red "clippy missing (cargo clippy)"
fi

# System build tools: compatibility minimum + observed version.
if have clang; then green "clang $(clang --version | sed -n '1s/.*version \([0-9.]*\).*/\1/p')"; else red "clang missing"; fi
if have cmake; then
  cv="$(cmake --version | sed -n '1s/.*version \([0-9.]*\).*/\1/p')"
  ver_ge "$cv" "$min_cmake" && green "cmake ${cv} (>= ${min_cmake})" || red "cmake ${cv} < ${min_cmake}"
else red "cmake missing"; fi
if have ninja; then
  nv="$(ninja --version)"
  ver_ge "$nv" "$min_ninja" && green "ninja ${nv} (>= ${min_ninja})" || red "ninja ${nv} < ${min_ninja}"
else red "ninja missing"; fi
have pkg-config && green "pkg-config $(pkg-config --version)" || red "pkg-config missing"
have just && green "just $(just --version | awk '{print $2}')" || red "just missing"

# GTK 3 development files (Flutter Linux desktop).
if pkg-config --exists gtk+-3.0 2>/dev/null; then
  green "libgtk-3-dev $(pkg-config --modversion gtk+-3.0)"
else
  red "libgtk-3-dev missing (pkg-config gtk+-3.0)"
fi

# PipeWire development files (Phase 3 Linux adapter).
if pkg-config --exists libpipewire-0.3 libspa-0.2 2>/dev/null; then
  pwv="$(pkg-config --modversion libpipewire-0.3)"
  ver_ge "$pwv" "$min_pipewire" \
    && green "libpipewire-0.3-dev ${pwv} (>= ${min_pipewire}); libspa-0.2-dev present" \
    || red "libpipewire-0.3-dev ${pwv} < ${min_pipewire}"
else
  red "PipeWire development files missing (pkg-config libpipewire-0.3 libspa-0.2)"
fi

echo
echo "Linux capture prerequisites (used by later phases):"

# XDG Desktop Portal + interfaces.
if have gdbus; then
  portal_xml="$(gdbus introspect --session --dest org.freedesktop.portal.Desktop \
    --object-path /org/freedesktop/portal/desktop --xml 2>/dev/null || true)"
  if [ -n "$portal_xml" ]; then
    for iface in ScreenCast GlobalShortcuts Screenshot; do
      if printf '%s' "$portal_xml" | grep -q "org.freedesktop.portal.${iface}"; then
        green "portal interface ${iface}"
      else
        yellow "portal interface ${iface} not advertised"
      fi
    done
  else
    yellow "xdg-desktop-portal not reachable on the session bus"
  fi
else
  yellow "gdbus not available; cannot introspect portals"
fi

# PipeWire.
if have pipewire; then
  green "pipewire $(pipewire --version 2>&1 | sed -n 's/.*libpipewire \([0-9.]*\).*/\1/p' | head -n1)"
  pgrep -x pipewire >/dev/null 2>&1 && green "pipewire running" || yellow "pipewire not running"
else
  yellow "pipewire missing"
fi

# Secret Service (keyring) — used for API keys in Phase 7.
if have busctl && busctl --user list 2>/dev/null | grep -q org.freedesktop.secrets; then
  green "secret service (org.freedesktop.secrets) available"
else
  yellow "secret service not detected"
fi

echo
if [ "$fail" -ne 0 ]; then
  echo "doctor: FAIL — required build prerequisites are missing or mismatched."
  exit 1
fi
if [ "$warn" -ne 0 ]; then
  echo "doctor: OK (build ready) — with warnings on later-phase capture prerequisites."
  exit 0
fi
echo "doctor: OK — all checks passed."
