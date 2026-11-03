//! Small backend-neutral 2D affine transform type.
//!
//! `Transform2D` is plain Rust data for logical/screen-space math in the
//! retained renderer and game-side helpers. It uses y-down coordinates, positive
//! screen-space radians, and `parent * child` composition where the child is
//! applied first. Backend handles, cameras, scene graphs, and host state do not
//! belong here.

use std::ops::Mul;

use glam::{vec2, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2D {
    pub m11: f32,
    pub m12: f32,
    pub m21: f32,
    pub m22: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Transform2D {
    pub const fn identity() -> Self {
        Self {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }

    pub const fn translation(offset: Vec2) -> Self {
        Self {
            tx: offset.x,
            ty: offset.y,
            ..Self::identity()
        }
    }

    pub const fn scale(scale: Vec2) -> Self {
        Self {
            m11: scale.x,
            m22: scale.y,
            ..Self::identity()
        }
    }

    pub const fn scale_uniform(scale: f32) -> Self {
        Self::scale(Vec2::splat(scale))
    }

    /// Skew: `x += y * skew.x` and `y += x * skew.y`. A shadow leaning
    /// with the light uses `skew(vec2(k, 0.0))`.
    pub const fn skew(skew: Vec2) -> Self {
        Self {
            m21: skew.x,
            m12: skew.y,
            ..Self::identity()
        }
    }

    pub fn rotation(radians: f32) -> Self {
        // Most sprites are not rotated, and these are costly on 32-bit ARM.
        if radians == 0.0 {
            return Self::identity();
        }
        let (sin, cos) = radians.sin_cos();
        Self {
            m11: cos,
            m12: sin,
            m21: -sin,
            m22: cos,
            tx: 0.0,
            ty: 0.0,
        }
    }

    pub fn transform_point(self, point: Vec2) -> Vec2 {
        vec2(
            point.x * self.m11 + point.y * self.m21 + self.tx,
            point.x * self.m12 + point.y * self.m22 + self.ty,
        )
    }

    /// The transform that undoes this one, or `None` when it squashes the
    /// plane flat (a zero scale) or is not finite.
    pub(crate) fn inverse(self) -> Option<Self> {
        let determinant = self.m11 * self.m22 - self.m21 * self.m12;
        if determinant == 0.0 || !determinant.is_finite() {
            return None;
        }
        let m11 = self.m22 / determinant;
        let m12 = -self.m12 / determinant;
        let m21 = -self.m21 / determinant;
        let m22 = self.m11 / determinant;
        Some(Self {
            m11,
            m12,
            m21,
            m22,
            tx: -(m11 * self.tx + m21 * self.ty),
            ty: -(m12 * self.tx + m22 * self.ty),
        })
    }
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Mul for Transform2D {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        Self {
            m11: self.m11 * rhs.m11 + self.m21 * rhs.m12,
            m12: self.m12 * rhs.m11 + self.m22 * rhs.m12,
            m21: self.m11 * rhs.m21 + self.m21 * rhs.m22,
            m22: self.m12 * rhs.m21 + self.m22 * rhs.m22,
            tx: self.m11 * rhs.tx + self.m21 * rhs.ty + self.tx,
            ty: self.m12 * rhs.tx + self.m22 * rhs.ty + self.ty,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_undoes_the_transform() {
        let transform = Transform2D::translation(vec2(30.0, -4.0))
            * Transform2D::rotation(0.7)
            * Transform2D::scale(vec2(2.0, 0.5))
            * Transform2D::skew(vec2(0.3, 0.0));
        let inverse = transform.inverse().unwrap();
        let point = vec2(12.0, -7.5);
        assert_point_close(
            inverse.transform_point(transform.transform_point(point)),
            point,
        );
        assert!(Transform2D::scale(vec2(0.0, 1.0)).inverse().is_none());
    }

    fn assert_point_close(actual: Vec2, expected: Vec2) {
        assert!(
            (actual.x - expected.x).abs() < 0.0001,
            "x: {actual:?} != {expected:?}"
        );
        assert!(
            (actual.y - expected.y).abs() < 0.0001,
            "y: {actual:?} != {expected:?}"
        );
    }

    #[test]
    fn identity_translation_scale_and_y_down_rotation() {
        assert_eq!(
            Transform2D::identity().transform_point(vec2(2.0, 3.0)),
            vec2(2.0, 3.0)
        );
        assert_eq!(
            Transform2D::translation(vec2(5.0, -1.0)).transform_point(vec2(2.0, 3.0)),
            vec2(7.0, 2.0)
        );
        assert_eq!(
            Transform2D::scale(vec2(2.0, 3.0)).transform_point(vec2(2.0, 3.0)),
            vec2(4.0, 9.0)
        );
        assert_eq!(
            Transform2D::scale_uniform(2.0).transform_point(vec2(2.0, 3.0)),
            vec2(4.0, 6.0)
        );
        assert_point_close(
            Transform2D::rotation(std::f32::consts::FRAC_PI_2).transform_point(vec2(1.0, 0.0)),
            vec2(0.0, 1.0),
        );
    }

    #[test]
    fn skew_offsets_each_axis_by_the_other() {
        assert_eq!(
            Transform2D::skew(vec2(0.5, 0.0)).transform_point(vec2(2.0, 4.0)),
            vec2(4.0, 4.0)
        );
        assert_eq!(
            Transform2D::skew(vec2(0.0, -1.0)).transform_point(vec2(2.0, 4.0)),
            vec2(2.0, 2.0)
        );
    }

    #[test]
    fn parent_child_composition_applies_child_first() {
        let parent = Transform2D::translation(vec2(10.0, 0.0));
        let child = Transform2D::scale_uniform(2.0);
        assert_eq!(
            (parent * child).transform_point(vec2(3.0, 4.0)),
            vec2(16.0, 8.0)
        );
    }
}
