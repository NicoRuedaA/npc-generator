//! The average body and its shapes, written by `tools/build_body.py`.

/// Height (m) of the ground under the average body, and of the top of its head.
pub const GROUND: f64 = -1.30124;
pub const STATURE: f64 = 1.708;

static BODY: &[u8] = include_bytes!("../data/body.bin");

/// The shapes, in the order of the file.
#[derive(Clone, Copy)]
pub enum Shape {
    Man,
    Woman,
    ManHeavy,
    ManLean,
    ManMuscular,
    ManOld,
    WomanHeavy,
    WomanLean,
    WomanMuscular,
    WomanOld,
    /// All bones longer, once more their length.
    Taller,
    Legs,
    Shoulders,
    Waist,
    /// The first of those that only tell people apart.
    Own,
}

/// Joints that the clothes are measured by; the right ones follow the names of
/// GNM Body.
pub mod joint {
    pub const NECK: usize = 4;
    pub const HEAD: usize = 5;
    pub const SPINE: [usize; 4] = [0, 1, 2, 3];
    /// Shoulder, elbow and wrist; right and left.
    pub const ARMS: [[usize; 3]; 2] = [[9, 10, 11], [33, 34, 35]];
    /// Hip, knee and ankle; right and left.
    pub const LEGS: [[usize; 3]; 2] = [[56, 57, 58], [60, 61, 62]];
    /// Where the toes begin; right and left.
    pub const TOES: [usize; 2] = [59, 63];
}

/// How far every joint and point moves for one shape.
pub struct Movement {
    pub joints: Vec<[f32; 3]>,
    pub points: Vec<[f32; 3]>,
}

pub struct Data {
    /// How much of the generated head each of its points keeps.
    pub share: Vec<f32>,
    /// Points of the head surface that follow the body.
    pub active: Vec<u32>,
    /// These points and then the rest of the body, on the average body.
    pub points: Vec<[f32; 3]>,
    /// Distance along the arm and height over the ground of every point of
    /// head and body.
    pub places: Vec<[f32; 2]>,
    /// The body and the seam; the skin of the head is not included.
    pub triangles: Vec<[u32; 3]>,
    pub parents: Vec<Option<usize>>,
    pub joints: Vec<[f32; 3]>,
    pub shapes: Vec<Movement>,
    /// Joint that each part of the skeleton turns around.
    pub parts: Vec<usize>,
    /// The parts that each point follows, and how much of 255.
    pub follows: Vec<([u8; 4], [u8; 4])>,
    /// Turn of every part (quaternion) in every pose.
    pub poses: Vec<Vec<[f32; 4]>>,
}

struct Reader(&'static [u8]);

impl Reader {
    fn bytes(&mut self, count: usize) -> &'static [u8] {
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        taken
    }

    fn words(&mut self, count: usize) -> &'static [[u8; 4]] {
        self.bytes(count * 4).as_chunks::<4>().0
    }

    fn counts(&mut self, count: usize) -> Vec<u32> {
        let words = self.words(count).iter();
        words.map(|&word| u32::from_le_bytes(word)).collect()
    }

    fn numbers<const N: usize>(&mut self, count: usize) -> Vec<[f32; N]> {
        let numbers: Vec<f32> = self
            .words(count * N)
            .iter()
            .map(|&word| f32::from_le_bytes(word))
            .collect();
        numbers.as_chunks::<N>().0.to_vec()
    }

    fn movement(&mut self, joints: usize, points: usize) -> Movement {
        let [step] = self.numbers::<1>(1)[0];
        let joints = self.numbers(joints);
        let bytes = self.bytes((points * 6).next_multiple_of(4));
        let steps = bytes[..points * 6].as_chunks::<2>().0;
        let moved: Vec<f32> = steps
            .iter()
            .map(|&value| f32::from(i16::from_le_bytes(value)) * step)
            .collect();
        Movement {
            joints,
            points: moved.as_chunks::<3>().0.to_vec(),
        }
    }
}

impl Data {
    pub fn load() -> Self {
        let mut file = Reader(BODY);
        assert_eq!(file.bytes(8), b"SFBODY02", "body data format");
        let counts = file.counts(8);
        let [head, active, body, triangles, shapes, joints, parts, poses] =
            std::array::from_fn(|k| counts[k] as usize);
        let points = active + body;
        // The fields are read in the order of the file.
        let data = Self {
            share: {
                let bytes = file.bytes(head.next_multiple_of(4));
                let share = |&byte: &u8| f32::from(byte) / 255.0;
                bytes[..head].iter().map(share).collect()
            },
            active: file.counts(active),
            points: file.numbers(points),
            places: file.numbers(head + body),
            triangles: file.counts(triangles * 3).as_chunks::<3>().0.to_vec(),
            parents: {
                let parents = file.counts(joints).into_iter();
                parents
                    .map(|parent| usize::try_from(parent.cast_signed()).ok())
                    .collect()
            },
            joints: file.numbers(joints),
            shapes: (0..shapes).map(|_| file.movement(joints, points)).collect(),
            parts: {
                let parts = file.counts(parts).into_iter();
                parts.map(|joint| joint as usize).collect()
            },
            follows: {
                let bytes = file.bytes(points * 8).as_chunks::<4>().0.as_chunks::<2>().0;
                bytes.iter().map(|&[part, share]| (part, share)).collect()
            },
            poses: (0..poses).map(|_| file.numbers(parts)).collect(),
        };
        assert!(file.0.is_empty(), "body data size");
        data
    }
}
