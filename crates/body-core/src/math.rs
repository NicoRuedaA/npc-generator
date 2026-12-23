//! Vectors in meters.

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] + b[k])
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] - b[k])
}

pub fn scale(a: Vec3, by: f64) -> Vec3 {
    a.map(|value| value * by)
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub fn lerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

pub fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A turn followed by a movement: the rows of the matrix, moved by the last column.
#[derive(Clone, Copy, Debug)]
pub struct Transform(pub [[f64; 4]; 3]);

impl Transform {
    /// Turn (quaternion x, y, z, w) that takes `from` to `to`.
    pub fn around(turn: [f32; 4], from: Vec3, to: Vec3) -> Self {
        let [x, y, z, w] = turn.map(f64::from);
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        Self(std::array::from_fn(|k| {
            let [a, b, c] = turn[k];
            [a, b, c, to[k] - dot(turn[k], from)]
        }))
    }

    pub fn direction(&self, [x, y, z]: Vec3) -> Vec3 {
        self.0.map(|[a, b, c, _]| a * x + b * y + c * z)
    }

    pub fn point(&self, [x, y, z]: Vec3) -> Vec3 {
        self.0.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    }

    /// Sum of transforms with weights that add up to one.
    pub fn blend(parts: impl IntoIterator<Item = (Self, f64)>) -> Self {
        let mut sum = [[0.0; 4]; 3];
        for (Self(part), weight) in parts {
            for (row, own) in sum.iter_mut().zip(part) {
                for (value, own) in row.iter_mut().zip(own) {
                    *value += own * weight;
                }
            }
        }
        Self(sum)
    }
}
