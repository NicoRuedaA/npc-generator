//! Whole bodies for the faces of [`face_core`], always dressed.
//!
//! The body is that of Google's GNM Body, whose head has the same mesh as the
//! generated ones: both share the vertices of the seam around the neck.
//!
//! ```no_run
//! use body_core::BodyGenerator;
//! use face_core::{Detail, FaceGenerator, Presentation, Profile};
//!
//! let (faces, bodies) = (FaceGenerator::new(), BodyGenerator::new());
//! let profile = Profile::from_text("Player name", 24, Presentation::Neutral);
//! let figure = bodies.generate(&faces, &profile, Detail::Full);
//! println!("{} vertices", figure.body.positions.len());
//! ```

mod data;
mod dress;

use face_core::{Detail, Expression, Face, FaceGenerator, Gaze, Mesh, Neck, Profile};

use data::Data;

pub use dress::{HEM, SLEEVE, SOCK, SOLE, WAIST};

/// A player from head to toe.
#[derive(Clone, Debug)]
pub struct Figure {
    /// The head, on a neck that goes over into the body.
    pub face: Face,
    /// Body and clothes from the collar down. The first texture coordinate is
    /// the distance along the arm from the shoulder (m, negative elsewhere),
    /// the second one the height over the ground (m). The third value of the
    /// surface is the distance to the collar (m), up to a few centimeters.
    pub body: Mesh,
    /// Height (m) of the ground: the middle of the head stays in its place.
    pub ground: f64,
}

/// Makes bodies. Building one takes a moment, so share it.
pub struct BodyGenerator {
    data: Data,
    neck: Neck,
}

impl Default for BodyGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl BodyGenerator {
    pub fn new() -> Self {
        let data = Data::load();
        Self {
            neck: Neck {
                positions: data.head.clone(),
                share: data.share.clone(),
            },
            data,
        }
    }

    /// A player with its default expression and gaze.
    pub fn generate(&self, faces: &FaceGenerator, profile: &Profile, detail: Detail) -> Figure {
        let (expression, gaze) = (Expression::of(profile), Gaze::of(profile));
        self.generate_with(faces, profile, expression, gaze, detail)
    }

    pub fn generate_with(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        expression: Expression,
        gaze: Gaze,
        detail: Detail,
    ) -> Figure {
        let (face, shift) = faces.generate_on(&self.neck, profile, expression, gaze, detail);
        let (points, triangles) = self.surface(faces, &face, shift);
        let body = dress::dress(&points, &triangles, &self.data.places, &face.bust);
        Figure {
            face,
            body,
            ground: data::GROUND + shift[1],
        }
    }

    /// The skin of head and body as one closed surface.
    fn surface(
        &self,
        faces: &FaceGenerator,
        face: &Face,
        shift: [f64; 3],
    ) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        let topology = faces.topology();
        assert_eq!(topology.points.len(), self.data.head.len());
        let head = topology.points.iter().map(|&v| face.positions[v as usize]);
        let head = head.map(|point| point.map(f64::from));
        let body = self.data.body.iter().map(|point| {
            let point = point.map(f64::from);
            std::array::from_fn(|k| point[k] + shift[k])
        });
        let points = head.chain(body).collect();
        let skin = topology.parts.skin.start as usize..topology.parts.skin.end as usize;
        let skin = topology.indices[skin].as_chunks::<3>().0;
        let triangles = skin
            .iter()
            .map(|triangle| triangle.map(|vertex| topology.sources[vertex as usize]))
            .chain(self.data.triangles.iter().copied())
            .collect();
        (points, triangles)
    }
}
