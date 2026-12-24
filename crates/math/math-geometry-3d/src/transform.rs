//! Rigid and affine transforms.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::coordinates::{Point3, Point3d, Vector3, Vector3d};
use crate::error::{Geometry3dError, Result};
use crate::matrix::{Matrix3, Matrix3d, Matrix4, Matrix4d};
use crate::rotation::{UnitQuaternion, UnitQuaterniond};

macro_rules! impl_transform_deserialize {
    (
        $transform:ident,
        $wire:ident,
        $first:ident: $first_type:ty,
        $second:ident: $second_type:ty
    ) => {
        #[derive(Deserialize)]
        struct $wire {
            $first: $first_type,
            $second: $second_type,
        }

        impl<'de> Deserialize<'de> for $transform {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let wire = $wire::deserialize(deserializer)?;
                Self::new(wire.$first, wire.$second).map_err(D::Error::custom)
            }
        }
    };
}

/// A rotation and translation transform. Points are rotated then translated;
/// vectors are only rotated.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RigidTransform3d {
    rotation: UnitQuaterniond,
    translation: Vector3d,
}

impl RigidTransform3d {
    /// Identity transform.
    pub const IDENTITY: Self = Self {
        rotation: UnitQuaterniond::IDENTITY,
        translation: Vector3d::ZERO,
    };
    /// Creates a rigid transform.
    pub const fn new(rotation: UnitQuaterniond, translation: Vector3d) -> Result<Self> {
        Ok(Self {
            rotation,
            translation,
        })
    }
    /// Rotation component.
    pub const fn rotation(self) -> UnitQuaterniond {
        self.rotation
    }
    /// Translation component.
    pub const fn translation(self) -> Vector3d {
        self.translation
    }
    /// Applies this transform to a point.
    pub fn apply_point(self, point: Point3d) -> Result<Point3d> {
        let rotated = self
            .rotation
            .rotate_vector(Vector3d::new(point.x, point.y, point.z)?)?;
        Point3d::ORIGIN
            .translate(rotated)?
            .translate(self.translation)
    }
    /// Applies this transform to a vector.
    pub fn apply_vector(self, vector: Vector3d) -> Result<Vector3d> {
        self.rotation.rotate_vector(vector)
    }
    /// Composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        Self::new(
            self.rotation.compose(rhs.rotation)?,
            self.rotation
                .rotate_vector(rhs.translation)?
                .plus(self.translation)?,
        )
    }
    /// Inverse transform.
    pub fn inverse(self) -> Result<Self> {
        let rotation = self.rotation.inverse();
        Self::new(
            rotation,
            rotation.rotate_vector(self.translation.scale(-1.0)?)?,
        )
    }
    /// Converts to an affine matrix representation.
    pub fn to_affine(self) -> Result<AffineTransform3d> {
        AffineTransform3d::new(self.rotation.to_matrix3()?, self.translation)
    }
    /// Checked conversion to f32.
    pub fn to_f32_checked(self) -> Result<RigidTransform3> {
        RigidTransform3::new(
            self.rotation.to_f32_checked()?,
            self.translation.to_f32_checked()?,
        )
    }
}

impl_transform_deserialize!(
    RigidTransform3d,
    RigidTransform3dWire,
    rotation: UnitQuaterniond,
    translation: Vector3d
);

/// A rotation and translation f32 transform.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RigidTransform3 {
    rotation: UnitQuaternion,
    translation: Vector3,
}

impl RigidTransform3 {
    /// Identity transform.
    pub const IDENTITY: Self = Self {
        rotation: UnitQuaternion::IDENTITY,
        translation: Vector3::ZERO,
    };
    /// Creates a rigid transform.
    pub const fn new(rotation: UnitQuaternion, translation: Vector3) -> Result<Self> {
        Ok(Self {
            rotation,
            translation,
        })
    }
    /// Rotation component.
    pub const fn rotation(self) -> UnitQuaternion {
        self.rotation
    }
    /// Translation component.
    pub const fn translation(self) -> Vector3 {
        self.translation
    }
    /// Applies this transform to a point.
    pub fn apply_point(self, point: Point3) -> Result<Point3> {
        self.to_f64().apply_point(point.into())?.to_f32_checked()
    }
    /// Applies this transform to a vector.
    pub fn apply_vector(self, vector: Vector3) -> Result<Vector3> {
        self.to_f64().apply_vector(vector.into())?.to_f32_checked()
    }
    /// Composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        self.to_f64().compose(rhs.to_f64())?.to_f32_checked()
    }
    /// Inverse transform.
    pub fn inverse(self) -> Result<Self> {
        self.to_f64().inverse()?.to_f32_checked()
    }
    /// Converts to f64 without loss.
    pub fn to_f64(self) -> RigidTransform3d {
        RigidTransform3d {
            rotation: self.rotation.to_f64(),
            translation: self.translation.into(),
        }
    }
}

impl_transform_deserialize!(
    RigidTransform3,
    RigidTransform3Wire,
    rotation: UnitQuaternion,
    translation: Vector3
);

