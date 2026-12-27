//! Ported from Plonq/bevy_panorbit_camera src/lib.rs (pan_orbit_camera), src/util.rs, src/input.rs @ v0.36.0
//! (09f2cdf7df7745efefab7054b8ed96e75d3be06a). Copyright the bevy_panorbit_camera authors. MIT OR Apache-2.0, used under
//! Apache-2.0; see NOTICE and third_party/bevy_panorbit_camera/PORTED.md.
//!
//! Modified for parallax-3d: plain values and methods in place of Bevy's components, systems and input; angles about the
//! y axis only; a finger pinch zooms by the ratio of the fingers' distance (upstream: by pixels), so what lies between
//! them stays between them; a pan measures a perspective view by the tangent of its angle (upstream: by the angle); the smoothed focus snaps to its target in every axis (upstream: in x alone).

use std::f32::consts::PI;
use std::time::Duration;

use glam::{Quat, Vec2, Vec3};

use crate::{Camera, Lens, Model};

/// How an [`OrbitCamera`] answers. Every number is a field; the defaults are bevy_panorbit_camera's.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct OrbitTuning {
    pub orbit_sensitivity: f32,
    pub pan_sensitivity: f32,
    pub zoom_sensitivity: f32,
    /// How slowly the camera follows, from 0 (at once) to under 1.
    pub orbit_smoothness: f32,
    pub pan_smoothness: f32,
    pub zoom_smoothness: f32,
    /// The nearest and farthest the camera goes.
    pub radius: [f32; 2],
    /// The lowest and highest it goes, in radians: 0 is level, π/2 straight above.
    pub pitch: [f32; 2],
}

impl Default for OrbitTuning {
    fn default() -> Self {
        Self {
            orbit_sensitivity: 1.,
            pan_sensitivity: 1.,
            zoom_sensitivity: 1.,
            orbit_smoothness: 0.1,
            pan_smoothness: 0.02,
            zoom_smoothness: 0.1,
            radius: [0.05, f32::INFINITY],
            pitch: [-PI / 2., PI / 2.],
        }
    }
}

/// Where the camera is: `radius` away from `focus`, `yaw` round it and `pitch` above it (radians).
#[derive(Copy, Clone, Debug, PartialEq)]
struct Place {
    focus: Vec3,
    yaw: f32,
    pitch: f32,
    radius: f32,
}

/// A camera that turns round a point: drag to orbit, with the right button or two fingers to pan, wheel or pinch to
/// zoom. [`Viewport3d::set_orbit_camera`](crate::Viewport3d::set_orbit_camera) feeds it a viewport's gestures; the methods
/// do the same from code.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitCamera {
    pub tuning: OrbitTuning,
    /// An orthographic lens's height is what it sees at a radius of 1, so that zooming works on it too.
    pub lens: Lens,
    /// Where it is, on its way to `target`.
    now: Place,
    target: Place,
}

impl OrbitCamera {
    /// A camera `radius` away from `focus`, level with it, on its +z side.
    pub fn new(focus: [f32; 3], radius: f32) -> Self {
        let place = Place {
            focus: Vec3::from(focus),
            yaw: 0.,
            pitch: 0.,
            radius,
        };
        Self {
            tuning: OrbitTuning::default(),
            lens: Lens::DEFAULT,
            now: place,
            target: place,
        }
    }

    /// A camera that sees all of `model`, from a little above and to the side.
    pub fn framing(model: &Model) -> Self {
        let ball = model.ball();
        let radius = match Lens::DEFAULT {
            Lens::Perspective { fov_y } => ball.radius / (fov_y / 2.).sin(),
            Lens::Orthographic { height } => height,
        };
        let mut camera = Self::new(ball.center.into(), radius.max(1e-3)).turned(0.6, 0.4);
        camera.tuning.radius = [ball.radius.max(1e-3) * 0.02, ball.radius.max(1e-3) * 40.];
        camera
    }

    /// The same, now at `yaw` round the focus and `pitch` above it, in radians.
    pub fn turned(mut self, yaw: f32, pitch: f32) -> Self {
        (self.target.yaw, self.target.pitch) = (yaw, pitch);
        self.limit();
        self.now = self.target;
        self
    }

