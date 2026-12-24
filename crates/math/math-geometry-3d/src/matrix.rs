//! Row-major 3x3 and 4x4 matrices.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::coordinates::{Vector3, Vector3d};
use crate::error::{as_f32, finite32, finite64, Geometry3dError, Result};

macro_rules! impl_matrix_deserialize {
    ($matrix:ident, $wire:ident, $scalar:ty, $size:literal) => {
        #[derive(Deserialize)]
        struct $wire {
            rows: [[$scalar; $size]; $size],
        }

        impl<'de> Deserialize<'de> for $matrix {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let wire = $wire::deserialize(deserializer)?;
                Self::new(wire.rows).map_err(D::Error::custom)
            }
        }
    };
}

/// A finite 3×3 matrix, serialized row-major and applied to column vectors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matrix3d {
    pub(crate) rows: [[f64; 3]; 3],
}

impl Matrix3d {
    /// Identity matrix.
    pub const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    /// Creates a finite row-major matrix.
    pub fn new(rows: [[f64; 3]; 3]) -> Result<Self> {
        for row in rows {
            for value in row {
                finite64(value, "matrix value")?;
            }
        }
        Ok(Self { rows })
    }
    /// Rows in row-major serialization order.
    pub const fn rows(self) -> [[f64; 3]; 3] {
        self.rows
    }
    /// Validates that this matrix is a proper orthonormal rotation matrix.
    pub fn validate_rotation(self) -> Result<()> {
        self.validate_rotation_with_tolerance(1.0e-10)
    }

    fn validate_rotation_with_tolerance(self, tolerance: f64) -> Result<()> {
        let x = Vector3d::new(self.rows[0][0], self.rows[1][0], self.rows[2][0])?;
        let y = Vector3d::new(self.rows[0][1], self.rows[1][1], self.rows[2][1])?;
        let z = Vector3d::new(self.rows[0][2], self.rows[1][2], self.rows[2][2])?;
        for axis in [x, y, z] {
            if (axis.magnitude()? - 1.0).abs() > tolerance {
                return Err(Geometry3dError::Degenerate("rotation matrix axis"));
            }
        }
        if x.dot(y)?.abs() > tolerance
            || x.dot(z)?.abs() > tolerance
            || y.dot(z)?.abs() > tolerance
            || (self.determinant()? - 1.0).abs() > tolerance
        {
            return Err(Geometry3dError::Degenerate("rotation matrix"));
        }
        Ok(())
    }
    /// Multiplies a column vector.
    pub fn apply_vector(self, vector: Vector3d) -> Result<Vector3d> {
        Vector3d::new(
            self.rows[0][0].mul_add(
                vector.x,
                self.rows[0][1].mul_add(vector.y, self.rows[0][2] * vector.z),
            ),
            self.rows[1][0].mul_add(
                vector.x,
                self.rows[1][1].mul_add(vector.y, self.rows[1][2] * vector.z),
            ),
            self.rows[2][0].mul_add(
                vector.x,
                self.rows[2][1].mul_add(vector.y, self.rows[2][2] * vector.z),
            ),
        )
    }
    /// Matrix composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        let mut out = [[0.0; 3]; 3];
        for (row, target) in out.iter_mut().enumerate() {
            for (column, value) in target.iter_mut().enumerate() {
                *value = self.rows[row][0].mul_add(
                    rhs.rows[0][column],
                    self.rows[row][1]
                        .mul_add(rhs.rows[1][column], self.rows[row][2] * rhs.rows[2][column]),
                );
            }
        }
        Self::new(out)
    }
    /// Determinant.
    pub fn determinant(self) -> Result<f64> {
        finite64(
            self.rows[0][0]
                * (self.rows[1][1] * self.rows[2][2] - self.rows[1][2] * self.rows[2][1])
                - self.rows[0][1]
                    * (self.rows[1][0] * self.rows[2][2] - self.rows[1][2] * self.rows[2][0])
                + self.rows[0][2]
                    * (self.rows[1][0] * self.rows[2][1] - self.rows[1][1] * self.rows[2][0]),
            "matrix determinant",
        )
    }
    /// Inverse, rejecting singular matrices.
    pub fn inverse(self) -> Result<Self> {
        // Equilibrate rows before taking cofactors: raw determinants scale
        // cubically and can underflow or overflow even for a scaled identity.
        let scales = self
            .rows
            .map(|row| row.into_iter().map(f64::abs).fold(0.0, f64::max));
        if scales.contains(&0.0) {
            return Err(Geometry3dError::SingularMatrix);
        }
        let m = std::array::from_fn(|row| self.rows[row].map(|value| value / scales[row]));
        let d = Self::new(m)?.determinant()?;
        // Apply the degeneracy threshold only after equilibration, also
        // rejecting roundoff left by linearly dependent normalized rows.
        if d.abs() <= f64::EPSILON {
            return Err(Geometry3dError::SingularMatrix);
        }
        let mut inverse = [
            [
                (m[1][1] * m[2][2] - m[1][2] * m[2][1]) / d,
                (m[0][2] * m[2][1] - m[0][1] * m[2][2]) / d,
                (m[0][1] * m[1][2] - m[0][2] * m[1][1]) / d,
            ],
            [
                (m[1][2] * m[2][0] - m[1][0] * m[2][2]) / d,
                (m[0][0] * m[2][2] - m[0][2] * m[2][0]) / d,
                (m[0][2] * m[1][0] - m[0][0] * m[1][2]) / d,
            ],
            [
                (m[1][0] * m[2][1] - m[1][1] * m[2][0]) / d,
                (m[0][1] * m[2][0] - m[0][0] * m[2][1]) / d,
                (m[0][0] * m[1][1] - m[0][1] * m[1][0]) / d,
            ],
        ];
        // A = D * M, so A^-1 = M^-1 * D^-1: undo row scaling
        // on the inverse's columns, without forming a scale-cubed product.
        for row in &mut inverse {
            for (value, scale) in row.iter_mut().zip(scales) {
                *value /= scale;
            }
        }
        Self::new(inverse)
    }
    /// Checked conversion to f32.
    pub fn to_f32_checked(self) -> Result<Matrix3> {
        let mut rows = [[0.0_f32; 3]; 3];
        for (row_index, row) in rows.iter_mut().enumerate() {
            for (column_index, value) in row.iter_mut().enumerate() {
                *value = as_f32(self.rows[row_index][column_index], "matrix value")?;
            }
        }
        Matrix3::new(rows)
    }
}