/// An affine linear transform and translation. The linear term may include
/// scale or shear; perspective matrices are deliberately excluded.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AffineTransform3d {
    linear: Matrix3d,
    translation: Vector3d,
}

impl AffineTransform3d {
    /// Identity transform.
    pub const IDENTITY: Self = Self {
        linear: Matrix3d::IDENTITY,
        translation: Vector3d::ZERO,
    };
    /// Creates an affine transform from its linear and translation terms.
    pub const fn new(linear: Matrix3d, translation: Vector3d) -> Result<Self> {
        Ok(Self {
            linear,
            translation,
        })
    }
    /// Builds from a row-major homogeneous affine matrix.
    pub fn from_matrix4(matrix: Matrix4d) -> Result<Self> {
        let r = matrix.rows;
        if r[3][0].abs() > f64::EPSILON
            || r[3][1].abs() > f64::EPSILON
            || r[3][2].abs() > f64::EPSILON
            || (r[3][3] - 1.0).abs() > f64::EPSILON
        {
            return Err(Geometry3dError::NonAffineMatrix);
        }
        Self::new(
            Matrix3d::new([
                [r[0][0], r[0][1], r[0][2]],
                [r[1][0], r[1][1], r[1][2]],
                [r[2][0], r[2][1], r[2][2]],
            ])?,
            Vector3d::new(r[0][3], r[1][3], r[2][3])?,
        )
    }
    /// Linear term.
    pub const fn linear(self) -> Matrix3d {
        self.linear
    }
    /// Translation term.
    pub const fn translation(self) -> Vector3d {
        self.translation
    }
    /// Applies this transform to a point.
    pub fn apply_point(self, point: Point3d) -> Result<Point3d> {
        let result = self
            .linear
            .apply_vector(Vector3d::new(point.x, point.y, point.z)?)?
            .plus(self.translation)?;
        Point3d::new(result.x, result.y, result.z)
    }
    /// Applies only the linear term to a vector.
    pub fn apply_vector(self, vector: Vector3d) -> Result<Vector3d> {
        self.linear.apply_vector(vector)
    }
    /// Composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        Self::new(
            self.linear.compose(rhs.linear)?,
            self.linear
                .apply_vector(rhs.translation)?
                .plus(self.translation)?,
        )
    }
    /// Inverse transform, rejecting singular linear terms.
    pub fn inverse(self) -> Result<Self> {
        let linear = self.linear.inverse()?;
        Self::new(linear, linear.apply_vector(self.translation.scale(-1.0)?)?)
    }
    /// Homogeneous row-major matrix representation.
    pub fn to_matrix4(self) -> Matrix4d {
        let m = self.linear.rows;
        Matrix4d {
            rows: [
                [m[0][0], m[0][1], m[0][2], self.translation.x],
                [m[1][0], m[1][1], m[1][2], self.translation.y],
                [m[2][0], m[2][1], m[2][2], self.translation.z],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
    /// Checked conversion to f32.
    pub fn to_f32_checked(self) -> Result<AffineTransform3> {
        AffineTransform3::new(
            self.linear.to_f32_checked()?,
            self.translation.to_f32_checked()?,
        )
    }
}

impl_transform_deserialize!(
    AffineTransform3d,
    AffineTransform3dWire,
    linear: Matrix3d,
    translation: Vector3d
);

/// An f32 affine linear transform and translation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AffineTransform3 {
    linear: Matrix3,
    translation: Vector3,
}

impl_transform_deserialize!(
    AffineTransform3,
    AffineTransform3Wire,
    linear: Matrix3,
    translation: Vector3
);

impl AffineTransform3 {
    /// Identity transform.
    pub const IDENTITY: Self = Self {
        linear: Matrix3::IDENTITY,
        translation: Vector3::ZERO,
    };
    /// Creates an affine transform from its linear and translation terms.
    pub const fn new(linear: Matrix3, translation: Vector3) -> Result<Self> {
        Ok(Self {
            linear,
            translation,
        })
    }
    /// Builds from a row-major homogeneous affine matrix.
    pub fn from_matrix4(matrix: Matrix4) -> Result<Self> {
        AffineTransform3d::from_matrix4(matrix.to_f64())?.to_f32_checked()
    }
    /// Applies this transform to a point.
    pub fn apply_point(self, point: Point3) -> Result<Point3> {
        self.to_f64().apply_point(point.into())?.to_f32_checked()
    }
    /// Applies only the linear term to a vector.
    pub fn apply_vector(self, vector: Vector3) -> Result<Vector3> {
        self.to_f64().apply_vector(vector.into())?.to_f32_checked()
    }
    /// Composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        self.to_f64().compose(rhs.to_f64())?.to_f32_checked()
    }
    /// Inverse transform, rejecting singular linear terms.
    pub fn inverse(self) -> Result<Self> {
        self.to_f64().inverse()?.to_f32_checked()
    }
    /// Converts to f64 without loss.
    pub fn to_f64(self) -> AffineTransform3d {
        AffineTransform3d {
            linear: self.linear.to_f64(),
            translation: self.translation.into(),
        }
    }
}
