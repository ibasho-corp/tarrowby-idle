#!/usr/bin/env bash
# Sets up a Linux machine, a dev container or a cloud agent's container to
# build this project: the C linker, pkg-config and the system libraries the
# engine's backend links and opens, then rustup and the Rust that
# rust-toolchain.toml pins, with the web target. `shuyi doctor` checks the
# same list. In a git checkout with a scripts/git-hooks folder, it also sets
# git's hooks to it, unless the clone has hooks of the developer's, which it
# keeps and names. Safe to run again: what is there is left alone.
#
# Run it as `bash scripts/setup-linux.sh`, as root or as a user with sudo.

set -euo pipefail
cd "$(dirname "$0")/.."

# The packages, in doctor's order: the C linker, pkg-config, ALSA and
# libudev to build; X11, XInput, xkbcommon and GL to open a window.
APT="build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxi-dev libxkbcommon-dev libgl1-mesa-dev"
DNF="gcc pkgconf-pkg-config alsa-lib-devel systemd-devel libX11-devel libXi-devel libxkbcommon-devel mesa-libGL-devel"
PACMAN="base-devel pkgconf alsa-lib systemd-libs libx11 libxi libxkbcommon libglvnd"

did=()

# Runs the package manager as root: directly, or through sudo.
as_root() {
  if [ "$(id -u)" = 0 ]; then
    "$@"
  elif command -v sudo > /dev/null; then
    sudo "$@"
  else
    echo "setup-linux: installing packages needs root: run this script as root, or install sudo" >&2
    exit 1
  fi
}

if command -v apt-get > /dev/null; then
  manager=apt
  has() { dpkg-query -W -f '${Status}' "$1" 2> /dev/null | grep -q 'install ok installed'; }
  # apt retries each download for 481 seconds (`Acquire::Retries=20`,
  # on apt 2.3.7 and later; engine ticket 4235), and the install is tried
  # again 15, 30, then 60 seconds apart, 405 seconds in all over nine
  # tries: an older apt retries without waiting (SteamRT's sniper has
  # apt 2.2), and at a new container's first boot the image's own
  # start-up work can touch apt's cache while it downloads (engine ticket
  # 2094). A source that fails the update, such as the runner image's
  # packages.microsoft.com (engine ticket 3952), only warns: apt still
  # refreshed the others, and the install says what is really missing.
  add() {
    local try=1 waits=(15 30 60 60 60 60 60 60)
    while true; do
      as_root apt-get -o Acquire::Retries=20 update ||
        echo "setup-linux: apt-get update failed for some source (above); installing from the lists it could refresh" >&2
      if as_root env DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::Retries=20 install -y --no-install-recommends "$@"; then
        return 0
      fi
      if [ "$try" -gt "${#waits[@]}" ]; then
        break
      fi
      echo "setup-linux: apt-get failed on try $try; trying again in ${waits[$((try - 1))]} s" >&2
      sleep "${waits[$((try - 1))]}"
      try=$((try + 1))
    done
    echo "setup-linux: apt-get failed $try times. Run this again by hand once the network is back and nothing else is installing:" >&2
    echo "  bash scripts/setup-linux.sh" >&2
    exit 1
  }
  packages=$APT
elif command -v dnf > /dev/null; then
  manager=dnf
  has() { rpm -q "$1" > /dev/null 2>&1; }
  add() { as_root dnf install -y "$@"; }
  packages=$DNF
elif command -v pacman > /dev/null; then
  manager=pacman
  has() { pacman -Q "$1" > /dev/null 2>&1; }
  # With the databases synced and the system upgraded with them, as Arch
  # installs (`-Sy` alone is a partial upgrade); a bare image has none.
  add() { as_root pacman -Syu --needed --noconfirm "$@"; }
  packages=$PACMAN
else
  echo "setup-linux: found none of apt-get, dnf and pacman. Install these with your package manager:" >&2
  echo "  apt:    $APT" >&2
  echo "  dnf:    $DNF" >&2
  echo "  pacman: $PACMAN" >&2
  exit 1
fi

