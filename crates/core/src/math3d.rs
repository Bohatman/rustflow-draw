//! 3D vector math, camera projection/unprojection, and directional face shading for 3D Canvas mode.

use crate::scene::ColorRgba;
use crate::{Point, Viewport};
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Neg, Sub};

/// 3D vector in canvas world space where `(x, y)` match 2D canvas coordinates and `z >= 0` is up.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            Self {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
            }
        } else {
            Self::ZERO
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
            z: self.z + rhs.z,
        }
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
            z: self.z - rhs.z,
        }
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;

    fn mul(self, rhs: f32) -> Self::Output {
        Self {
            x: self.x * rhs,
            y: self.y * rhs,
            z: self.z * rhs,
        }
    }
}

impl Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
}

/// 3D camera projection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProjectionMode {
    #[default]
    Perspective,
    Orthographic,
}

/// Orbiting 3D camera anchored to the 2D `Viewport` canvas center.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera3D {
    pub enabled: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub projection: ProjectionMode,
    /// Smoothly interpolated `0.0..=1.0` transition between flat 2D (`0.0`) and 3D (`1.0`).
    pub blend: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            enabled: false,
            yaw: -0.55,
            pitch: 0.88,
            fov_deg: 42.0,
            projection: ProjectionMode::Perspective,
            blend: 0.0,
        }
    }
}

impl Camera3D {
    const MIN_DENOM_PX: f32 = 40.0;

