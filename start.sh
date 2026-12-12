#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

cleanup() {
	trap - EXIT INT TERM
	if [[ -n "${BACKEND_PID:-}" ]]; then
		kill "$BACKEND_PID" 2>/dev/null || true
	fi
	if [[ -n "${FRONTEND_PID:-}" ]]; then
		kill "$FRONTEND_PID" 2>/dev/null || true
	fi
	wait 2>/dev/null || true
}

trap cleanup EXIT INT TERM

(
	cd "$ROOT_DIR/backend"
	ADMIN_USERNAME=admin ADMIN_PASSWORD=pass cargo r -- --book john --chap 1
) &
BACKEND_PID=$!

(
	cd "$ROOT_DIR/svkitfr"
	bun run dev
) &
FRONTEND_PID=$!

wait "$BACKEND_PID" "$FRONTEND_PID"
