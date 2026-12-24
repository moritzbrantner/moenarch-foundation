#![doc = include_str!("../README.md")]

mod affine;
mod broad_phase;
mod error;
mod point;
mod rect;
mod shape;
pub mod surface;

pub use affine::Affine2;
pub use broad_phase::{
    broad_phase_pairs_2d, BroadPhase2Config, BroadPhase2Strategy, BroadPhaseStats, CollisionPair,
    SpatialCellSize2, SpatialHashGrid2,
};
pub use error::{GeometryError, Result};
pub use point::{NormalizedPoint2, Point2f, Point2i, Size2u, Vector2f};
pub use rect::{RectF32, RectU32};
pub use shape::{Bounds2f, Circle2, LineIntersection2, LineSegment2, Polygon2f};
