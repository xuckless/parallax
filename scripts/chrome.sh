#!/usr/bin/env bash
# The headless Chromium every web check drives: CHROMIUM names the browser (default chromium-browser), the arguments
# are its own. exec, so $! and kill reach the browser itself.
# --enable-unsafe-swiftshader: a CI runner has no GPU, and since Chrome 159 the CPU's WebGL2 (SwiftShader) is no longer
# handed out without it. "Unsafe" is about hostile pages: these load only the build served on 127.0.0.1.
exec "${CHROMIUM:-chromium-browser}" --headless=new --enable-unsafe-swiftshader "$@"
