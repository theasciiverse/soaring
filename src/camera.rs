//! A pinhole camera that can roll, for banking.

use crate::math::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// tan of half the vertical field of view.
    pub tan_y: f64,
    /// Picture width over height.
    pub aspect: f64,
}

impl Camera {
    /// Looking along `fwd`, rolled `roll` radians (positive: right wing down).
    pub fn new(pos: Vec3, fwd: Vec3, roll: f64, fov_y_deg: f64) -> Camera {
        let f = fwd.normalize();
        let world_up = Vec3::new(0.0, 1.0, 0.0);
        let r0 = world_up.cross(f).normalize();
        let u0 = f.cross(r0);
        let (s, c) = roll.sin_cos();
        let right = r0 * c - u0 * s;
        let up = u0 * c + r0 * s;
        Camera { pos, fwd: f, right, up, tan_y: (fov_y_deg.to_radians() / 2.0).tan(), aspect: 1.0 }
    }

    /// Ray direction for a point of the picture, -1..1 across and up.
    #[inline]
    pub fn ray_dir(&self, nx: f64, ny: f64) -> Vec3 {
        (self.fwd + self.right * (nx * self.tan_y * self.aspect) + self.up * (ny * self.tan_y)).normalize()
    }

    /// A point (relative to the camera) on the picture, -1..1, with its
    /// depth along the view; None behind the near plane.
    #[inline]
    pub fn project_rel(&self, v: Vec3) -> Option<(f64, f64, f64)> {
        let z = v.dot(self.fwd);
        if z < 0.3 {
            return None;
        }
        Some((v.dot(self.right) / (z * self.tan_y * self.aspect), v.dot(self.up) / (z * self.tan_y), z))
    }
}
