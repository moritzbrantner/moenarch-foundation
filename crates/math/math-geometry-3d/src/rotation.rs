//! Quaternions, unit quaternions, and Euler angle conversion.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::coordinates::{Vector3, Vector3d};
use crate::error::{as_f32, finite32, finite64, Geometry3dError, Result};
use crate::matrix::{Matrix3, Matrix3d};

/// Explicit Euler rotation order. Angles always describe rotations around the
/// named world axes, and are composed in the written order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EulerOrder {
    /// X, then Y, then Z.
    Xyz,
    /// X, then Z, then Y.
    Xzy,
    /// Y, then X, then Z.
    Yxz,
    /// Y, then Z, then X.
    Yzx,
    /// Z, then X, then Y.
    Zxy,
    /// Z, then Y, then X.
    Zyx,
}

/// A finite quaternion in `x, y, z, w` order. Use `UnitQuaterniond` for rotations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Quaterniond {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl Quaterniond {
    /// Creates a finite raw quaternion.
    pub fn new(x: f64, y: f64, z: f64, w: f64) -> Result<Self> {
        Ok(Self {
            x: finite64(x, "quaternion x")?,
            y: finite64(y, "quaternion y")?,
            z: finite64(z, "quaternion z")?,
            w: finite64(w, "quaternion w")?,
        })
    }
    /// Components in serialization order: x, y, z, w.
    pub const fn components(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
    /// Produces a normalized rotation quaternion.
    pub fn normalized(self) -> Result<UnitQuaterniond> {
        UnitQuaterniond::from_quaternion(self)
    }
    /// Converts to f32 only when every component remains finite and representable.
    pub fn to_f32_checked(self) -> Result<Quaternion> {
        Quaternion::new(
            as_f32(self.x, "quaternion x")?,
            as_f32(self.y, "quaternion y")?,
            as_f32(self.z, "quaternion z")?,
            as_f32(self.w, "quaternion w")?,
        )
    }
}

#[derive(Deserialize)]
struct QuaterniondWire {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl<'de> Deserialize<'de> for Quaterniond {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = QuaterniondWire::deserialize(deserializer)?;
        Self::new(wire.x, wire.y, wire.z, wire.w).map_err(D::Error::custom)
    }
}

/// A normalized quaternion representing a right-handed rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct UnitQuaterniond {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl<'de> Deserialize<'de> for UnitQuaterniond {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Quaterniond::deserialize(deserializer)?
            .normalized()
            .map_err(D::Error::custom)
    }
}

