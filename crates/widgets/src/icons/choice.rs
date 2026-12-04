//! The choice widgets' icons: point lists in a unit box (0..1), stroked with round caps and joins at the widget's
//! stroke width. Each icon is one skeleton so a state change morphs it instead of swapping it: the tick and the
//! dash share three points, the chevron turns about its centre, the plus is the minus plus a bar.

/// 1/φ: the tick's long arm and height, in a unit box.
const INV_PHI: f32 = 0.618_034;

/// The tick (`dash` = 0) and the dash (`dash` = 1) on one skeleton of three points A, B, C. The tick is a right
/// angle: both arms at 45°, the long arm φ times the short (√2/φ² and √2/φ of the box's width), so its bounding
/// box is the unit box wide and 1/φ tall, centred on (½, ½) by optical centring. The dash lies on the centre line
/// through the same three points.
pub fn tick_dash(dash: f32) -> [(f32, f32); 3] {
    let i = INV_PHI;
    let lerp = |a: f32, b: f32| a + (b - a) * dash;
    [
        (0., lerp(0.5 + i / 2. - (1. - i), 0.5)),
        (lerp(1. - i, 0.5), lerp(0.5 + i / 2., 0.5)),
        (1., lerp(0.5 - i / 2., 0.5)),
    ]
}

/// The chevron (pointing down) turned by `turn` half turns about the box centre: the split button's arrow, 1 = up.
/// Two arms at 45°, the width 1 and the height ½ (a right angle), centred on (½, ½).
pub fn chevron(turn: f32) -> [(f32, f32); 3] {
    let (sin, cos) = (turn * std::f32::consts::PI).sin_cos();
    let at = |x: f32, y: f32| {
        let (dx, dy) = (x - 0.5, y - 0.5);
        (0.5 + dx * cos - dy * sin, 0.5 + dx * sin + dy * cos)
    };
    [at(0., 0.25), at(0.5, 0.75), at(1., 0.25)]
}

/// The minus: one stroke across the centre line.
pub const MINUS: [(f32, f32); 2] = [(0., 0.5), (1., 0.5)];

/// The plus's bar: the minus turned a quarter.
pub const PLUS_BAR: [(f32, f32); 2] = [(0.5, 0.), (0.5, 1.)];
