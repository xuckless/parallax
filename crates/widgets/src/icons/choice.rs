//! The choice widgets' own icon: the tick and the dash, point lists in a unit box (0..1) stroked with round caps and
//! joins at the widget's stroke width. They share three points so a state change morphs instead of swapping; the chevron, plus and minus come from `parallax-icons` (the chevron as its morph pair).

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