impl UnitQuaterniond {
    /// Identity rotation.
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };
    /// Normalizes a finite raw quaternion and rejects zero magnitude.
    pub fn from_quaternion(value: Quaterniond) -> Result<Self> {
        let magnitude = (value.x.mul_add(
            value.x,
            value
                .y
                .mul_add(value.y, value.z.mul_add(value.z, value.w * value.w)),
        ))
        .sqrt();
        if !magnitude.is_finite() {
            return Err(Geometry3dError::NonFinite("quaternion magnitude"));
        }
        if magnitude <= f64::EPSILON {
            return Err(Geometry3dError::Degenerate("quaternion"));
        }
        Ok(Self {
            x: value.x / magnitude,
            y: value.y / magnitude,
            z: value.z / magnitude,
            w: value.w / magnitude,
        })
    }
    /// Components in serialization order: x, y, z, w.
    pub const fn components(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
    /// Builds a rotation from a non-zero axis and a radian angle.
    pub fn from_axis_angle(axis: Vector3d, radians: f64) -> Result<Self> {
        finite64(radians, "axis-angle radians")?;
        let axis = axis.normalized()?;
        let half = radians * 0.5;
        Quaterniond::new(
            axis.x * half.sin(),
            axis.y * half.sin(),
            axis.z * half.sin(),
            half.cos(),
        )?
        .normalized()
    }
    /// Builds a rotation from an explicit Euler import/export representation.
    pub fn from_euler(order: EulerOrder, x: f64, y: f64, z: f64) -> Result<Self> {
        let qx = Self::from_axis_angle(Vector3d::X, x)?;
        let qy = Self::from_axis_angle(Vector3d::Y, y)?;
        let qz = Self::from_axis_angle(Vector3d::Z, z)?;
        match order {
            EulerOrder::Xyz => qz.compose(qy)?.compose(qx),
            EulerOrder::Xzy => qy.compose(qz)?.compose(qx),
            EulerOrder::Yxz => qz.compose(qx)?.compose(qy),
            EulerOrder::Yzx => qx.compose(qz)?.compose(qy),
            EulerOrder::Zxy => qy.compose(qx)?.compose(qz),
            EulerOrder::Zyx => qx.compose(qy)?.compose(qz),
        }
    }
    /// Builds a rotation from a validated row-major rotation matrix.
    pub fn from_matrix3(matrix: Matrix3d) -> Result<Self> {
        matrix.validate_rotation()?;
        Self::from_validated_matrix3(matrix)
    }

    // Both precisions validate at their own boundary before sharing extraction.
    fn from_validated_matrix3(matrix: Matrix3d) -> Result<Self> {
        let rows = matrix.rows;
        let trace = rows[0][0] + rows[1][1] + rows[2][2];
        let quaternion = if trace > 0.0 {
            let scale = (trace + 1.0).sqrt() * 2.0;
            Quaterniond::new(
                (rows[2][1] - rows[1][2]) / scale,
                (rows[0][2] - rows[2][0]) / scale,
                (rows[1][0] - rows[0][1]) / scale,
                0.25 * scale,
            )?
        } else if rows[0][0] > rows[1][1] && rows[0][0] > rows[2][2] {
            let scale = (1.0 + rows[0][0] - rows[1][1] - rows[2][2]).sqrt() * 2.0;
            Quaterniond::new(
                0.25 * scale,
                (rows[0][1] + rows[1][0]) / scale,
                (rows[0][2] + rows[2][0]) / scale,
                (rows[2][1] - rows[1][2]) / scale,
            )?
        } else if rows[1][1] > rows[2][2] {
            let scale = (1.0 + rows[1][1] - rows[0][0] - rows[2][2]).sqrt() * 2.0;
            Quaterniond::new(
                (rows[0][1] + rows[1][0]) / scale,
                0.25 * scale,
                (rows[1][2] + rows[2][1]) / scale,
                (rows[0][2] - rows[2][0]) / scale,
            )?
        } else {
            let scale = (1.0 + rows[2][2] - rows[0][0] - rows[1][1]).sqrt() * 2.0;
            Quaterniond::new(
                (rows[0][2] + rows[2][0]) / scale,
                (rows[1][2] + rows[2][1]) / scale,
                0.25 * scale,
                (rows[1][0] - rows[0][1]) / scale,
            )?
        };
        quaternion.normalized()
    }
    /// Rotation composition: the returned rotation applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        Quaterniond::new(
            self.w.mul_add(
                rhs.x,
                self.x.mul_add(rhs.w, self.y * rhs.z - self.z * rhs.y),
            ),
            self.w.mul_add(
                rhs.y,
                -self.x * rhs.z + self.y.mul_add(rhs.w, self.z * rhs.x),
            ),
            self.w
                .mul_add(rhs.z, self.x * rhs.y - self.y * rhs.x + self.z * rhs.w),
            self.w
                .mul_add(rhs.w, -(self.x * rhs.x + self.y * rhs.y + self.z * rhs.z)),
        )?
        .normalized()
    }
    /// The inverse rotation.
    pub const fn inverse(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }
    /// Rotates a displacement without translating it.
    pub fn rotate_vector(self, vector: Vector3d) -> Result<Vector3d> {
        let u = Vector3d::new(self.x, self.y, self.z)?;
        let uv = u.cross(vector)?;
        let uuv = u.cross(uv)?;
        vector.plus(uv.scale(2.0 * self.w)?)?.plus(uuv.scale(2.0)?)
    }
    /// Converts this rotation to a row-major matrix with column-vector semantics.
    pub fn to_matrix3(self) -> Result<Matrix3d> {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        Matrix3d::new([
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ])
    }
    /// Returns an axis and shortest non-negative angle in radians (`0..=pi`).
    pub fn to_axis_angle(self) -> Result<(Vector3d, f64)> {
        // The vector part retains small angles even when w rounds to +/-1.
        // hypot also avoids underflow from squaring its tiny components.
        let sin_half = self.x.hypot(self.y).hypot(self.z);
        if sin_half == 0.0 {
            return Ok((Vector3d::X, 0.0));
        }
        // q and -q represent the same rotation. Choose a non-negative scalar
        // part so tiny rotations never round to a full turn during export.
        let sign = if self.w < 0.0 { -1.0 } else { 1.0 };
        Ok((
            Vector3d::new(
                sign * (self.x / sin_half),
                sign * (self.y / sin_half),
                sign * (self.z / sin_half),
            )?,
            2.0 * sin_half.atan2(self.w.abs()),
        ))
    }
    /// Converts to explicit Euler angles in the requested order. At gimbal lock,
    /// one valid solution is returned with the least-significant angle set to zero.
    pub fn to_euler(self, order: EulerOrder) -> Result<(f64, f64, f64)> {
        euler_from_matrix(order, self.to_matrix3()?.rows)
    }
    /// Spherical interpolation. `t` is finite and is intentionally not clamped.
    pub fn slerp(self, rhs: Self, t: f64) -> Result<Self> {
        finite64(t, "interpolation factor")?;
        let mut rhs = rhs;
        let mut dot = self.x.mul_add(
            rhs.x,
            self.y.mul_add(rhs.y, self.z.mul_add(rhs.z, self.w * rhs.w)),
        );
        if dot < 0.0 {
            rhs = Self {
                x: -rhs.x,
                y: -rhs.y,
                z: -rhs.z,
                w: -rhs.w,
            };
            dot = -dot;
        }
        if dot > 0.9995 {
            return Quaterniond::new(
                self.x + (rhs.x - self.x) * t,
                self.y + (rhs.y - self.y) * t,
                self.z + (rhs.z - self.z) * t,
                self.w + (rhs.w - self.w) * t,
            )?
            .normalized();
        }
        let theta0 = dot.clamp(-1.0, 1.0).acos();
        let theta = theta0 * t;
        let s0 = theta.cos() - dot * theta.sin() / theta0.sin();
        let s1 = theta.sin() / theta0.sin();
        Quaterniond::new(
            self.x * s0 + rhs.x * s1,
            self.y * s0 + rhs.y * s1,
            self.z * s0 + rhs.z * s1,
            self.w * s0 + rhs.w * s1,
        )?
        .normalized()
    }
    /// Checked conversion to the paired f32 rotation contract.
    pub fn to_f32_checked(self) -> Result<UnitQuaternion> {
        UnitQuaternion::from_components(
            as_f32(self.x, "quaternion x")?,
            as_f32(self.y, "quaternion y")?,
            as_f32(self.z, "quaternion z")?,
            as_f32(self.w, "quaternion w")?,
        )
    }
}

