//! Line segments, circles, polygons, and the bounds of point sets.

use serde::{Deserialize, Serialize};

use crate::error::{invalid_argument, Result};
use crate::point::{Point2f, Vector2f};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
/// Data type for line segment2.
pub struct LineSegment2 {
    /// The start value.
    pub start: Point2f,
    /// The end value.
    pub end: Point2f,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
/// Intersection details for two finite 2D line segments.
pub struct LineIntersection2 {
    /// Intersection point.
    pub point: Point2f,
    /// Parametric position on the left segment in `[0, 1]`.
    pub left_t: f32,
    /// Parametric position on the right segment in `[0, 1]`.
    pub right_t: f32,
}

impl LineSegment2 {
    /// Creates a new value.
    pub fn new(start: Point2f, end: Point2f) -> Result<Self> {
        start.validate()?;
        end.validate()?;
        if start == end {
            return Err(invalid_argument(
                "line segment start and end must not be identical",
            ));
        }
        Ok(Self { start, end })
    }

    /// Returns length.
    pub fn length(self) -> Result<f32> {
        (self.end - self.start).length()
    }

    /// Returns midpoint.
    pub fn midpoint(self) -> Point2f {
        self.start + ((self.end - self.start) * 0.5)
    }

    /// Returns direction.
    pub fn direction(self) -> Result<Vector2f> {
        (self.end - self.start).normalize()
    }

