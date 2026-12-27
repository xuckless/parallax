// A triangle turning over a drifting background (gpu.rs).
struct Uniforms {
  /// Seconds, width over height, and 1 where the target takes encoded colour (WebGL2).
  time: f32,
  aspect: f32,
  encode: f32,
  pad: f32,
}
@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct Varyings {
  @builtin(position) position: vec4<f32>,
  @location(0) colour: vec3<f32>,
}

@vertex
fn vs_background(@builtin(vertex_index) index: u32) -> Varyings {
  let corner = vec2<f32>(f32(index / 2u) * 4. - 1., f32(index % 2u) * 4. - 1.);
  let drift = 0.5 + 0.5 * sin(uniforms.time * 0.7);
  return Varyings(vec4<f32>(corner, 0., 1.), vec3<f32>(0.02 + 0.10 * drift, 0.05 + 0.05 * corner.y, 0.18 + 0.05 * corner.x));
}

@vertex
fn vs_triangle(@builtin(vertex_index) index: u32) -> Varyings {
  let turn = uniforms.time + f32(index) * 2.0943951;
  let at = 0.8 * vec2<f32>(sin(turn) / uniforms.aspect, cos(turn));
  let colour = vec3<f32>(f32(index == 0u), f32(index == 1u), f32(index == 2u));
  return Varyings(vec4<f32>(at, 0., 1.), colour);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
  let light = max(in.colour, vec3<f32>(0.));
  let encoded = select(1.055 * pow(light, vec3<f32>(1. / 2.4)) - 0.055, light * 12.92, light < vec3<f32>(0.0031308));
  return vec4<f32>(mix(light, encoded, uniforms.encode), 1.);
}
