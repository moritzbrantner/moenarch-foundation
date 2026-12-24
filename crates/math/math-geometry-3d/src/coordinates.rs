//! Vectors and points in both precisions.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{as_f32, finite32, finite64, Geometry3dError, Result};

#[derive(Deserialize)]
struct CoordinatesWire<T> {
    x: T,
    y: T,
    z: T,
}

macro_rules! define_vector_point {
    ($vector:ident, $point:ident, $scalar:ty, $finite:ident, $zero:expr, $one:expr) => {
        /// A finite displacement in three-dimensional space.
        #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
        pub struct $vector {
            pub(crate) x: $scalar,
            pub(crate) y: $scalar,
            pub(crate) z: $scalar,
        }

        impl<'de> Deserialize<'de> for $vector {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let wire = CoordinatesWire::<$scalar>::deserialize(deserializer)?;
                Self::new(wire.x, wire.y, wire.z).map_err(D::Error::custom)
            }
        }

        impl $vector {
            /// The zero displacement.
            pub const ZERO: Self = Self {
                x: $zero,
                y: $zero,
                z: $zero,
            };
            /// Unit x axis.
            pub const X: Self = Self {
                x: $one,
                y: $zero,
                z: $zero,
            };
            /// Unit y axis.
            pub const Y: Self = Self {
                x: $zero,
                y: $one,
                z: $zero,
            };
            /// Unit z axis.
            pub const Z: Self = Self {
                x: $zero,
                y: $zero,
                z: $one,
            };

            /// Creates a finite vector.
            pub fn new(x: $scalar, y: $scalar, z: $scalar) -> Result<Self> {
                Ok(Self {
                    x: $finite(x, "vector x")?,
                    y: $finite(y, "vector y")?,
                    z: $finite(z, "vector z")?,
                })
            }
            /// x component.
            pub const fn x(self) -> $scalar {
                self.x
            }
            /// y component.
            pub const fn y(self) -> $scalar {
                self.y
            }
            /// z component.
            pub const fn z(self) -> $scalar {
                self.z
            }
            /// Components in x, y, z order.
            pub const fn components(self) -> [$scalar; 3] {
                [self.x, self.y, self.z]
            }
            /// Dot product, rejecting overflow into a non-finite result.
            pub fn dot(self, rhs: Self) -> Result<$scalar> {
                $finite(
                    self.x.mul_add(rhs.x, self.y.mul_add(rhs.y, self.z * rhs.z)),
                    "dot product",
                )
            }
            /// Cross product.
            pub fn cross(self, rhs: Self) -> Result<Self> {
                Self::new(
                    self.y.mul_add(rhs.z, -(self.z * rhs.y)),
                    self.z.mul_add(rhs.x, -(self.x * rhs.z)),
                    self.x.mul_add(rhs.y, -(self.y * rhs.x)),
                )
            }
            /// Euclidean magnitude.
            pub fn magnitude(self) -> Result<$scalar> {
                self.dot(self)
                    .and_then(|value| $finite(value.sqrt(), "vector magnitude"))
            }
            /// Unit-length version of this vector.
            pub fn normalized(self) -> Result<Self> {
                let magnitude = self.magnitude()?;
                if magnitude <= <$scalar>::EPSILON {
                    return Err(Geometry3dError::Degenerate("vector"));
                }
                Self::new(self.x / magnitude, self.y / magnitude, self.z / magnitude)
            }
            /// Adds another displacement.
            pub fn plus(self, rhs: Self) -> Result<Self> {
                Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
            }
            /// Subtracts another displacement.
            pub fn subtract(self, rhs: Self) -> Result<Self> {
                Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
            }
            /// Scales this displacement.
            pub fn scale(self, scalar: $scalar) -> Result<Self> {
                $finite(scalar, "scale")?;
                Self::new(self.x * scalar, self.y * scalar, self.z * scalar)
            }
        }

        /// A finite position in three-dimensional space. Points and vectors are
        /// deliberately distinct so translations cannot be applied by accident.
        #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
        pub struct $point {
            pub(crate) x: $scalar,
            pub(crate) y: $scalar,
            pub(crate) z: $scalar,
        }

        impl<'de> Deserialize<'de> for $point {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let wire = CoordinatesWire::<$scalar>::deserialize(deserializer)?;
                Self::new(wire.x, wire.y, wire.z).map_err(D::Error::custom)
            }
        }

        impl $point {
            /// The origin.
            pub const ORIGIN: Self = Self {
                x: $zero,
                y: $zero,
                z: $zero,
            };
            /// Creates a finite point.
            pub fn new(x: $scalar, y: $scalar, z: $scalar) -> Result<Self> {
                Ok(Self {
                    x: $finite(x, "point x")?,
                    y: $finite(y, "point y")?,
                    z: $finite(z, "point z")?,
                })
            }
            /// x coordinate.
            pub const fn x(self) -> $scalar {
                self.x
            }
            /// y coordinate.
            pub const fn y(self) -> $scalar {
                self.y
            }
            /// z coordinate.
            pub const fn z(self) -> $scalar {
                self.z
            }
            /// Coordinates in x, y, z order.
            pub const fn coordinates(self) -> [$scalar; 3] {
                [self.x, self.y, self.z]
            }
            /// Translates this point by a vector.
            pub fn translate(self, vector: $vector) -> Result<Self> {
                Self::new(self.x + vector.x, self.y + vector.y, self.z + vector.z)
            }
            /// Returns the displacement from `rhs` to this point.
            pub fn subtract(self, rhs: Self) -> Result<$vector> {
                $vector::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
            }
        }
    };
}