    /// Orbits as a drag by `by` pixels in a window of `window` pixels does: across it is a whole turn.
    pub fn orbit(&mut self, by: [f32; 2], window: [f32; 2]) {
        let by = Vec2::from(by) * self.tuning.orbit_sensitivity;
        self.target.yaw -= by.x / window[0].max(1.) * PI * 2.;
        self.target.pitch += by.y / window[1].max(1.) * PI;
        self.limit();
    }

    /// Pans as a drag by `by` pixels in a view of `view` pixels does: what is at the focus's distance stays under the
    /// pointer.
    pub fn pan(&mut self, by: [f32; 2], view: [f32; 2]) {
        let view = Vec2::from(view).max(Vec2::ONE);
        // How much is seen at the focus, from bottom to top.
        let seen = match self.lens {
            Lens::Perspective { fov_y } => 2. * (fov_y.clamp(0.01, 3.1) / 2.).tan(),
            Lens::Orthographic { height } => height,
        };
        let by = Vec2::from(by) * self.tuning.pan_sensitivity * seen * self.now.radius / view.y;
        let rotation = self.now.rotation();
        self.target.focus += rotation * Vec3::X * -by.x + rotation * Vec3::Y * by.y;
    }

    /// Zooms as a mouse wheel does, by `lines` of it; more than 0 comes nearer.
    pub fn zoom(&mut self, lines: f32) {
        self.target.radius -= lines * self.tuning.zoom_sensitivity * self.target.radius * 0.2;
        self.limit();
    }

    /// Zooms as a trackpad does, by `pixels` of its scroll: at once, with no smoothing over the fingers' own.
    pub fn zoom_precise(&mut self, pixels: f32) {
        let delta = -pixels * 0.005 * self.tuning.zoom_sensitivity * self.target.radius * 0.2;
        self.target.radius += delta;
        self.now.radius += delta;
        self.limit();
    }

    /// Comes nearer by `ratio`, at once: two fingers that spread to twice their distance are 2.
    pub fn magnify(&mut self, ratio: f32) {
        let ratio = ratio.clamp(0.1, 10.).powf(self.tuning.zoom_sensitivity);
        self.target.radius /= ratio;
        self.now.radius /= ratio;
        self.limit();
    }

    /// Moves on by `time` towards where it was sent. Whether it still moves.
    pub fn step(&mut self, time: Duration) -> bool {
        let (now, target, tuning) = (self.now, self.target, &self.tuning);
        let left = |smoothness: f32| {
            let t = smoothness.clamp(0., 0.99).powi(7);
            t.powf(time.as_secs_f32())
        };
        let toward = |from: f32, to: f32, smoothness: f32, snap: f32| {
            let value = to + (from - to) * left(smoothness);
            if (value - to).abs() < snap { to } else { value }
        };
        // Upstream's 0.001, for lengths of the radius: a model of a millimetre moves as one of a kilometre.
        let (angle, length) = (SNAP, SNAP * target.radius);
        let focus = target.focus + (now.focus - target.focus) * left(tuning.pan_smoothness);
        self.now = Place {
            focus: match focus.distance(target.focus) < length {
                true => target.focus,
                false => focus,
            },
            yaw: toward(now.yaw, target.yaw, tuning.orbit_smoothness, angle),
            pitch: toward(now.pitch, target.pitch, tuning.orbit_smoothness, angle),
            radius: toward(now.radius, target.radius, tuning.zoom_smoothness, length),
        };
        self.now != self.target
    }

    /// The camera where it is now.
    pub fn camera(&self) -> Camera {
        let Place { focus, radius, .. } = self.now;
        let rotation = self.now.rotation();
        Camera {
            eye: (focus + rotation * Vec3::new(0., 0., radius)).into(),
            target: focus.into(),
            up: (rotation * Vec3::Y).into(),
            lens: match self.lens {
                Lens::Perspective { .. } => self.lens,
                Lens::Orthographic { height } => Lens::Orthographic {
                    height: height * radius,
                },
            },
        }
    }

    fn limit(&mut self) {
        let [nearest, farthest] = self.tuning.radius;
        let [lowest, highest] = self.tuning.pitch;
        for place in [&mut self.now, &mut self.target] {
            place.radius = place.radius.min(farthest).max(nearest);
            place.pitch = place.pitch.min(highest).max(lowest);
        }
    }
}

/// Nearer to its target than this, a value is there.
const SNAP: f32 = 0.001;

impl Place {
    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }
}