/// A finite f32 raw quaternion in `x, y, z, w` order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Quaternion {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

impl Quaternion {
    /// Creates a finite raw quaternion.
    pub fn new(x: f32, y: f32, z: f32, w: f32) -> Result<Self> {
        Ok(Self {
            x: finite32(x, "quaternion x")?,
            y: finite32(y, "quaternion y")?,
            z: finite32(z, "quaternion z")?,
            w: finite32(w, "quaternion w")?,
        })
    }
    /// Components in serialization order: x, y, z, w.
    pub const fn components(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
    /// Produces a normalized rotation quaternion.
    pub fn normalized(self) -> Result<UnitQuaternion> {
        UnitQuaternion::from_components(self.x, self.y, self.z, self.w)
    }
    /// Widens to the paired f64 raw-quaternion contract without loss.
    pub fn to_f64(self) -> Quaterniond {
        Quaterniond {
            x: f64::from(self.x),
            y: f64::from(self.y),
            z: f64::from(self.z),
            w: f64::from(self.w),
        }
    }
}

#[derive(Deserialize)]
struct QuaternionWire {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

impl<'de> Deserialize<'de> for Quaternion {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = QuaternionWire::deserialize(deserializer)?;
        Self::new(wire.x, wire.y, wire.z, wire.w).map_err(D::Error::custom)
    }
}

/// A normalized f32 quaternion representing a right-handed rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct UnitQuaternion {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

impl<'de> Deserialize<'de> for UnitQuaternion {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Quaternion::deserialize(deserializer)?
            .normalized()
            .map_err(D::Error::custom)
    }
}

