//! Orbit camera around the portrait.

use std::f64::consts::PI;

use glam::dcamera::rh::{proj::opengl::perspective, view::look_at_mat4};
use glam::{DMat4, DVec3};

use crate::lighting::Lighting;

/// Point the camera looks at: the middle of the face.
const TARGET: DVec3 = DVec3::new(0.0, 0.246, 0.018);
/// Vertical field of view (radians) of the usual lens.
const FIELD_OF_VIEW: f64 = 0.40;
pub const NEAR: f64 = 0.05;
pub const FAR: f64 = 5.0;

/// Where the portrait is taken from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Turn around the head (radians); 0 looks at the face from the front.
    pub yaw: f64,
    /// Tilt (radians); negative looks down from above.
    pub pitch: f64,
    /// Distance in meters, for the usual lens.
    pub distance: f64,
    /// Focal length compared with the usual lens. The camera moves along, so
    /// the head keeps its size: below 1 is a close, wide lens that enlarges
    /// the nose; above 1 is a far telephoto lens that flattens the face.
    pub lens: f64,
}

impl Default for Camera {
    /// Three-quarter view.
    fn default() -> Self {
        Self {
            yaw: 0.38,
            pitch: -0.06,
            distance: 1.0,
            lens: 1.0,
        }
    }
}

impl Camera {
    pub const FRONT: Self = Self {
        yaw: 0.0,
        pitch: 0.0,
        distance: 1.0,
        lens: 1.0,
    };

    /// Nearest camera that keeps the head in the picture.
    pub fn clamped(self) -> Self {
        let or = |value: f64, fallback: f64| if value.is_finite() { value } else { fallback };
        let default = Self::default();
        Self {
            yaw: or(self.yaw, default.yaw).clamp(-PI, PI),
            pitch: or(self.pitch, default.pitch).clamp(-0.9, 0.9),
            distance: or(self.distance, default.distance).clamp(0.72, 1.65),
            lens: or(self.lens, default.lens).clamp(0.5, 2.0),
        }
    }
}

/// Camera, place and image size of a portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub camera: Camera,
    pub lighting: Lighting,
    pub width: u32,
    pub height: u32,
    /// Drawn faster, with rougher hair, while something still moves.
    pub draft: bool,
}

impl View {
    /// Square portrait from the default camera.
    pub fn square(size: u32) -> Self {
        Self {
            camera: Camera::default(),
            lighting: Lighting::default(),
            width: size,
            height: size,
            draft: false,
        }
    }
}

/// Camera matrices of a view.
pub(crate) struct Lens {
    pub eye: DVec3,
    pub view: DMat4,
    pub projection: DMat4,
    pub field_of_view: f64,
}

impl Lens {
    pub fn new(view: &View) -> Self {
        let Camera {
            yaw,
            pitch,
            distance,
            lens,
        } = view.camera.clamped();
        let direction = DVec3::new(
            yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let eye = TARGET + direction * distance * lens;
        let field_of_view = if lens == 1.0 {
            FIELD_OF_VIEW
        } else {
            2.0 * ((FIELD_OF_VIEW / 2.0).tan() / lens).atan()
        };
        let aspect = f64::from(view.width) / f64::from(view.height);
        Self {
            eye,
            view: look_at_mat4(eye, TARGET, DVec3::Y),
            projection: perspective(field_of_view, aspect, NEAR, FAR),
            field_of_view,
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