impl_matrix_deserialize!(Matrix3d, Matrix3dWire, f64, 3);

/// A finite f32 3×3 matrix, serialized row-major and applied to column vectors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matrix3 {
    rows: [[f32; 3]; 3],
}

impl Matrix3 {
    /// Identity matrix.
    pub const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    /// Creates a finite row-major matrix.
    pub fn new(rows: [[f32; 3]; 3]) -> Result<Self> {
        for row in rows {
            for value in row {
                finite32(value, "matrix value")?;
            }
        }
        Ok(Self { rows })
    }
    /// Rows in row-major serialization order.
    pub const fn rows(self) -> [[f32; 3]; 3] {
        self.rows
    }
    /// Validates that this matrix is a proper orthonormal rotation matrix.
    pub fn validate_rotation(self) -> Result<()> {
        self.to_f64()
            .validate_rotation_with_tolerance(8.0 * f64::from(f32::EPSILON))
    }
    /// Converts to f64 without loss.
    pub fn to_f64(self) -> Matrix3d {
        Matrix3d {
            rows: self.rows.map(|row| row.map(f64::from)),
        }
    }
    /// Multiplies a column vector.
    pub fn apply_vector(self, vector: Vector3) -> Result<Vector3> {
        self.to_f64().apply_vector(vector.into())?.to_f32_checked()
    }
    /// Matrix composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        self.to_f64().compose(rhs.to_f64())?.to_f32_checked()
    }
    /// Inverse, rejecting singular matrices.
    pub fn inverse(self) -> Result<Self> {
        self.to_f64().inverse()?.to_f32_checked()
    }
}

impl_matrix_deserialize!(Matrix3, Matrix3Wire, f32, 3);

/// A finite 4×4 matrix, serialized row-major and applied to column vectors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matrix4d {
    pub(crate) rows: [[f64; 4]; 4],
}

impl Matrix4d {
    /// Identity matrix.
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };
    /// Creates a finite row-major matrix.
    pub fn new(rows: [[f64; 4]; 4]) -> Result<Self> {
        for row in rows {
            for value in row {
                finite64(value, "matrix value")?;
            }
        }
        Ok(Self { rows })
    }
    /// Rows in row-major serialization order.
    pub const fn rows(self) -> [[f64; 4]; 4] {
        self.rows
    }
    /// Matrix composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        let mut out = [[0.0; 4]; 4];
        for (r, target) in out.iter_mut().enumerate() {
            for (c, value) in target.iter_mut().enumerate() {
                *value = self.rows[r][0].mul_add(
                    rhs.rows[0][c],
                    self.rows[r][1].mul_add(
                        rhs.rows[1][c],
                        self.rows[r][2].mul_add(rhs.rows[2][c], self.rows[r][3] * rhs.rows[3][c]),
                    ),
                );
            }
        }
        Self::new(out)
    }
    /// Checked conversion to f32.
    pub fn to_f32_checked(self) -> Result<Matrix4> {
        let mut rows = [[0.0_f32; 4]; 4];
        for (r, row) in rows.iter_mut().enumerate() {
            for (c, value) in row.iter_mut().enumerate() {
                *value = as_f32(self.rows[r][c], "matrix value")?;
            }
        }
        Matrix4::new(rows)
    }
}

