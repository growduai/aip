#!/bin/sh
set -eu
self=$0
if [ -L "$self" ]; then self=$(readlink "$self"); fi
base=$(cd "$(dirname "$self")/.." && pwd -P)
unset PYTHONPATH PYTHONUSERBASE PYTHONSTARTUP PYTHONEXECUTABLE __PYVENV_LAUNCHER__
export PYTHONHOME="$base" PYTHONNOUSERSITE=1 PYTHONDONTWRITEBYTECODE=1
export PATH="$base/bin:$PATH"
exec "$base/bin/aip-core" "$@"