# Installs those of its arguments that aren't installed.
install_missing() {
  local missing=()
  for package in "$@"; do
    has "$package" || missing+=("$package")
  done
  if [ ${#missing[@]} -gt 0 ]; then
    add "${missing[@]}"
    did+=("installed with $manager: ${missing[*]}")
  fi
}

# shellcheck disable=SC2086 # one word a package
install_missing $packages

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup > /dev/null; then
  # Fedora's curl-minimal gives `curl` under another package's name.
  needed=(ca-certificates)
  command -v curl > /dev/null || needed+=(curl)
  install_missing "${needed[@]}"
  # Retried for 400 seconds after any error, so a runner's network blip
  # doesn't fail the job.
  curl --proto '=https' --tlsv1.2 -sSf --retry 40 --retry-delay 10 --retry-all-errors \
    https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none
  did+=("installed rustup in $HOME/.cargo")
fi

# The Rust rust-toolchain.toml pins, with its components: rustup 1.28 and
# later install it with `rustup toolchain install`, older ones on
# `rustup show`. scripts/install-rust.sh tries again through a network
# blip (ticket 4231).
before=$(rustup toolchain list)
version=$(rustup --version 2> /dev/null)
version=${version#rustup }
version=${version%% *}
if [ "$(printf '%s\n' 1.28.0 "$version" | sort -V | head -n 1)" = 1.28.0 ]; then
  bash scripts/install-rust.sh toolchain install --no-self-update
else
  rustup show
fi
[ "$before" = "$(rustup toolchain list)" ] || did+=("installed the Rust rust-toolchain.toml pins")
if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  bash scripts/install-rust.sh target add wasm32-unknown-unknown
  did+=("added the web target, wasm32-unknown-unknown")
fi

# The project's git hooks (engine ticket 2054; the engine's pre-push hook runs
# its fast gates): only in a git checkout that has them, and never on CI,
# which runs every gate itself. The rule `shuyi repos` and `shuyi doctor`
# keep too (engine ticket 3975): a path already set is left; so is one
# naming another folder, the developer's; unset, it is set only when git's
# own hooks folder (`--git-path`: in a linked worktree, the main
# checkout's) holds no hook of the developer's, a file not ending in
# `.sample`.
kept=
if [ -d scripts/git-hooks ] && [ -z "${CI:-}" ] && command -v git > /dev/null &&
  git rev-parse --is-inside-work-tree > /dev/null 2>&1; then
  hooks_path=$(git config core.hooksPath || true)
  hooks_dir=$(git rev-parse --git-path hooks)
  if [ -n "$hooks_path" ]; then
    # `/` stays a path of the developer's: only the test strips slashes,
    # every trailing one, as git reads `scripts/git-hooks//` too.
    bare=$hooks_path
    while [ "$bare" != "${bare%/}" ]; do bare=${bare%/}; done
    case "$bare" in
      scripts/git-hooks | */scripts/git-hooks) ;;
      *) kept="core.hooksPath is $hooks_path, the developer's" ;;
    esac
  elif [ -d "$hooks_dir" ] && ! { [ -r "$hooks_dir" ] && [ -x "$hooks_dir" ]; }; then
    kept="core.hooksPath is unset and git's hooks folder can't be read, so it may hold the developer's hooks"
  else
    # Hidden files too, sorted by bytes as `shuyi repos` and `doctor` do.
    own=$(for hook in "$hooks_dir"/* "$hooks_dir"/.[!.]* "$hooks_dir"/..?*; do
      if [ -f "$hook" ] && [ "${hook%.sample}" = "$hook" ]; then basename "$hook"; fi
    done | LC_ALL=C sort | paste -sd, - | sed 's/,/, /g')
    if [ -n "$own" ]; then
      kept="core.hooksPath is unset and git's hooks folder has the developer's hooks ($own)"
    else
      git config core.hooksPath scripts/git-hooks
      did+=("set git's hooks to scripts/git-hooks")
    fi
  fi
fi

if [ -n "${GITHUB_PATH:-}" ]; then
  echo "$HOME/.cargo/bin" >> "$GITHUB_PATH"
fi

echo
if [ ${#did[@]} -eq 0 ]; then
  echo "setup-linux: everything was there already."
else
  echo "setup-linux: done."
  printf '  %s\n' "${did[@]}"
fi
# In the words `shuyi doctor` uses.
if [ -n "$kept" ]; then
  echo "setup-linux: git's hooks: $kept: kept, so the game's hooks in scripts/git-hooks don't run there. To run them, copy those hooks into scripts/git-hooks, combining any of the same name with the game's and leaving the folder they came from, which other clones may share; then point core.hooksPath at it"
  # A project whose own pre-push guards the remote (the engine's refuses a
  # forced update and the deletion of main) loses that guard too.
  if [ -f scripts/git-hooks/pre-push ]; then
    echo "setup-linux: warning: so does scripts/git-hooks/pre-push: a push from this clone is no longer refused for a forced update or for deleting main, unless your own pre-push does so."
  fi
fi
echo "Next: open a new shell or run \`. \"\$HOME/.cargo/env\"\`, then \`cargo shuyi doctor\`."
