#!/usr/bin/env bash
# Compatibility wrapper: the fast gate lives in gate.sh (engine crates, the
# round trip in RHEO_FAST mode, no process-spawning integration suites).
exec "$(dirname "$0")/gate.sh" fast
