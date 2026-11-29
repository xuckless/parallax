// Ported from AccessKit/accesskit adapters/ios/tests/integration/main.rs @ 0977e030 (#839), moved to objc2 0.6.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// harness = false, so clippy's allow-expect-in-tests (clippy.toml) does not see this binary as a test.
#![allow(clippy::expect_used, reason = "a test binary")]

// UIKit exists only on iOS: elsewhere this test binary is empty.
#[cfg(target_os = "ios")]
mod flutter_oracle;
#[cfg(target_os = "ios")]
mod harness;
#[cfg(target_os = "ios")]
mod subclassing_adapter;
#[cfg(target_os = "ios")]
mod util;

#[cfg(target_os = "ios")]
fn main() -> std::process::ExitCode {
    harness::run(&[
        ("subclassing_adapter", subclassing_adapter::TESTS),
        ("flutter_oracle", flutter_oracle::TESTS),
    ])
}

#[cfg(not(target_os = "ios"))]
fn main() {}
