#!/usr/bin/env bash
# Compatibility wrapper: the current fast tier is check.sh fast (changed
# crates' library tests). The honest full gate remains gate.sh.
exec "$(dirname "$0")/check.sh" fast
