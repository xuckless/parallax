//! The icon table: Lucide's drawings as SVG path data on a 24 x 24 grid, 2 px stroke, round caps and joins.
//!
//! Ported from lucide-icons/lucide icons/*.svg @ 2f44fd7ca3943a86f73de4416ab316c8261eb232 (one file per row, named in the comment).
//! Copyright (c) 2026 Lucide Icons and Contributors (ISC); icons derived from Feather: Copyright (c) 2013-present
//! Cole Bemis (MIT). See LICENSE-LUCIDE and third_party/lucide/PORTED.md. Path data is verbatim; `circle`, `ellipse`,
//! `rect`, `line`, `polyline` and `polygon` elements are written as the equal path (the only change).

use crate::IconData;

/// Every icon, sorted by name (lookup is a binary search). To add a row: name, then the SVG path strings in drawing
/// order, keeping the table sorted; add the same row to third_party/lucide/PORTED.md. Drawn on the 24 grid.
pub const ICONS: &[IconData] = &[
    // Status: lucide circle-exclamation-point.svg
    IconData {
        name: "alert-circle",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M12 8L12 12",
            "M12 16L12.01 16",
        ],
    },
    // Status: lucide triangle-exclamation-point.svg
    IconData {
        name: "alert-triangle",
        paths: &[
            "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3",
            "M12 9v4",
            "M12 17h.01",
        ],
    },
    // Navigation: lucide arrow-down.svg
    IconData {
        name: "arrow-down",
        paths: &["M12 5v14", "m19 12-7 7-7-7"],
    },
    // Navigation: lucide arrow-left.svg
    IconData {
        name: "arrow-left",
        paths: &["m12 19-7-7 7-7", "M19 12H5"],
    },
    // Navigation: lucide arrow-right.svg
    IconData {
        name: "arrow-right",
        paths: &["M5 12h14", "m12 5 7 7-7 7"],
    },
    // Navigation: lucide arrow-up.svg
    IconData {
        name: "arrow-up",
        paths: &["m5 12 7-7 7 7", "M12 19V5"],
    },
    // Comms and people: lucide at-sign.svg
    IconData {
        name: "at-sign",
        paths: &[
            "M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
            "M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8",
        ],
    },
    // Navigation: lucide chevrons-left.svg
    IconData {
        name: "back",
        paths: &["m11 17-5-5 5-5", "m18 17-5-5 5-5"],
    },
    // Files and objects: lucide battery.svg
    IconData {
        name: "battery",
        paths: &[
            "M22 14v-4",
            "M4 6h12a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2Z",
        ],
    },
    // Status: lucide bell.svg
    IconData {
        name: "bell",
        paths: &[
            "M10.268 21a2 2 0 0 0 3.464 0",
            "M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326",
        ],
    },
    // Status: lucide bell-off.svg
    IconData {
        name: "bell-off",
        paths: &[
            "M10.268 21a2 2 0 0 0 3.464 0",
            "M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742",
            "m2 2 20 20",
            "M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05",
        ],
    },
    // Files and objects: lucide bluetooth.svg
    IconData {
        name: "bluetooth",
        paths: &["m7 7 10 10-5 5V2l5 5L7 17"],
    },
    // Text: lucide bold.svg
    IconData {
        name: "bold",
        paths: &["M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h7a4 4 0 0 1 0 8"],
    },
    // Status: lucide bookmark.svg
    IconData {
        name: "bookmark",
        paths: &[
            "M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z",
        ],
    },
    // Files and objects: lucide calendar.svg
    IconData {
        name: "calendar",
        paths: &[
            "M8 2v3",
            "M16 2v3",
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
            "M3 9h18",
        ],
    },
    // Media: lucide camera.svg
    IconData {
        name: "camera",
        paths: &[
            "M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z",
            "M9 13a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
        ],
    },
    // Files and objects: lucide shopping-cart.svg
    IconData {
        name: "cart",
        paths: &[
            "m2.05 2.05 1.099-.028a1 1 0 0 1 1.008.815l2.69 14.347A1 1 0 0 0 7.83 18H18",
            "M4.563 5h16.435a1 1 0 0 1 .981 1.204l-1.026 6.226A2 2 0 0 1 18.962 14H6.25",
            "M16 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
            "M6 20a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
        ],
    },
    // Actions: lucide check.svg
    IconData {
        name: "check",
        paths: &["M20 6 9 17l-5-5"],
    },
    // Status: lucide circle-check.svg
    IconData {
        name: "check-circle",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "m16 9-5.5 5.5L8 12",
        ],
    },
    // Navigation: lucide chevron-down.svg
    IconData {
        name: "chevron-down",
        paths: &["m6 9 6 6 6-6"],
    },
    // Navigation: lucide chevron-left.svg
    IconData {
        name: "chevron-left",
        paths: &["m15 18-6-6 6-6"],
    },
    // Navigation: lucide chevron-right.svg
    IconData {
        name: "chevron-right",
        paths: &["m9 18 6-6-6-6"],
    },
    // Navigation: lucide chevron-up.svg
    IconData {
        name: "chevron-up",
        paths: &["m18 15-6-6-6 6"],
    },
    // Files and objects: lucide clock.svg
    IconData {
        name: "clock",
        paths: &["M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z", "M12 6v6l4 2"],
    },
    // Files and objects: lucide cloud.svg
    IconData {
        name: "cloud",
        paths: &["M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9"],
    },
    // Actions: lucide copy.svg
    IconData {
        name: "copy",
        paths: &[
            "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z",
            "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
        ],
    },
    // Files and objects: lucide credit-card.svg
    IconData {
        name: "credit-card",
        paths: &[
            "M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z",
            "M2 10L22 10",
            "M6 14h2",
        ],
    },
    // Actions: lucide download.svg
    IconData {
        name: "download",
        paths: &[
            "M12 15V3",
            "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
            "m7 10 5 5 5-5",
        ],
    },
    // Navigation: lucide external-link.svg
    IconData {
        name: "external-link",
        paths: &[
            "M15 3h6v6",
            "M10 14 21 3",
            "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6",
        ],
    },
    // Status: lucide eye.svg
    IconData {
        name: "eye",
        paths: &[
            "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0",
            "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
        ],
    },
    // Status: lucide eye-off.svg
    IconData {
        name: "eye-off",
        paths: &[
            "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49",
            "M14.084 14.158a3 3 0 0 1-4.242-4.242",
            "M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143",
            "m2 2 20 20",
        ],
    },
    // Files and objects: lucide file.svg
    IconData {
        name: "file",
        paths: &[
            "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z",
            "M14 2v5a1 1 0 0 0 1 1h5",
        ],
    },
    // Files and objects: lucide file-text.svg
    IconData {
        name: "file-text",
        paths: &[
            "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z",
            "M14 2v5a1 1 0 0 0 1 1h5",
            "M10 9H8",
            "M16 13H8",
            "M16 17H8",
        ],
    },
    // Actions: lucide funnel.svg
    IconData {
        name: "filter",
        paths: &[
            "M10 20a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341L21.74 4.67A1 1 0 0 0 21 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14z",
        ],
    },
    // Status: lucide flag.svg
    IconData {
        name: "flag",
        paths: &[
            "M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528",
        ],
    },
    // Files and objects: lucide folder.svg
    IconData {
        name: "folder",
        paths: &[
            "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
        ],
    },
    // Files and objects: lucide folder-open.svg
    IconData {
        name: "folder-open",
        paths: &[
            "m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2",
        ],
    },
    // Navigation: lucide chevrons-right.svg
    IconData {
        name: "forward",
        paths: &["m6 17 5-5-5-5", "m13 17 5-5-5-5"],
    },
    // Files and objects: lucide gift.svg
    IconData {
        name: "gift",
        paths: &[
            "M12 7v14",
            "M20 11v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8",
            "M7.5 7a1 1 0 0 1 0-5A4.8 8 0 0 1 12 7a4.8 8 0 0 1 4.5-5 1 1 0 0 1 0 5",
            "M4 7h16a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-16a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1Z",
        ],
    },
    // Files and objects: lucide globe.svg
    IconData {
        name: "globe",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20",
            "M2 12h20",
        ],
    },
    // Files and objects: lucide grid-3x3.svg
    IconData {
        name: "grid",
        paths: &[
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
            "M3 9h18",
            "M3 15h18",
            "M9 3v18",
            "M15 3v18",
        ],
    },
    // Status: lucide heart.svg
    IconData {
        name: "heart",
        paths: &[
            "M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5",
        ],
    },
    // Status: lucide circle-question-mark.svg
    IconData {
        name: "help-circle",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5",
            "M12 17h.01",
        ],
    },
    // Navigation: lucide house.svg
    IconData {
        name: "home",
        paths: &[
            "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
            "M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
        ],
    },
    // Media: lucide image.svg
    IconData {
        name: "image",
        paths: &[
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
            "M7 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
            "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
        ],
    },
    // Status: lucide info.svg
    IconData {
        name: "info",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "M12 16v-4",
            "M12 8h.01",
        ],
    },
    // Text: lucide italic.svg
    IconData {
        name: "italic",
        paths: &["M19 4h-9", "M14 20H5", "M15 4 9 20"],
    },
    // Files and objects: lucide layout-dashboard.svg
    IconData {
        name: "layout",
        paths: &[
            "M4 3h5a1 1 0 0 1 1 1v7a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-7a1 1 0 0 1 1 -1Z",
            "M15 3h5a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1Z",
            "M15 12h5a1 1 0 0 1 1 1v7a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-7a1 1 0 0 1 1 -1Z",
            "M4 16h5a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1Z",
        ],
    },
    // Actions: lucide link.svg
    IconData {
        name: "link",
        paths: &[
            "m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13",
            "m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11",
            "m9 15 6-6",
        ],
    },
    // Files and objects: lucide list.svg
    IconData {
        name: "list",
        paths: &[
            "M3 5h.01",
            "M3 12h.01",
            "M3 19h.01",
            "M8 5h13",
            "M8 12h13",
            "M8 19h13",
        ],
    },
    // Status: lucide loader.svg
    IconData {
        name: "loader",
        paths: &[
            "M12 2v4",
            "m16.2 7.8 2.9-2.9",
            "M18 12h4",
            "m16.2 16.2 2.9 2.9",
            "M12 18v4",
            "m4.9 19.1 2.9-2.9",
            "M2 12h4",
            "m4.9 4.9 2.9 2.9",
        ],
    },
    // Status: lucide lock.svg
    IconData {
        name: "lock",
        paths: &[
            "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2Z",
            "M7 11V7a5 5 0 0 1 10 0v4",
        ],
    },
    // Comms and people: lucide mail.svg
    IconData {
        name: "mail",
        paths: &[
            "m22 7-8.991 5.727a2 2 0 0 1-2.009 0L2 7",
            "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2Z",
        ],
    },
    // Files and objects: lucide map-pin.svg
    IconData {
        name: "map-pin",
        paths: &[
            "M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0",
            "M9 10a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
        ],
    },
    // Actions: lucide maximize.svg
    IconData {
        name: "maximize",
        paths: &[
            "M8 3H5a2 2 0 0 0-2 2v3",
            "M21 8V5a2 2 0 0 0-2-2h-3",
            "M3 16v3a2 2 0 0 0 2 2h3",
            "M16 21h3a2 2 0 0 0 2-2v-3",
        ],
    },
    // Navigation: lucide menu.svg
    IconData {
        name: "menu",
        paths: &["M4 5h16", "M4 12h16", "M4 19h16"],
    },
    // Comms and people: lucide message-square.svg
    IconData {
        name: "message",
        paths: &[
            "M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z",
        ],
    },
    // Media: lucide mic.svg
    IconData {
        name: "mic",
        paths: &[
            "M12 19v3",
            "M19 10v2a7 7 0 0 1-14 0v-2",
            "M12 2h0a3 3 0 0 1 3 3v7a3 3 0 0 1 -3 3h-0a3 3 0 0 1 -3 -3v-7a3 3 0 0 1 3 -3Z",
        ],
    },
    // Media: lucide mic-off.svg
    IconData {
        name: "mic-off",
        paths: &[
            "M12 19v3",
            "M15 9.34V5a3 3 0 0 0-5.68-1.33",
            "M16.95 16.95A7 7 0 0 1 5 12v-2",
            "M18.89 13.23A7 7 0 0 0 19 12v-2",
            "m2 2 20 20",
            "M9 9v3a3 3 0 0 0 5.12 2.12",
        ],
    },
    // Actions: lucide minimize.svg
    IconData {
        name: "minimize",
        paths: &[
            "M8 3v3a2 2 0 0 1-2 2H3",
            "M21 8h-3a2 2 0 0 1-2-2V3",
            "M3 16h3a2 2 0 0 1 2 2v3",
            "M16 21v-3a2 2 0 0 1 2-2h3",
        ],
    },
    // Actions: lucide minus.svg
    IconData {
        name: "minus",
        paths: &["M5 12h14"],
    },
    // Files and objects: lucide moon.svg
    IconData {
        name: "moon",
        paths: &[
            "M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401",
        ],
    },
    // Navigation: lucide ellipsis.svg
    IconData {
        name: "more-horizontal",
        paths: &[
            "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
            "M18 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
            "M4 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
        ],
    },
    // Navigation: lucide ellipsis-vertical.svg
    IconData {
        name: "more-vertical",
        paths: &[
            "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
            "M11 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
            "M11 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0Z",
        ],
    },
    // Media: lucide eighth-note.svg
    IconData {
        name: "music",
        paths: &[
            "m19 6-5.2-3.9a.5.5 0 0 0-.8.4V18",
            "M5 18a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
        ],
    },
    // Media: lucide pause.svg
    IconData {
        name: "pause",
        paths: &[
            "M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1Z",
            "M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1Z",
        ],
    },
    // Actions: lucide pencil.svg
    IconData {
        name: "pencil",
        paths: &[
            "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z",
            "m15 5 4 4",
        ],
    },
    // Comms and people: lucide phone.svg
    IconData {
        name: "phone",
        paths: &[
            "M13.832 16.568a1 1 0 0 0 1.213-.303l.355-.465A2 2 0 0 1 17 15h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2A18 18 0 0 1 2 4a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v3a2 2 0 0 1-.8 1.6l-.468.351a1 1 0 0 0-.292 1.233 14 14 0 0 0 6.392 6.384",
        ],
    },
    // Media: lucide play.svg
    IconData {
        name: "play",
        paths: &[
            "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z",
        ],
    },
    // Actions: lucide plus.svg
    IconData {
        name: "plus",
        paths: &["M5 12h14", "M12 5v14"],
    },
    // Actions: lucide redo-2.svg
    IconData {
        name: "redo",
        paths: &[
            "m15 14 5-5-5-5",
            "M20 9H9.5A5.5 5.5 0 0 0 4 14.5 5.5 5.5 0 0 0 9.5 20H13",
        ],
    },
    // Actions: lucide refresh-cw.svg
    IconData {
        name: "refresh",
        paths: &[
            "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8",
            "M21 3v5h-5",
            "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16",
            "M8 16H3v5",
        ],
    },
    // Actions: lucide save.svg
    IconData {
        name: "save",
        paths: &[
            "M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
            "M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7",
            "M7 3v4a1 1 0 0 0 1 1h7",
        ],
    },
    // Actions: lucide search.svg
    IconData {
        name: "search",
        paths: &["m21 21-4.34-4.34", "M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0Z"],
    },
    // Actions: lucide send.svg
    IconData {
        name: "send",
        paths: &[
            "M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z",
            "M20.7 3.3 9.34 14.66",
        ],
    },
    // Actions: lucide settings.svg
    IconData {
        name: "settings",
        paths: &[
            "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915",
            "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
        ],
    },
    // Actions: lucide share-2.svg
    IconData {
        name: "share",
        paths: &[
            "M15 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
            "M3 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
            "M15 19a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
            "M8.59 13.51L15.42 17.49",
            "M15.41 6.51L8.59 10.49",
        ],
    },
    // Files and objects: lucide panel-left.svg
    IconData {
        name: "sidebar",
        paths: &[
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
            "M9 3v18",
        ],
    },
    // Media: lucide skip-back.svg
    IconData {
        name: "skip-back",
        paths: &[
            "M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432z",
            "M3 20V4",
        ],
    },
    // Media: lucide skip-forward.svg
    IconData {
        name: "skip-forward",
        paths: &[
            "M21 4v16",
            "M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z",
        ],
    },
    // Actions: lucide sliders-horizontal.svg
    IconData {
        name: "sliders",
        paths: &[
            "M10 5H3",
            "M12 19H3",
            "M14 3v4",
            "M16 17v4",
            "M21 12h-9",
            "M21 19h-5",
            "M21 5h-7",
            "M8 10v4",
            "M8 12H3",
        ],
    },
    // Actions: lucide arrow-up-down.svg
    IconData {
        name: "sort",
        paths: &["m21 16-4 4-4-4", "M17 20V4", "m3 8 4-4 4 4", "M7 4v16"],
    },
    // Status: lucide star.svg
    IconData {
        name: "star",
        paths: &[
            "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z",
        ],
    },
    // Media: lucide square.svg
    IconData {
        name: "stop",
        paths: &["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z"],
    },
    // Files and objects: lucide sun.svg
    IconData {
        name: "sun",
        paths: &[
            "M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
            "M12 2v2",
            "M12 20v2",
            "m4.93 4.93 1.41 1.41",
            "m17.66 17.66 1.41 1.41",
            "M2 12h2",
            "M20 12h2",
            "m6.34 17.66-1.41 1.41",
            "m19.07 4.93-1.41 1.41",
        ],
    },
    // Files and objects: lucide tag.svg
    IconData {
        name: "tag",
        paths: &[
            "M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z",
            "M7 7.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0Z",
        ],
    },
    // Actions: lucide trash.svg
    IconData {
        name: "trash",
        paths: &[
            "M10 11v6",
            "M14 11v6",
            "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6",
            "M3 6h18",
            "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
        ],
    },
    // Actions: lucide undo-2.svg
    IconData {
        name: "undo",
        paths: &[
            "M9 14 4 9l5-5",
            "M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11",
        ],
    },
    // Status: lucide lock-open.svg
    IconData {
        name: "unlock",
        paths: &[
            "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2Z",
            "M7 11V7a5 5 0 0 1 9.9-1",
        ],
    },
    // Actions: lucide upload.svg
    IconData {
        name: "upload",
        paths: &[
            "M12 3v12",
            "m17 8-5-5-5 5",
            "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
        ],
    },
    // Comms and people: lucide user.svg
    IconData {
        name: "user",
        paths: &[
            "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2",
            "M8 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
        ],
    },
    // Comms and people: lucide users.svg
    IconData {
        name: "users",
        paths: &[
            "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
            "M16 3.128a4 4 0 0 1 0 7.744",
            "M22 21v-2a4 4 0 0 0-3-3.87",
            "M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z",
        ],
    },
    // Media: lucide video.svg
    IconData {
        name: "video",
        paths: &[
            "m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5",
            "M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2Z",
        ],
    },
    // Media: lucide volume.svg
    IconData {
        name: "volume",
        paths: &[
            "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z",
        ],
    },
    // Media: lucide volume-1.svg
    IconData {
        name: "volume-1",
        paths: &[
            "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z",
            "M16 9a5 5 0 0 1 0 6",
        ],
    },
    // Media: lucide volume-2.svg
    IconData {
        name: "volume-2",
        paths: &[
            "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z",
            "M16 9a5 5 0 0 1 0 6",
            "M19.364 18.364a9 9 0 0 0 0-12.728",
        ],
    },
    // Media: lucide volume-x.svg
    IconData {
        name: "volume-x",
        paths: &[
            "M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298z",
            "m16.5 14.5 5-5",
            "m16.5 9.5 5 5",
        ],
    },
    // Files and objects: lucide wifi.svg
    IconData {
        name: "wifi",
        paths: &[
            "M12 20h.01",
            "M2 8.82a15 15 0 0 1 20 0",
            "M5 12.859a10 10 0 0 1 14 0",
            "M8.5 16.429a5 5 0 0 1 7 0",
        ],
    },
    // Actions: lucide x.svg
    IconData {
        name: "x",
        paths: &["M18 6 6 18", "m6 6 12 12"],
    },
    // Status: lucide circle-x.svg
    IconData {
        name: "x-circle",
        paths: &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z",
            "m15 9-6 6",
            "m9 9 6 6",
        ],
    },
    // Files and objects: lucide zap.svg
    IconData {
        name: "zap",
        paths: &[
            "M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z",
        ],
    },
];
