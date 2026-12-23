//! Whole bodies for the faces of [`face_core`], always dressed.
//!
//! The body is that of Google's GNM Body, whose head has the same mesh as the
//! generated ones: both share the vertices of the seam around the neck.
//!
//! ```no_run
//! use body_core::{BodyGenerator, Clothes, Pose};
//! use face_core::{FaceGenerator, Presentation, Profile};
//!
//! let faces = FaceGenerator::new();
//! let bodies = BodyGenerator::new(&faces);
//! let profile = Profile::from_text("Player name", 24, Presentation::Neutral);
//! let figure = bodies.generate(&faces, &profile, Clothes::Kit, Pose::Standing);
//! println!("{} vertices", figure.body.positions.len());
//! ```

mod anatomy;
mod cloth;
mod data;
mod math;
mod piece;
mod shoes;
mod wardrobe;

use face_core::{
    Detail, Expression, Face, FaceGenerator, Gaze, Mesh, Neck, Profile, smooth_normals,
};

use anatomy::Anatomy;
use data::Data;
use math::Vec3;
use wardrobe::{Wardrobe, Wearer};

pub use wardrobe::{Clothes, Material};

/// How a player stands. Read off animations by `tools/fit_body.py`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pose {
    /// Relaxed, arms down.
    #[default]
    Standing,
    Ready,
    Waving,
    /// Both arms up.
    Celebrating,
    Talking,
    Walking,
    Running,
}

impl Pose {
    /// In the order of `tools/body-poses.json`.
    pub const ALL: [Self; 7] = [
        Self::Standing,
        Self::Ready,
        Self::Waving,
        Self::Celebrating,
        Self::Talking,
        Self::Walking,
        Self::Running,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Standing => "standing",
            Self::Ready => "ready",
            Self::Waving => "waving",
            Self::Celebrating => "celebrating",
            Self::Talking => "talking",
            Self::Walking => "walking",
            Self::Running => "running",
        }
    }
}

/// How to show a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub expression: Expression,
    pub gaze: Gaze,
    pub clothes: Clothes,
    pub pose: Pose,
    pub detail: Detail,
}

/// A player from head to toe.
#[derive(Clone, Debug)]
pub struct Figure {
    /// The head, on a neck that goes over into the body.
    pub face: Face,
    /// Clothes, and the skin that they leave bare, from the collar down. The
    /// texture coordinates are the distance along the arm from the shoulder
    /// (m, negative elsewhere) and the height over the ground (m) on the
    /// average body; on shoes, the height over their sole. The first value of
    /// the surface is the [`Material`].
    pub body: Mesh,
    /// Height (m) of the ground: the head stays in its place.
    pub ground: f64,
}

/// Makes bodies. Building one takes a moment, so share it.
pub struct BodyGenerator {
    data: Data,
    /// Triangles of the skin of head and body, over the points of the head and
    /// then those of the body.
    triangles: Vec<[u32; 3]>,
    /// Number of every point in the data; the head above the neck has none.
    numbers: Vec<u32>,
    wardrobe: Wardrobe,
}

impl BodyGenerator {
    /// The head comes from the generator that will also make the faces.
    pub fn new(faces: &FaceGenerator) -> Self {
        let data = Data::load();
        let topology = faces.topology();
        let head = data.share.len();
        assert_eq!(topology.points.len(), head, "the body is for another head");
        let skin = topology.parts.skin.start as usize..topology.parts.skin.end as usize;
        let skin = topology.indices[skin].as_chunks::<3>().0;
        let triangles: Vec<[u32; 3]> = skin
            .iter()
            .map(|triangle| triangle.map(|vertex| topology.sources[vertex as usize]))
            .chain(data.triangles.iter().copied())
            .collect();
        let mut numbers = vec![u32::MAX; data.places.len()];
        for (number, &v) in data.active.iter().enumerate() {
            numbers[v as usize] = number as u32;
        }
        for (v, number) in numbers.iter_mut().enumerate().skip(head) {
            *number = (v - head + data.active.len()) as u32;
        }
        Self {
            wardrobe: {
                // Clothes are cut where the surface follows the body: it does
                // up to well above the collar.
                let follows = |triangle: &&[u32; 3]| {
                    let has_number = |&v: &u32| numbers[v as usize] != u32::MAX;
                    triangle.iter().all(has_number)
                };
                let below: Vec<_> = triangles.iter().filter(follows).copied().collect();
                Wardrobe::new(&data, &below)
            },
            data,
            triangles,
            numbers,
        }
    }

    /// A player with its default expression and gaze, in full detail.
    pub fn generate(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        clothes: Clothes,
        pose: Pose,
    ) -> Figure {
        let look = Look {
            expression: Expression::of(profile),
            gaze: Gaze::of(profile),
            clothes,
            pose,
            detail: Detail::Full,
        };
        self.generate_with(faces, profile, look)
    }

    pub fn generate_with(&self, faces: &FaceGenerator, profile: &Profile, look: Look) -> Figure {
        let anatomy = Anatomy::of(&self.data, profile);
        let pose = anatomy.pose(&self.data, &self.data.poses[look.pose as usize]);
        let posed: Vec<Vec3> = anatomy
            .points
            .iter()
            .zip(&pose)
            .map(|(&point, turn)| turn.point(point))
            .collect();

        let mut neck = Neck {
            positions: vec![[0.0; 3]; self.data.share.len()],
            share: self.data.share.clone(),
        };
        for (&v, point) in self.data.active.iter().zip(&posed) {
            neck.positions[v as usize] = point.map(|value| value as f32);
        }
        let (face, shift) =
            faces.generate_on(&neck, profile, look.expression, look.gaze, look.detail);
        let topology = faces.topology();
        let head = topology.points.iter();
        let head = head.map(|&v| face.positions[v as usize].map(f64::from));
        let body = posed[self.data.active.len()..].iter();
        let body = body.map(|&point| math::add(point, shift));
        let points: Vec<Vec3> = head.chain(body).collect();
        let normals = smooth_normals(&points, &self.triangles);

        // The normals of the standing body, for all of its points.
        let mut standing = vec![[0.0; 3]; self.numbers.len()];
        for (rest, &number) in standing.iter_mut().zip(&self.numbers) {
            if let Some(&point) = anatomy.points.get(number as usize) {
                *rest = point;
            }
        }
        let around = smooth_normals(&standing, &self.triangles);
        let mut rest_normals = vec![[0.0; 3]; anatomy.points.len()];
        for (normal, &number) in around.iter().zip(&self.numbers) {
            if let Some(rest) = rest_normals.get_mut(number as usize) {
                *rest = normal.map(f64::from);
            }
        }

        let wearer = Wearer {
            data: &self.data,
            anatomy: &anatomy,
            numbers: &self.numbers,
            pose: &pose,
            points: &points,
            normals: &normals,
            rest_normals: &rest_normals,
            above_collar: &|point| face.bust.above_collar(point),
            fine: look.detail == Detail::Full,
        };
        let body = wearer.dress(&self.wardrobe, profile, look.clothes);
        let ground = body.positions.iter().map(|point| f64::from(point[1]));
        Figure {
            ground: ground.fold(f64::INFINITY, f64::min),
            face,
            body,
        }
    }
}