define_vector_point!(Vector3d, Point3d, f64, finite64, 0.0, 1.0);

define_vector_point!(Vector3, Point3, f32, finite32, 0.0, 1.0);

impl Vector3d {
    /// Converts to f32 only when every component remains finite and representable.
    pub fn to_f32_checked(self) -> Result<Vector3> {
        Vector3::new(
            as_f32(self.x, "vector x")?,
            as_f32(self.y, "vector y")?,
            as_f32(self.z, "vector z")?,
        )
    }
}

impl Point3d {
    /// Converts to f32 only when every coordinate remains finite and representable.
    pub fn to_f32_checked(self) -> Result<Point3> {
        Point3::new(
            as_f32(self.x, "point x")?,
            as_f32(self.y, "point y")?,
            as_f32(self.z, "point z")?,
        )
    }
}

impl From<Vector3> for Vector3d {
    fn from(value: Vector3) -> Self {
        Self {
            x: value.x as f64,
            y: value.y as f64,
            z: value.z as f64,
        }
    }
}

impl From<Point3> for Point3d {
    fn from(value: Point3) -> Self {
        Self {
            x: value.x as f64,
            y: value.y as f64,
            z: value.z as f64,
        }
    }
}

#[cfg(feature = "nalgebra-adapters")]
impl Vector3d {
    /// Converts at the optional nalgebra adapter seam.
    pub fn to_nalgebra(self) -> nalgebra::Vector3<f64> {
        nalgebra::Vector3::new(self.x, self.y, self.z)
    }
    /// Validates a nalgebra value at the adapter seam.
    pub fn from_nalgebra(value: nalgebra::Vector3<f64>) -> Result<Self> {
        Self::new(value.x, value.y, value.z)
    }
}

#[cfg(feature = "nalgebra-adapters")]
impl Point3d {
    /// Converts at the optional nalgebra adapter seam.
    pub fn to_nalgebra(self) -> nalgebra::Point3<f64> {
        nalgebra::Point3::new(self.x, self.y, self.z)
    }
    /// Validates a nalgebra value at the adapter seam.
    pub fn from_nalgebra(value: nalgebra::Point3<f64>) -> Result<Self> {
        Self::new(value.x, value.y, value.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotation::UnitQuaterniond;
    use crate::transform::RigidTransform3d;
    use proptest::prelude::*;

    fn close(left: f64, right: f64) {
        assert!((left - right).abs() < 1.0e-10, "{left} != {right}");
    }

    #[test]
    fn points_vectors_and_non_finite_values_have_distinct_invariants() {
        let point = Point3d::new(1.0, 2.0, 3.0).unwrap();
        let vector = Vector3d::new(2.0, 0.0, -1.0).unwrap();
        assert_eq!(
            point.translate(vector).unwrap().coordinates(),
            [3.0, 2.0, 2.0]
        );
        assert!(Vector3d::new(f64::NAN, 0.0, 0.0).is_err());
        assert!(Point3::new(f32::INFINITY, 0.0, 0.0).is_err());
    }

    #[test]
    fn rotations_and_affine_transforms_preserve_documented_composition() {
        let quarter =
            UnitQuaterniond::from_axis_angle(Vector3d::Z, std::f64::consts::FRAC_PI_2).unwrap();
        let rotated = quarter.rotate_vector(Vector3d::X).unwrap();
        close(rotated.y(), 1.0);
        let transform =
            RigidTransform3d::new(quarter, Vector3d::new(2.0, 0.0, 0.0).unwrap()).unwrap();
        let point = transform
            .apply_point(Point3d::new(1.0, 0.0, 0.0).unwrap())
            .unwrap();
        close(point.x(), 2.0);
        close(point.y(), 1.0);
        let inverse = transform.inverse().unwrap();
        let recovered = inverse.apply_point(point).unwrap();
        close(recovered.x(), 1.0);
        close(recovered.y(), 0.0);
    }

    proptest! {
        #[test]
        fn f64_to_f32_conversion_never_admits_non_finite(x in any::<f64>(), y in any::<f64>(), z in any::<f64>()) {
            let result=Vector3d::new(x,y,z).and_then(Vector3d::to_f32_checked);
            if let Ok(vector)=result { prop_assert!(vector.x().is_finite() && vector.y().is_finite() && vector.z().is_finite()); }
        }
    }
}
