//! The average body, written by `tools/build_body.py`.

/// Height (m) of the ground under the average body.
pub const GROUND: f64 = -1.30124;

static BODY: &[u8] = include_bytes!("../data/body.bin");

pub struct Data {
    /// Points of the head surface on the average body.
    pub head: Vec<[f32; 3]>,
    /// How much of the generated head each of them keeps.
    pub share: Vec<f32>,
    /// Points of the rest of the body, numbered after those of the head.
    pub body: Vec<[f32; 3]>,
    /// Distance along the arm and height over the ground of every point.
    pub places: Vec<[f32; 2]>,
    /// The body and the seam; the skin of the head is not included.
    pub triangles: Vec<[u32; 3]>,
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

    fn numbers<const N: usize>(&mut self, count: usize) -> Vec<[f32; N]> {
        let numbers: Vec<f32> = self
            .words(count * N)
            .iter()
            .map(|&word| f32::from_le_bytes(word))
            .collect();
        numbers.as_chunks::<N>().0.to_vec()
    }
}

impl Data {
    pub fn load() -> Self {
        let mut file = Reader(BODY);
        assert_eq!(file.bytes(8), b"SFBODY01", "body data format");
        let counts = file.words(3);
        let [head, body, triangles] = [0, 1, 2].map(|k| u32::from_le_bytes(counts[k]) as usize);
        let data = Self {
            head: file.numbers(head),
            share: {
                let bytes = file.bytes(head.next_multiple_of(4));
                let share = |&byte: &u8| f32::from(byte) / 255.0;
                bytes[..head].iter().map(share).collect()
            },
            body: file.numbers(body),
            places: file.numbers(head + body),
            triangles: {
                let corners: Vec<u32> = file
                    .words(triangles * 3)
                    .iter()
                    .map(|&word| u32::from_le_bytes(word))
                    .collect();
                corners.as_chunks::<3>().0.to_vec()
            },
        };
        assert!(file.0.is_empty(), "body data size");
        data
    }
}
