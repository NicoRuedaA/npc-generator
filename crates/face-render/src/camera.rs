//! Orbit camera around the portrait.

use std::f64::consts::PI;

use glam::dcamera::rh::{proj::opengl::perspective, view::look_at_mat4};
use glam::{DMat4, DVec3};

/// Point the camera looks at: the middle of the face.
const TARGET: DVec3 = DVec3::new(0.0, 0.246, 0.018);
/// Vertical field of view (radians).
pub const FIELD_OF_VIEW: f64 = 0.40;
pub const NEAR: f64 = 0.05;
pub const FAR: f64 = 5.0;

/// Where the portrait is taken from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Turn around the head (radians); 0 looks at the face from the front.
    pub yaw: f64,
    /// Tilt (radians); negative looks down from above.
    pub pitch: f64,
    /// Distance in meters.
    pub distance: f64,
}

impl Default for Camera {
    /// Three-quarter view.
    fn default() -> Self {
        Self {
            yaw: 0.38,
            pitch: -0.06,
            distance: 1.0,
        }
    }
}

impl Camera {
    pub const FRONT: Self = Self {
        yaw: 0.0,
        pitch: 0.0,
        distance: 1.0,
    };

    /// Nearest camera that keeps the head in the picture.
    pub fn clamped(self) -> Self {
        let or = |value: f64, fallback: f64| if value.is_finite() { value } else { fallback };
        let default = Self::default();
        Self {
            yaw: or(self.yaw, default.yaw).clamp(-PI, PI),
            pitch: or(self.pitch, default.pitch).clamp(-0.9, 0.9),
            distance: or(self.distance, default.distance).clamp(0.72, 1.65),
        }
    }
}

/// Camera and image size of a portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub camera: Camera,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// Square portrait from the default camera.
    pub fn square(size: u32) -> Self {
        Self {
            camera: Camera::default(),
            width: size,
            height: size,
        }
    }
}

/// Camera matrices of a view.
pub(crate) struct Lens {
    pub eye: DVec3,
    pub view: DMat4,
    pub projection: DMat4,
}

impl Lens {
    pub fn new(view: &View) -> Self {
        let Camera {
            yaw,
            pitch,
            distance,
        } = view.camera.clamped();
        let direction = DVec3::new(
            yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let eye = TARGET + direction * distance;
        let aspect = f64::from(view.width) / f64::from(view.height);
        Self {
            eye,
            view: look_at_mat4(eye, TARGET, DVec3::Y),
            projection: perspective(FIELD_OF_VIEW, aspect, NEAR, FAR),
        }
    }

    /// Distance along the view axis (m).
    pub fn depth(&self, point: DVec3) -> f64 {
        -self.view.transform_point3(point).z
    }

    pub fn to_world(&self, direction: DVec3) -> DVec3 {
        self.view.inverse().transform_vector3(direction).normalize()
    }
}