impl UnitQuaternion {
    /// Identity rotation.
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };
    /// Normalizes finite f32 components and rejects zero magnitude.
    pub fn from_components(x: f32, y: f32, z: f32, w: f32) -> Result<Self> {
        let source = Quaterniond::new(x as f64, y as f64, z as f64, w as f64)?.normalized()?;
        Ok(Self {
            x: as_f32(source.x, "quaternion x")?,
            y: as_f32(source.y, "quaternion y")?,
            z: as_f32(source.z, "quaternion z")?,
            w: as_f32(source.w, "quaternion w")?,
        })
    }
    /// Components in serialization order: x, y, z, w.
    pub const fn components(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
    /// Builds a rotation from a non-zero axis and a radian angle.
    pub fn from_axis_angle(axis: Vector3, radians: f32) -> Result<Self> {
        UnitQuaterniond::from_axis_angle(
            axis.into(),
            finite32(radians, "axis-angle radians")? as f64,
        )?
        .to_f32_checked()
    }
    /// Builds a rotation from explicit Euler import/export angles in radians.
    pub fn from_euler(order: EulerOrder, x: f32, y: f32, z: f32) -> Result<Self> {
        UnitQuaterniond::from_euler(order, x as f64, y as f64, z as f64)?.to_f32_checked()
    }
    /// Builds a rotation from a validated row-major rotation matrix.
    pub fn from_matrix3(matrix: Matrix3) -> Result<Self> {
        matrix.validate_rotation()?;
        UnitQuaterniond::from_validated_matrix3(matrix.to_f64())?.to_f32_checked()
    }
    /// Rotation composition: the returned rotation applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        self.to_f64().compose(rhs.to_f64())?.to_f32_checked()
    }
    /// The inverse rotation.
    pub const fn inverse(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }
    /// Rotates a displacement.
    pub fn rotate_vector(self, vector: Vector3) -> Result<Vector3> {
        self.to_f64().rotate_vector(vector.into())?.to_f32_checked()
    }
    /// Widens to f64 and renormalizes the f32 representation.
    ///
    /// The f32 components were normalized before their checked narrowing, but
    /// that narrowing can change the f64 norm by a few ulps. Renormalizing here
    /// preserves the `UnitQuaterniond` invariant rather than only re-labeling
    /// the rounded components.
    pub fn to_f64(self) -> UnitQuaterniond {
        let (x, y, z, w) = (self.x as f64, self.y as f64, self.z as f64, self.w as f64);
        let magnitude = (x.mul_add(x, y.mul_add(y, z.mul_add(z, w * w)))).sqrt();
        UnitQuaterniond {
            x: x / magnitude,
            y: y / magnitude,
            z: z / magnitude,
            w: w / magnitude,
        }
    }
    /// Converts to explicit Euler angles in the requested order.
    pub fn to_euler(self, order: EulerOrder) -> Result<(f32, f32, f32)> {
        let (x, y, z) = self.to_f64().to_euler(order)?;
        Ok((
            as_f32(x, "Euler x")?,
            as_f32(y, "Euler y")?,
            as_f32(z, "Euler z")?,
        ))
    }
    /// Spherical interpolation. `t` is finite and intentionally not clamped.
    pub fn slerp(self, rhs: Self, t: f32) -> Result<Self> {
        UnitQuaterniond::slerp(self.to_f64(), rhs.to_f64(), t as f64)?.to_f32_checked()
    }
}

