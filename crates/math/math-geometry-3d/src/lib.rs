#![doc = include_str!("../README.md")]

//! The public seam is intentionally limited to finite coordinate values,
//! normalized rotations, and affine transforms. Scene, camera, mesh, and pose
//! semantics belong to capability owners rather than this module.

mod coordinates;
mod error;
mod matrix;
mod rotation;
mod transform;

pub use coordinates::{Point3, Point3d, Vector3, Vector3d};
pub use error::{Geometry3dError, Result};
pub use matrix::{Matrix3, Matrix3d, Matrix4, Matrix4d};
pub use rotation::{EulerOrder, Quaternion, Quaterniond, UnitQuaternion, UnitQuaterniond};
pub use transform::{AffineTransform3, AffineTransform3d, RigidTransform3, RigidTransform3d};
