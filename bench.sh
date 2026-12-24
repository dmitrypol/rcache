#!/bin/bash
# Measures the current code: builds it optimized, starts a server on a free port, runs
# rcache-benchmark against it, saves the results and stops the server.
# Options go to rcache-benchmark, for example: ./bench.sh -c 100 -t set,get
set -euo pipefail
cd "$(dirname "$0")"

results_dir=tmp
results_file="$results_dir/bench-$(date +%Y-%m-%d_%H-%M-%S).txt"
server_output=$(mktemp)
server_pid=

stop_server() {
    if [ -n "$server_pid" ]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    rm -f "$server_output"
}
trap stop_server EXIT

cargo build --release --package server --package benchmark

target/release/rcache-server --port 0 >"$server_output" &
server_pid=$!

# The server prints its address once it is ready.
port=
while [ -z "$port" ]; do
    if ! kill -0 "$server_pid" 2>/dev/null; then
        echo "rcache-server did not start" >&2
        exit 1
    fi
    sleep 0.1
    port=$(sed -n 's/^Listening on 127\.0\.0\.1://p' "$server_output")
done

mkdir -p "$results_dir"
if ! target/release/rcache-benchmark --port "$port" "$@" | tee "$results_file"; then
    rm -f "$results_file"
    exit 1
fi
echo "Results saved to $results_file"