#[cfg(feature = "nalgebra-adapters")]
impl UnitQuaterniond {
    /// Converts at the optional nalgebra adapter seam.
    pub fn to_nalgebra(self) -> nalgebra::UnitQuaternion<f64> {
        nalgebra::UnitQuaternion::from_quaternion(nalgebra::Quaternion::new(
            self.w, self.x, self.y, self.z,
        ))
    }
    /// Validates a nalgebra rotation at the adapter seam.
    pub fn from_nalgebra(value: nalgebra::UnitQuaternion<f64>) -> Result<Self> {
        let q = value.quaternion();
        Quaterniond::new(q.i, q.j, q.k, q.w)?.normalized()
    }
}

fn euler_from_matrix(order: EulerOrder, rows: [[f64; 3]; 3]) -> Result<(f64, f64, f64)> {
    let epsilon = 1.0e-12;
    let angles = match order {
        EulerOrder::Xyz => {
            let y = (-rows[2][0]).clamp(-1.0, 1.0).asin();
            if y.cos().abs() > epsilon {
                (
                    rows[2][1].atan2(rows[2][2]),
                    y,
                    rows[1][0].atan2(rows[0][0]),
                )
            } else {
                (0.0, y, (-rows[0][1]).atan2(rows[1][1]))
            }
        }
        EulerOrder::Xzy => {
            let z = rows[1][0].clamp(-1.0, 1.0).asin();
            if z.cos().abs() > epsilon {
                (
                    (-rows[1][2]).atan2(rows[1][1]),
                    (-rows[2][0]).atan2(rows[0][0]),
                    z,
                )
            } else {
                (rows[2][1].atan2(rows[2][2]), 0.0, z)
            }
        }
        EulerOrder::Yxz => {
            let x = rows[2][1].clamp(-1.0, 1.0).asin();
            if x.cos().abs() > epsilon {
                (
                    x,
                    (-rows[2][0]).atan2(rows[2][2]),
                    (-rows[0][1]).atan2(rows[1][1]),
                )
            } else {
                (x, rows[0][2].atan2(rows[0][0]), 0.0)
            }
        }
        EulerOrder::Yzx => {
            let z = (-rows[0][1]).clamp(-1.0, 1.0).asin();
            if z.cos().abs() > epsilon {
                (
                    rows[2][1].atan2(rows[1][1]),
                    rows[0][2].atan2(rows[0][0]),
                    z,
                )
            } else {
                (0.0, (-rows[2][0]).atan2(rows[2][2]), z)
            }
        }
        EulerOrder::Zxy => {
            let x = (-rows[1][2]).clamp(-1.0, 1.0).asin();
            if x.cos().abs() > epsilon {
                (
                    x,
                    rows[0][2].atan2(rows[2][2]),
                    rows[1][0].atan2(rows[1][1]),
                )
            } else {
                (x, 0.0, (-rows[0][1]).atan2(rows[0][0]))
            }
        }
        EulerOrder::Zyx => {
            let y = rows[0][2].clamp(-1.0, 1.0).asin();
            if y.cos().abs() > epsilon {
                (
                    (-rows[1][2]).atan2(rows[2][2]),
                    y,
                    (-rows[0][1]).atan2(rows[0][0]),
                )
            } else {
                (rows[2][1].atan2(rows[1][1]), y, 0.0)
            }
        }
    };
    (angles.0.is_finite() && angles.1.is_finite() && angles.2.is_finite())
        .then_some(angles)
        .ok_or(Geometry3dError::NonFinite("Euler angle"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_round_trips_each_explicit_order() {
        for order in [
            EulerOrder::Xyz,
            EulerOrder::Xzy,
            EulerOrder::Yxz,
            EulerOrder::Yzx,
            EulerOrder::Zxy,
            EulerOrder::Zyx,
        ] {
            let source = UnitQuaterniond::from_euler(order, 0.2, -0.3, 0.4).unwrap();
            let (x, y, z) = source.to_euler(order).unwrap();
            let recovered = UnitQuaterniond::from_euler(order, x, y, z).unwrap();
            let dot = source
                .components()
                .iter()
                .zip(recovered.components())
                .map(|(a, b)| a * b)
                .sum::<f64>();
            assert!(
                dot.abs() > 1.0 - 1.0e-10,
                "{order:?}: {dot}; recovered = {x}, {y}, {z}"
            );
        }
    }
}