impl_matrix_deserialize!(Matrix4d, Matrix4dWire, f64, 4);

/// A finite f32 4×4 matrix, serialized row-major and applied to column vectors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matrix4 {
    rows: [[f32; 4]; 4],
}

impl Matrix4 {
    /// Identity matrix.
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };
    /// Creates a finite row-major matrix.
    pub fn new(rows: [[f32; 4]; 4]) -> Result<Self> {
        for row in rows {
            for value in row {
                finite32(value, "matrix value")?;
            }
        }
        Ok(Self { rows })
    }
    /// Rows in row-major serialization order.
    pub const fn rows(self) -> [[f32; 4]; 4] {
        self.rows
    }
    /// Converts to f64 without loss.
    pub fn to_f64(self) -> Matrix4d {
        Matrix4d {
            rows: self.rows.map(|row| row.map(f64::from)),
        }
    }
    /// Matrix composition: the result applies `rhs` first, then `self`.
    pub fn compose(self, rhs: Self) -> Result<Self> {
        self.to_f64().compose(rhs.to_f64())?.to_f32_checked()
    }
}

impl_matrix_deserialize!(Matrix4, Matrix4Wire, f32, 4);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinates::{Point3, Point3d};
    use serde::de::value::{Error as ValueError, MapDeserializer, SeqDeserializer};
    use serde::de::{DeserializeOwned, IntoDeserializer};

    struct ScalarRow<T, const N: usize>([T; N]);

    impl<'de, T, E, const N: usize> IntoDeserializer<'de, E> for ScalarRow<T, N>
    where
        T: IntoDeserializer<'de, E>,
        E: serde::de::Error,
    {
        type Deserializer = SeqDeserializer<std::array::IntoIter<T, N>, E>;

        fn into_deserializer(self) -> Self::Deserializer {
            SeqDeserializer::new(self.0.into_iter())
        }
    }

    struct ScalarRows<T, const N: usize>([[T; N]; N]);

    impl<'de, T, E, const N: usize> IntoDeserializer<'de, E> for ScalarRows<T, N>
    where
        T: IntoDeserializer<'de, E>,
        E: serde::de::Error,
    {
        type Deserializer = SeqDeserializer<std::array::IntoIter<ScalarRow<T, N>, N>, E>;

        fn into_deserializer(self) -> Self::Deserializer {
            SeqDeserializer::new(self.0.map(ScalarRow).into_iter())
        }
    }

    fn deserialize_coordinates<T, S>([x, y, z]: [S; 3]) -> std::result::Result<T, ValueError>
    where
        T: DeserializeOwned,
        S: for<'de> IntoDeserializer<'de, ValueError>,
    {
        T::deserialize(MapDeserializer::new(
            [("x", x), ("y", y), ("z", z)].into_iter(),
        ))
    }

    fn deserialize_matrix<T, S, const N: usize>(
        rows: [[S; N]; N],
    ) -> std::result::Result<T, ValueError>
    where
        T: DeserializeOwned,
        S: for<'de> IntoDeserializer<'de, ValueError>,
    {
        T::deserialize(MapDeserializer::new(
            [("rows", ScalarRows(rows))].into_iter(),
        ))
    }

    #[test]
    fn deserialization_rejects_non_finite_coordinates_and_matrices() {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(deserialize_coordinates::<Vector3d, _>([invalid, 0.0, 0.0]).is_err());
            assert!(deserialize_coordinates::<Point3d, _>([0.0, invalid, 0.0]).is_err());

            let mut rows3 = Matrix3d::IDENTITY.rows();
            rows3[1][2] = invalid;
            assert!(deserialize_matrix::<Matrix3d, _, 3>(rows3).is_err());

            let mut rows4 = Matrix4d::IDENTITY.rows();
            rows4[2][3] = invalid;
            assert!(deserialize_matrix::<Matrix4d, _, 4>(rows4).is_err());
        }

        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(deserialize_coordinates::<Vector3, _>([invalid, 0.0, 0.0]).is_err());
            assert!(deserialize_coordinates::<Point3, _>([0.0, invalid, 0.0]).is_err());

            let mut rows3 = Matrix3::IDENTITY.rows();
            rows3[1][2] = invalid;
            assert!(deserialize_matrix::<Matrix3, _, 3>(rows3).is_err());

            let mut rows4 = Matrix4::IDENTITY.rows();
            rows4[2][3] = invalid;
            assert!(deserialize_matrix::<Matrix4, _, 4>(rows4).is_err());
        }
    }
}
