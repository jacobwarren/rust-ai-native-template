#!/bin/sh
set -eu

if [ "$(uname -s)" != Darwin ]; then
    printf '%s\n' 'This native GUI example runs on macOS.' >&2
    exit 1
fi

example=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$example/../.."
target_dir=${CARGO_TARGET_DIR:-target}
host=$(rustc --print host-tuple)
cargo build --locked -p starter-app --target "$host" --target-dir "$target_dir"

run_dir=$(mktemp -d "${TMPDIR:-/tmp}/starter-board-gui.XXXXXX")
app="$run_dir/Starter Board Example.app"
macos="$app/Contents/MacOS"
mkdir -p "$macos" "$target_dir/gui-swift-modules"
xcrun swiftc -parse-as-library -module-cache-path "$target_dir/gui-swift-modules" \
    "$example/BoardGUI.swift" -o "$macos/StarterBoard"
cp "$target_dir/$host/debug/starter-app" "$macos/starter-app"
cp "$example/Info.plist" "$app/Contents/Info.plist"
codesign --force --sign - "$app"
open -n "$app"
printf '%s\n' "$run_dir"
