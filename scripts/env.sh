#!/bin/bash
# Source from the project root. The local toolchain is optional.
if [[ -x "$PWD/.tools/rust/bin/cargo" ]]; then
    export PATH="$PWD/.tools/rust/bin:$PATH"
    export CARGO_HOME="$PWD/.tools/cargo"
    export DYLD_FALLBACK_LIBRARY_PATH="$PWD/.tools/rust/lib:${DYLD_FALLBACK_LIBRARY_PATH:-/usr/local/lib:/usr/lib}"
fi
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