    /// Returns the finite segment intersection, if present.
    pub fn intersection(self, other: Self) -> Result<Option<LineIntersection2>> {
        let p = self.start;
        let r = self.end - self.start;
        let q = other.start;
        let s = other.end - other.start;
        p.validate()?;
        q.validate()?;
        let denominator = r.cross(s)?;
        let q_minus_p = q - p;
        if denominator.abs() <= f32::EPSILON {
            return Ok(None);
        }
        let left_t = q_minus_p.cross(s)? / denominator;
        let right_t = q_minus_p.cross(r)? / denominator;
        if !(-f32::EPSILON..=1.0 + f32::EPSILON).contains(&left_t)
            || !(-f32::EPSILON..=1.0 + f32::EPSILON).contains(&right_t)
        {
            return Ok(None);
        }
        let point = p + r * left_t.clamp(0.0, 1.0);
        Ok(Some(LineIntersection2 {
            point,
            left_t,
            right_t,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
/// Data type for circle2.
pub struct Circle2 {
    /// The center value.
    pub center: Point2f,
    /// The radius value.
    pub radius: f32,
}

impl Circle2 {
    /// Creates a new value.
    pub fn new(center: Point2f, radius: f32) -> Result<Self> {
        center.validate()?;
        if !radius.is_finite() || radius <= 0.0 {
            return Err(invalid_argument(
                "circle radius must be finite and greater than zero",
            ));
        }
        Ok(Self { center, radius })
    }

    /// Returns area.
    pub fn area(self) -> Result<f32> {
        self.center.validate()?;
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err(invalid_argument(
                "circle radius must be finite and greater than zero",
            ));
        }
        Ok(std::f32::consts::PI * self.radius * self.radius)
    }

    /// Returns contains point.
    pub fn contains_point(self, point: Point2f) -> Result<bool> {
        point.validate()?;
        Ok((point - self.center).length()? <= self.radius)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// Data type for polygon2f.
pub struct Polygon2f {
    points: Vec<Point2f>,
}

impl Polygon2f {
    /// Creates a new value.
    pub fn new(points: impl Into<Vec<Point2f>>) -> Result<Self> {
        let polygon = Self {
            points: points.into(),
        };
        polygon.validate()?;
        Ok(polygon)
    }

    /// Returns points.
    pub fn points(&self) -> &[Point2f] {
        &self.points
    }

    /// Validates this value.
    pub fn validate(&self) -> Result<()> {
        if self.points.len() < 3 {
            return Err(invalid_argument(
                "polygon must contain at least three points",
            ));
        }
        for point in &self.points {
            point.validate()?;
        }
        Ok(())
    }

    /// Returns bounds.
    pub fn bounds(&self) -> Result<Bounds2f> {
        self.validate()?;
        let mut min_x = self.points[0].x;
        let mut min_y = self.points[0].y;
        let mut max_x = self.points[0].x;
        let mut max_y = self.points[0].y;
        for point in &self.points[1..] {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }
        Bounds2f::new(
            Point2f { x: min_x, y: min_y },
            Point2f { x: max_x, y: max_y },
        )
    }

    /// Returns signed area.
    pub fn signed_area(&self) -> Result<f32> {
        self.validate()?;
        let mut area = 0.0_f32;
        for index in 0..self.points.len() {
            let current = self.points[index];
            let next = self.points[(index + 1) % self.points.len()];
            area += current.x * next.y - next.x * current.y;
        }
        Ok(area * 0.5)
    }

    /// Returns area.
    pub fn area(&self) -> Result<f32> {
        Ok(self.signed_area()?.abs())
    }

    /// Returns whether this polygon is clockwise.
    pub fn is_clockwise(&self) -> Result<bool> {
        Ok(self.signed_area()? < 0.0)
    }

    /// Returns centroid.
    pub fn centroid(&self) -> Result<Point2f> {
        self.validate()?;
        let signed_area = self.signed_area()?;
        if signed_area.abs() <= f32::EPSILON {
            let sum = self
                .points
                .iter()
                .fold(Vector2f { x: 0.0, y: 0.0 }, |sum, point| {
                    sum + Vector2f {
                        x: point.x,
                        y: point.y,
                    }
                });
            return Point2f::new(
                sum.x / self.points.len() as f32,
                sum.y / self.points.len() as f32,
            );
        }
        let mut cx = 0.0_f32;
        let mut cy = 0.0_f32;
        for index in 0..self.points.len() {
            let current = self.points[index];
            let next = self.points[(index + 1) % self.points.len()];
            let cross = current.x * next.y - next.x * current.y;
            cx += (current.x + next.x) * cross;
            cy += (current.y + next.y) * cross;
        }
        let scale = 1.0 / (6.0 * signed_area);
        Point2f::new(cx * scale, cy * scale)
    }

    /// Returns contains point.
    pub fn contains_point(&self, point: Point2f) -> Result<bool> {
        self.validate()?;
        point.validate()?;
        let mut inside = false;
        let mut previous = self.points.len() - 1;
        for current in 0..self.points.len() {
            let a = self.points[current];
            let b = self.points[previous];
            if ((a.y > point.y) != (b.y > point.y))
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                inside = !inside;
            }
            previous = current;
        }
        Ok(inside)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
/// Data type for bounds2f.
pub struct Bounds2f {
    /// The min value.
    pub min: Point2f,
    /// The max value.
    pub max: Point2f,
}

impl Bounds2f {
    /// Creates a new value.
    pub fn new(min: Point2f, max: Point2f) -> Result<Self> {
        min.validate()?;
        max.validate()?;
        if min.x > max.x || min.y > max.y {
            return Err(invalid_argument("bounds min must not exceed max"));
        }
        Ok(Self { min, max })
    }

    /// Creates bounds from one or more finite points.
    pub fn from_points(points: &[Point2f]) -> Result<Self> {
        if points.is_empty() {
            return Err(invalid_argument("bounds require at least one point"));
        }
        let mut min_x = points[0].x;
        let mut min_y = points[0].y;
        let mut max_x = points[0].x;
        let mut max_y = points[0].y;
        for point in points {
            point.validate()?;
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }
        Self::new(Point2f::new(min_x, min_y)?, Point2f::new(max_x, max_y)?)
    }

    /// Returns bounds width.
    pub fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    /// Returns bounds height.
    pub fn height(self) -> f32 {
        self.max.y - self.min.y
    }

    /// Returns bounds center.
    pub fn center(self) -> Result<Point2f> {
        Point2f::new(
            self.min.x + self.width() / 2.0,
            self.min.y + self.height() / 2.0,
        )
    }

    /// Expands bounds by a finite non-negative padding in all directions.
    pub fn expand(self, padding: f32) -> Result<Self> {
        if !padding.is_finite() || padding < 0.0 {
            return Err(invalid_argument(
                "bounds padding must be finite and non-negative",
            ));
        }
        Self::new(
            Point2f::new(self.min.x - padding, self.min.y - padding)?,
            Point2f::new(self.max.x + padding, self.max.y + padding)?,
        )
    }

    /// Returns contains.
    pub fn contains(self, point: Point2f) -> Result<bool> {
        point.validate()?;
        Ok(point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y)
    }

    /// Returns union.
    pub fn union(self, other: Self) -> Result<Self> {
        Self::new(
            Point2f {
                x: self.min.x.min(other.min.x),
                y: self.min.y.min(other.min.y),
            },
            Point2f {
                x: self.max.x.max(other.max.x),
                y: self.max.y.max(other.max.y),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_and_shape_helpers_cover_common_2d_operations() {
        let a = Point2f::new(0.0, 0.0).unwrap();
        let b = Point2f::new(3.0, 4.0).unwrap();
        let segment = LineSegment2::new(a, b).unwrap();
        assert_eq!(segment.length().unwrap(), 5.0);
        assert_eq!(segment.midpoint(), Point2f::new(1.5, 2.0).unwrap());

        let x = Vector2f::new(1.0, 0.0).unwrap();
        let y = Vector2f::new(0.0, 1.0).unwrap();
        assert_eq!(x.dot(y).unwrap(), 0.0);
        assert_eq!(x.cross(y).unwrap(), 1.0);

        let circle = Circle2::new(a, 2.0).unwrap();
        assert!(circle
            .contains_point(Point2f::new(1.0, 1.0).unwrap())
            .unwrap());
    }

    #[test]
    fn polygon_reports_area_centroid_winding_and_containment() {
        let polygon = Polygon2f::new([
            Point2f::new(0.0, 0.0).unwrap(),
            Point2f::new(2.0, 0.0).unwrap(),
            Point2f::new(2.0, 2.0).unwrap(),
            Point2f::new(0.0, 2.0).unwrap(),
        ])
        .unwrap();
        assert_eq!(polygon.area().unwrap(), 4.0);
        assert!(!polygon.is_clockwise().unwrap());
        assert_eq!(polygon.centroid().unwrap(), Point2f::new(1.0, 1.0).unwrap());
        assert!(polygon
            .contains_point(Point2f::new(1.0, 1.0).unwrap())
            .unwrap());
    }
}
