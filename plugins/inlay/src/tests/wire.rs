//! The wire: the bytes the Swift and Kotlin readers are written against (value.rs's and wire.rs's tables), and back.

use std::fmt::Debug;

use parallax::gpui::{Edges, Hsla, SharedString, red, rgba};
use parallax::widgets::Appearance;

use crate::wire::Batch;
use crate::{InlayIcon, ScreenProximity, WireReader, WireValue};

/// Writes as `bytes`, reads back as itself, and as nothing from bytes cut short anywhere.
fn crosses<T: WireValue + PartialEq + Debug>(name: &str, value: T, bytes: &[u8]) {
    let mut out = Vec::new();
    value.write_to(&mut out);
    assert_eq!(out, bytes, "{name}");
    let mut from = WireReader::new(&out);
    assert_eq!(T::read_from(&mut from).as_ref(), Some(&value), "{name}");
    assert!(from.is_empty(), "{name}: read to its end");
    for end in 0..out.len() {
        let mut cut = WireReader::new(&out[..end]);
        assert_eq!(T::read_from(&mut cut), None, "{name}, cut to {end} bytes");
    }
}

#[test]
fn every_type_crosses_and_a_cut_one_is_refused() {
    let text = SharedString::from("é");
    crosses("bool", true, &[1]);
    crosses("enum", 0x0102_u16, &[2, 1]);
    crosses("object", 0x0102_0304_u32, &[4, 3, 2, 1]);
    crosses("i32", -2_i32, &[0xfe, 0xff, 0xff, 0xff]);
    crosses("f64", 1.5_f64, &[0, 0, 0, 0, 0, 0, 0xf8, 0x3f]);
    crosses("string", text.clone(), &[2, 0, 0, 0, 0xc3, 0xa9]);
    crosses::<Hsla>("color", rgba(0xff0000ff).into(), &[0xff, 0, 0, 0xff]);
    crosses("no option", None::<bool>, &[0]);
    crosses("option", Some(text), &[1, 2, 0, 0, 0, 0xc3, 0xa9]);
    crosses("array", vec![true, false], &[2, 0, 0, 0, 1, 0]);
    crosses(
        "insets",
        Edges {
            top: 0.,
            right: 1.5,
            bottom: 0.,
            left: 0.,
        },
        &[[0; 8], [0, 0, 0, 0, 0, 0, 0xf8, 0x3f], [0; 8], [0; 8]].concat(),
    );
    let icon = InlayIcon::default();
    crosses("icon", icon, &[0; 8]);
}

#[test]
fn every_op_is_the_bytes_the_hosts_read() {
    // (op, its bytes), wire.rs's table.
    type Op = fn(&mut Batch);
    let rows: [(&str, Op, &[u8]); 7] = [
        (
            "props",
            |batch| batch.props(9, 5, |mask, out| out.push(mask as u8)),
            &[1, 9, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 5],
        ),
        (
            "proximity",
            |batch| batch.proximity(9, ScreenProximity::Visible),
            &[2, 9, 0, 0, 0, 2],
        ),
        (
            "command",
            |batch| batch.command(9, 3, &[8]),
            &[3, 9, 0, 0, 0, 3, 0, 8],
        ),
        (
            "renew",
            |batch| batch.renew(9, 4),
            &[4, 9, 0, 0, 0, 4, 0, 0, 0],
        ),
        ("destroy", |batch| batch.destroy(9), &[5, 9, 0, 0, 0]),
        (
            "background",
            |batch| batch.background(9, red()),
            &[6, 9, 0, 0, 0, 0xff, 0, 0, 0xff],
        ),
        (
            "appearance",
            |batch| batch.appearance(9, Appearance::Dark),
            &[7, 9, 0, 0, 0, 1],
        ),
    ];
    let mut all = Batch::default();
    for (name, op, bytes) in rows {
        let mut one = Batch::default();
        op(&mut one);
        assert_eq!(one.take().as_deref(), Some(bytes), "{name}");
        assert_eq!(one.take(), None, "{name}: taken once");
        op(&mut all);
    }
    let all = all.take();
    assert_eq!(
        all,
        Some(rows.map(|(_, _, bytes)| bytes).concat()),
        "back to back"
    );
}
