#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
stage="$root/src-tauri/target/muso-linux"
revision=d490d81342b2b09aa3c2474c75dece2cf925b452
host=$(rustc -vV | sed -n 's/^host: //p')
case "$host" in
  *-unknown-linux-gnu) ;;
  *) echo "Muso requires a native Linux GNU build host (got $host)." >&2; exit 1 ;;
esac

mkdir -p "$stage/bin"
source_dir=$(mktemp -d "$stage/source.XXXXXXXX")
trap 'rm -rf -- "$source_dir"' EXIT

# Public Muso 0.1.54 is the base of the locally tested desktop-control version 0.1.62.
git -C "$source_dir" init --quiet
git -C "$source_dir" fetch --quiet --depth=1 https://github.com/Hubertoink/Muso.git "$revision"
git -C "$source_dir" -c advice.detachedHead=false checkout --quiet --detach "$revision"
git -C "$source_dir" apply "$root/src-tauri/linux/muso-control.patch"

# Keep cargo artifacts across builds, independently of the disposable checkout.
export CARGO_TARGET_DIR="${MUSO_CARGO_TARGET_DIR:-${CARGO_TARGET_DIR:-$stage/cargo}}"
case "$CARGO_TARGET_DIR" in /*) ;; *) CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR" ;; esac
cargo build --locked --release --target "$host" --features tauri/custom-protocol \
  --manifest-path "$source_dir/src-tauri/Cargo.toml"
install -m 755 "$CARGO_TARGET_DIR/$host/release/muso" "$stage/bin/dashbo-muso-$host"
install -m 644 "$source_dir/LICENSE" "$stage/bin/Muso-LICENSE"
