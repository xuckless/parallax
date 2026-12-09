// Ported from AccessKit/accesskit platforms/ios/src/util.rs @ accesskit_ios-v0.1.2 (c88605b9), moved to objc2 0.6.
// Dropped: the dlsym lookups of #729 (iOS 15 and 16 support); Parallax's minimum is iOS 17, which has every symbol.
// Copyright 2026 The AccessKit Authors. MIT OR Apache-2.0, see third_party/accesskit/ and third_party/accesskit/PORTED.md.

// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::Point;
use accesskit_consumer::NodeRef;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_ui_kit::{UIAccessibilityConvertFrameToScreenCoordinates, UICoordinateSpace, UIView};

pub(crate) fn from_cg_point(view: &UIView, node: &NodeRef, point: CGPoint) -> Option<Point> {
    let window = view.window()?;
    let screen_space = window.screen().coordinateSpace();
    let local_point = view.convertPoint_fromCoordinateSpace(point, &screen_space);
    let factor = view.contentScaleFactor();
    let point = Point::new(local_point.x * factor, local_point.y * factor);
    Some(node.transform().inverse() * point)
}

pub(crate) fn to_screen_rect(view: &UIView, rect: CGRect) -> CGRect {
    UIAccessibilityConvertFrameToScreenCoordinates(rect, view)
}

pub(crate) fn to_cg_rect(view: &UIView, rect: accesskit::Rect) -> CGRect {
    let raw_factor = view.contentScaleFactor();
    let factor = if raw_factor > 0.0 && raw_factor.is_finite() {
        raw_factor
    } else {
        1.0
    };
    let local_rect = CGRect {
        origin: CGPoint {
            x: rect.x0 / factor,
            y: rect.y0 / factor,
        },
        size: CGSize {
            width: rect.width() / factor,
            height: rect.height() / factor,
        },
    };
    to_screen_rect(view, local_rect)
}