    #[inline]
    fn clamped_blend(&self) -> f32 {
        if self.blend.is_finite() {
            self.blend.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    #[inline]
    pub fn effective_yaw(&self) -> f32 {
        let yaw = if self.yaw.is_finite() { self.yaw } else { 0.0 };
        yaw * self.clamped_blend()
    }

    #[inline]
    pub fn effective_pitch(&self) -> f32 {
        let pitch = if self.pitch.is_finite() {
            self.pitch.clamp(0.0, 1.52)
        } else {
            0.0
        };
        pitch * self.clamped_blend()
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.enabled || self.clamped_blend() > 0.001
    }

    #[inline]
    fn effective_focal_px(&self) -> f32 {
        let fov = if self.fov_deg.is_finite() {
            self.fov_deg.clamp(10.0, 120.0)
        } else {
            42.0
        };
        let half_fov_tan = (fov.to_radians() * 0.5).tan().max(0.15);
        let base_focal = 1150.0 / half_fov_tan;
        base_focal / self.clamped_blend().max(1e-4)
    }

    /// Project a 3D world point `(x, y, z)` to `(screen_point, depth_toward_camera, scale_factor)`.
    ///
    /// - `(x, y)` are canvas world coordinates; `z >= 0` is UP toward the viewer.
    /// - Larger returned `depth` means closer to the camera (painter's sort ascending by depth).
    /// - When `self.blend <= 1e-4`, matches `vp.world_to_screen` 1:1.
    pub fn project(
        &self,
        world: Vec3,
        vp: &Viewport,
        canvas_center: Point,
    ) -> Option<(Point, f32, f32)> {
        if !world.x.is_finite()
            || !world.y.is_finite()
            || !world.z.is_finite()
            || !vp.zoom.is_finite()
            || vp.zoom <= 1e-6
            || !canvas_center.x.is_finite()
            || !canvas_center.y.is_finite()
        {
            return None;
        }
        let blend = self.clamped_blend();
        if blend <= 1e-4 {
            return Some((
                vp.world_to_screen(Point::new(world.x, world.y)),
                0.0,
                vp.zoom,
            ));
        }

        let pivot = vp.screen_to_world(canvas_center);
        let rel_x = world.x - pivot.x;
        let rel_y = world.y - pivot.y;
        let rel_z = world.z;

        let eyaw = self.effective_yaw();
        let epitch = self.effective_pitch();
        let (sy, cy) = eyaw.sin_cos();
        let (sp, cp) = epitch.sin_cos();

        // Rotate around Z by eyaw.
        let rx = rel_x * cy - rel_y * sy;
        let ry = rel_x * sy + rel_y * cy;
        let rz = rel_z;

        // Tilt around X by epitch.
        let cam_x = rx;
        let cam_y = ry * cp - rz * sp;
        let cam_z = ry * sp + rz * cp;

        let p = match self.projection {
            ProjectionMode::Orthographic => 1.0,
            ProjectionMode::Perspective => {
                let focal_px = self.effective_focal_px();
                let dz_px = cam_z * vp.zoom;
                let denom = focal_px - dz_px;
                if denom <= Self::MIN_DENOM_PX {
                    return None;
                }
                focal_px / denom
            }
        };

        let scale = vp.zoom * p;
        let screen = Point::new(
            canvas_center.x + cam_x * scale,
            canvas_center.y + cam_y * scale,
        );
        Some((screen, cam_z, scale))
    }

    /// Exact analytical inverse of [`Self::project`] onto the horizontal plane `z = plane_z`.
    pub fn unproject_to_plane_z(
        &self,
        screen: Point,
        plane_z: f32,
        vp: &Viewport,
        canvas_center: Point,
    ) -> Option<Point> {
        if !screen.x.is_finite()
            || !screen.y.is_finite()
            || !plane_z.is_finite()
            || !vp.zoom.is_finite()
            || vp.zoom.abs() < 1e-6
            || !canvas_center.x.is_finite()
            || !canvas_center.y.is_finite()
        {
            return None;
        }
        if self.clamped_blend() <= 1e-4 {
            return Some(vp.screen_to_world(screen));
        }

        let zoom = vp.zoom;

        let sx = screen.x - canvas_center.x;
        let sy_scr = screen.y - canvas_center.y;

        let eyaw = self.effective_yaw();
        let epitch = self.effective_pitch();
        let (sy, cy) = eyaw.sin_cos();
        let (sp, cp) = epitch.sin_cos();
        let rz = plane_z;

        let (rx, ry) = match self.projection {
            ProjectionMode::Orthographic => {
                if cp.abs() < 1e-5 {
                    return None;
                }
                let ry = (sy_scr / zoom + rz * sp) / cp;
                let rx = sx / zoom;
                (rx, ry)
            }
            ProjectionMode::Perspective => {
                let focal_px = self.effective_focal_px();
                let denom_y = zoom * (focal_px * cp + sy_scr * sp);
                if denom_y.abs() < 1e-5 {
                    return None;
                }
                let ry = (sy_scr * focal_px + rz * zoom * (focal_px * sp - sy_scr * cp)) / denom_y;
                let cam_z = ry * sp + rz * cp;
                let dz_px = cam_z * zoom;
                let denom = focal_px - dz_px;
                if denom <= Self::MIN_DENOM_PX {
                    return None;
                }
                let p = focal_px / denom;
                let rx = sx / (zoom * p);
                (rx, ry)
            }
        };

        // Invert Z rotation by eyaw.
        if !rx.is_finite() || !ry.is_finite() {
            return None;
        }
        let rel_x = rx * cy + ry * sy;
        let rel_y = -rx * sy + ry * cy;
        let pivot = vp.screen_to_world(canvas_center);
        Some(Point::new(pivot.x + rel_x, pivot.y + rel_y))
    }

    /// Apply directional key-light shading to a face color given its world-space normal.
    pub fn shade_face(base: ColorRgba, normal: Vec3) -> ColorRgba {
        let light = Vec3::new(-0.42, -0.48, 0.77).normalized();
        let ndotl = normal.normalized().dot(light).max(0.0);
        let factor = (0.58 + 0.48 * ndotl).clamp(0.45, 1.12);
        ColorRgba::new(
            (base.r * factor).clamp(0.0, 1.0),
            (base.g * factor).clamp(0.0, 1.0),
            (base.b * factor).clamp(0.0, 1.0),
            base.a,
        )
    }

    pub fn reset_isometric(&mut self) {
        self.enabled = true;
        self.yaw = -std::f32::consts::FRAC_PI_4;
        self.pitch = 0.9553;
        self.projection = ProjectionMode::Orthographic;
    }

    pub fn reset_perspective(&mut self) {
        self.enabled = true;
        self.yaw = -0.55;
        self.pitch = 0.88;
        self.fov_deg = 42.0;
        self.projection = ProjectionMode::Perspective;
    }

    pub fn set_front(&mut self) {
        self.enabled = true;
        self.yaw = 0.0;
        self.pitch = 1.15;
    }

    pub fn set_side(&mut self) {
        self.enabled = true;
        self.yaw = -std::f32::consts::FRAC_PI_2;
        self.pitch = 1.15;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec3_basic_operations() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, -5.0, 6.0);
        assert_eq!(a + b, Vec3::new(5.0, -3.0, 9.0));
        assert_eq!(a - b, Vec3::new(-3.0, 7.0, -3.0));
        assert_eq!(a * 2.0, Vec3::new(2.0, 4.0, 6.0));
        assert_eq!(-a, Vec3::new(-1.0, -2.0, -3.0));
        assert!((a.dot(b) - 12.0).abs() < 1e-5);
        assert_eq!(
            Vec3::new(1.0, 0.0, 0.0).cross(Vec3::new(0.0, 1.0, 0.0)),
            Vec3::new(0.0, 0.0, 1.0)
        );
        let n = Vec3::new(3.0, 4.0, 0.0).normalized();
        assert!((n.length() - 1.0).abs() < 1e-5);
        assert_eq!(Vec3::ZERO.normalized(), Vec3::ZERO);
        assert_eq!(Vec3::ZERO.lerp(Vec3::new(10.0, 20.0, 30.0), 0.5), Vec3::new(5.0, 10.0, 15.0));
    }

    #[test]
    fn camera_2d_blend_zero_matches_viewport_exact() {
        let cam = Camera3D::default();
        assert!(!cam.is_active());
        let mut vp = Viewport::new(1280.0, 720.0);
        vp.pan = Point::new(120.0, -45.0);
        vp.zoom = 1.35;
        let center = Point::new(640.0, 360.0);

        let w = Vec3::new(210.0, 340.0, 25.0);
        let (scr, depth, scale) = cam.project(w, &vp, center).unwrap();
        let expected = vp.world_to_screen(Point::new(w.x, w.y));
        assert!((scr.x - expected.x).abs() < 1e-4);
        assert!((scr.y - expected.y).abs() < 1e-4);
        assert_eq!(depth, 0.0);
        assert_eq!(scale, vp.zoom);

        let back = cam.unproject_to_plane_z(scr, 25.0, &vp, center).unwrap();
        assert!((back.x - w.x).abs() < 1e-3);
        assert!((back.y - w.y).abs() < 1e-3);
    }

    #[test]
    fn camera_project_unproject_roundtrip_all_modes() {
        let mut vp = Viewport::new(1280.0, 720.0);
        vp.pan = Point::new(150.0, 90.0);
        vp.zoom = 1.2;
        let center = Point::new(640.0, 360.0);

        let yaws = [-1.2_f32, -0.55, 0.0, 0.65, 1.4];
        let pitches = [0.2_f32, 0.6, 0.88, 1.25];
        let blends = [0.25_f32, 0.6, 1.0];
        let plane_zs = [0.0_f32, 24.0, 60.0];
        let modes = [ProjectionMode::Perspective, ProjectionMode::Orthographic];
        let test_points = [
            Point::new(0.0, 0.0),
            Point::new(320.0, 180.0),
            Point::new(-140.0, 260.0),
            Point::new(500.0, -90.0),
        ];

        for &mode in &modes {
            for &yaw in &yaws {
                for &pitch in &pitches {
                    for &blend in &blends {
                        let cam = Camera3D {
                            enabled: true,
                            yaw,
                            pitch,
                            fov_deg: 42.0,
                            projection: mode,
                            blend,
                        };
                        for &pz in &plane_zs {
                            for &pt in &test_points {
                                let world = Vec3::new(pt.x, pt.y, pz);
                                let (scr, _depth, _scale) =
                                    cam.project(world, &vp, center).expect("should project");
                                let recovered = cam
                                    .unproject_to_plane_z(scr, pz, &vp, center)
                                    .expect("should unproject");
                                let err = ((recovered.x - pt.x).powi(2)
                                    + (recovered.y - pt.y).powi(2))
                                .sqrt();
                                assert!(
                                    err < 1e-2,
                                    "roundtrip error {err} for mode={mode:?} yaw={yaw} pitch={pitch} blend={blend} z={pz} pt={pt:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn shade_face_differentiates_top_left_right() {
        let base = ColorRgba::new(0.6, 0.7, 0.9, 1.0);
        let top = Camera3D::shade_face(base, Vec3::new(0.0, 0.0, 1.0));
        let left = Camera3D::shade_face(base, Vec3::new(-1.0, 0.0, 0.0));
        let right = Camera3D::shade_face(base, Vec3::new(1.0, 0.0, 0.0));
        assert!(top.r > left.r, "top should be brighter than left");
        assert!(left.r > right.r, "left should be brighter than right");
        assert_eq!(top.a, base.a);
    }

    #[test]
    fn camera_presets_configure_expected_modes() {
        let mut cam = Camera3D::default();
        cam.reset_isometric();
        assert!(cam.enabled);
        assert_eq!(cam.projection, ProjectionMode::Orthographic);

        cam.reset_perspective();
        assert_eq!(cam.projection, ProjectionMode::Perspective);
        assert!((cam.yaw - (-0.55)).abs() < 1e-5);

        cam.set_front();
        assert!((cam.yaw - 0.0).abs() < 1e-5);

        cam.set_side();
        assert!((cam.yaw - (-std::f32::consts::FRAC_PI_2)).abs() < 1e-5);
    }

    #[test]
    fn camera_edge_cases_nan_zero_zoom_and_clamping() {
        let mut vp = Viewport::new(800.0, 600.0);
        let center = Point::new(400.0, 300.0);

        let cam_nan = Camera3D {
            enabled: true,
            yaw: f32::NAN,
            pitch: f32::NAN,
            fov_deg: f32::NAN,
            projection: ProjectionMode::Perspective,
            blend: f32::NAN,
        };
        assert!(!cam_nan.effective_yaw().is_nan());
        assert!(!cam_nan.effective_pitch().is_nan());
        assert!(cam_nan.project(Vec3::new(10.0, 20.0, 0.0), &vp, center).is_some());
        assert!(cam_nan.project(Vec3::new(f32::NAN, 0.0, 0.0), &vp, center).is_none());
        assert!(cam_nan.unproject_to_plane_z(Point::new(f32::NAN, 0.0), 0.0, &vp, center).is_none());

        let cam_extreme = Camera3D {
            enabled: true,
            yaw: 0.5,
            pitch: 10.0,
            fov_deg: 2.0,
            projection: ProjectionMode::Perspective,
            blend: 5.0,
        };
        assert!(cam_extreme.effective_pitch() <= 1.52 + 1e-5);
        assert!(cam_extreme.project(Vec3::new(100.0, 100.0, 0.0), &vp, center).is_some());

        vp.zoom = 0.0;
        assert!(cam_extreme.project(Vec3::new(100.0, 100.0, 0.0), &vp, center).is_none());
        assert!(cam_extreme.unproject_to_plane_z(center, 0.0, &vp, center).is_none());
    }
}
