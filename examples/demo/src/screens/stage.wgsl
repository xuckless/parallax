// The Spaces live stage (src/screens/spaces.rs): the Parallax mark's three sheared bars, extruded and set at three
// depths so they show their parallax as the stage swings, ray-marched over a dark ground with broadcast rings. Each
// bar's height follows one speaker's voice level; the accent rim and glow follow the room's loudness.

struct Stage {
    // x, y: the surface in device pixels; z: seconds; w: 1 when the target is sRGB (write linear), else 0.
    frame: vec4<f32>,
    // The three bars' levels (0..1) and the room's mean.
    levels: vec4<f32>,
    // The accent, linear RGB.
    accent: vec4<f32>,
};

@group(0) @binding(0) var<uniform> stage: Stage;

// One triangle covering the surface.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn rounded_box(p: vec3<f32>, half: vec3<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec3<f32>(r);
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}

fn level(k: i32) -> f32 {
    if k == 0 { return stage.levels.x; }
    if k == 1 { return stage.levels.y; }
    return stage.levels.z;
}

// Bar k (0 front and white, 2 back and dark) as in assets/brand/mark.svg: 22 x 80 units, sheared 16 over its height,
// stepping 32 right and 12 up; here 40 units are 1, centred, with bottoms kept while heights follow the levels.
fn bar(p: vec3<f32>, k: i32) -> f32 {
    let fk = f32(k);
    let h = 0.72 + 0.42 * level(k);
    let centre = vec3<f32>(-0.8 + 0.8 * fk, -0.3 + 0.3 * fk - 1.0 + h, 0.55 - 0.55 * fk);
    var q = p - centre;
    q.x -= 0.2 * q.y;
    return rounded_box(q, vec3<f32>(0.275, h, 0.16), 0.05) * 0.85;
}

// The nearest bar's distance and index.
fn scene(p: vec3<f32>) -> vec2<f32> {
    var best = vec2<f32>(1e9, -1.0);
    for (var k = 0; k < 3; k++) {
        let d = bar(p, k);
        if d < best.x { best = vec2<f32>(d, f32(k)); }
    }
    return best;
}

fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.002, 0.0);
    return normalize(vec3<f32>(
        scene(p + e.xyy).x - scene(p - e.xyy).x,
        scene(p + e.yxy).x - scene(p - e.yxy).x,
        scene(p + e.yyx).x - scene(p - e.yyx).x,
    ));
}

fn turn_y(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(c * p.x + s * p.z, p.y, -s * p.x + c * p.z);
}

fn turn_x(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = stage.frame.xy;
    let t = stage.frame.z;
    let loud = stage.levels.w;
    let accent = stage.accent.rgb;
    let uv = vec2<f32>(2.0 * at.x - size.x, size.y - 2.0 * at.y) / size.y;

    // Ground: near black, an accent glow behind the mark and rings going out like a broadcast.
    let r = length(uv - vec2<f32>(0.0, 0.05));
    var colour = vec3<f32>(0.012, 0.012, 0.016) + accent * exp(-r * 2.4) * (0.10 + 0.32 * loud);
    let wave = fract(r * 1.6 - t * 0.35);
    let ring = smoothstep(0.0, 0.03, wave) * (1.0 - smoothstep(0.03, 0.09, wave));
    colour += accent * ring * 0.10 * exp(-r * 1.1) * (0.4 + loud);

    // The camera swings gently so the bars' depths show.
    let swing = 0.55 * sin(t * 0.33);
    let tilt = 0.16 * sin(t * 0.21) - 0.08;
    let eye = vec3<f32>(0.0, 0.1, 4.6);
    let ray = normalize(vec3<f32>(uv * 0.92, -2.0));

    var d = 0.0;
    var hit = -1.0;
    for (var i = 0; i < 96; i++) {
        let p = turn_x(turn_y(eye + ray * d, swing), tilt);
        let s = scene(p);
        if s.x < 0.0015 { hit = s.y; break; }
        d += s.x;
        if d > 9.0 { break; }
    }

    if hit >= 0.0 {
        let p = turn_x(turn_y(eye + ray * d, swing), tilt);
        let n = normal(p);
        let view = -normalize(turn_x(turn_y(ray, swing), tilt));
        // The brand's three greys: white, Steel, a dark grey.
        var base = vec3<f32>(0.86);
        if hit > 0.5 { base = vec3<f32>(0.25); }
        if hit > 1.5 { base = vec3<f32>(0.045); }
        let key = normalize(vec3<f32>(-0.5, 0.8, 0.9));
        let diffuse = max(dot(n, key), 0.0);
        let half_way = normalize(key + view);
        let shine = pow(max(dot(n, half_way), 0.0), 48.0);
        let rim = pow(1.0 - max(dot(n, view), 0.0), 2.5);
        colour = base * (0.18 + 0.82 * diffuse) + vec3<f32>(shine * 0.55)
            + accent * rim * (0.45 + 1.4 * level(i32(hit + 0.5)));
    }

    // Vignette.
    colour *= 1.0 - 0.35 * smoothstep(0.6, 1.8, length(uv));
    if stage.frame.w < 0.5 {
        colour = pow(colour, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(colour, 1.0);
}
