#!/bin/sh
# Builds the workspace and copies the executables to the project root.
set -e
cd "$(dirname "$0")"

cargo build --workspace

for name in rcache-server rcache-cli rcache-benchmark; do
    # Remove the old copy first: macOS can kill a binary that was overwritten in place.
    rm -f "$name"
    cp "target/debug/$name" "$name"
done
