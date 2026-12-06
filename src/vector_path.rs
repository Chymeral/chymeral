//! Retained vector geometry for the CLP v2.5 vector_path capability.
mod contact;
use crate::scene::Rect;
use contact::ContactTree;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
    math::{Point, point},
    path::Path,
};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum PathSegment {
    Move {
        to: [f32; 2],
    },
    Line {
        to: [f32; 2],
    },
    Cubic {
        c1: [f32; 2],
        c2: [f32; 2],
        to: [f32; 2],
    },
    Close,
}

/// Shape at one end of each open subpath.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// Shape where two consecutive segments meet, including a closed subpath's seam.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrokeStyle {
    pub start_cap: StrokeCap,
    pub end_cap: StrokeCap,
    pub join: StrokeJoin,
    /// Maximum corner-to-tip distance in stroke widths before a miter becomes a bevel.
    pub miter_limit: f32,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            start_cap: StrokeCap::Butt,
            end_cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
            miter_limit: 4.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PathPaint {
    Fill {
        color: [u8; 4],
    },
    Stroke {
        color: [u8; 4],
        width: f32,
        #[serde(default)]
        style: StrokeStyle,
    },
}

impl From<StrokeCap> for lyon_tessellation::LineCap {
    fn from(cap: StrokeCap) -> Self {
        match cap {
            StrokeCap::Butt => Self::Butt,
            StrokeCap::Round => Self::Round,
            StrokeCap::Square => Self::Square,
        }
    }
}

impl From<StrokeJoin> for lyon_tessellation::LineJoin {
    fn from(join: StrokeJoin) -> Self {
        match join {
            StrokeJoin::Miter => Self::Miter,
            StrokeJoin::Round => Self::Round,
            StrokeJoin::Bevel => Self::Bevel,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PathMesh {
    pub vertices: Arc<[[f32; 2]]>,
    contact: Arc<ContactTree>,
    pub bounds: Rect,
    segments: Arc<[PathSegment]>,
    paint: PathPaint,
}

impl PathMesh {
    pub fn build(segments: &[PathSegment], paint: PathPaint) -> Result<Self, &'static str> {
        if segments.is_empty() || segments.len() > 32 {
            return Err("path needs 1 to 32 segments");
        }
        fn coord(p: [f32; 2]) -> Result<Point, &'static str> {
            if p.iter().all(|v| v.is_finite() && v.abs() <= 2048.) {
                Ok(point(p[0], p[1]))
            } else {
                Err("path coordinate outside the supported range")
            }
        }
        let mut builder = Path::builder();
        let mut open = false;
        for op in segments {
            match *op {
                PathSegment::Move { to } => {
                    if open {
                        builder.end(false);
                    }
                    builder.begin(coord(to)?);
                    open = true;
                }
                PathSegment::Line { to } if open => {
                    builder.line_to(coord(to)?);
                }
                PathSegment::Cubic { c1, c2, to } if open => {
                    builder.cubic_bezier_to(coord(c1)?, coord(c2)?, coord(to)?);
                }
                PathSegment::Close if open => {
                    builder.end(true);
                    open = false;
                }
                _ => return Err("path segment requires an open subpath"),
            }
        }
        if open {
            builder.end(false);
        }
        let path = builder.build();
        let mut mesh: VertexBuffers<[f32; 2], u16> = VertexBuffers::new();
        match paint {
            PathPaint::Fill { .. } => {
                FillTessellator::new()
                    .tessellate_path(
                        &path,
                        &FillOptions::even_odd().with_tolerance(0.25),
                        &mut BuffersBuilder::new(&mut mesh, |v: FillVertex| {
                            v.position().to_array()
                        }),
                    )
                    .map_err(|_| "invalid path fill")?;
            }
            PathPaint::Stroke { width, style, .. } => {
                if !width.is_finite() || width <= 0. || width > 128. {
                    return Err("invalid path stroke width");
                }
                if !style.miter_limit.is_finite()
                    || style.miter_limit < StrokeOptions::MINIMUM_MITER_LIMIT
                {
                    return Err("invalid path stroke miter limit");
                }
                StrokeTessellator::new()
                    .tessellate_path(
                        &path,
                        &StrokeOptions::default()
                            .with_line_width(width)
                            .with_start_cap(style.start_cap.into())
                            .with_end_cap(style.end_cap.into())
                            .with_line_join(style.join.into())
                            .with_miter_limit(style.miter_limit)
                            .with_tolerance(0.25),
                        &mut BuffersBuilder::new(&mut mesh, |v: StrokeVertex| {
                            v.position().to_array()
                        }),
                    )
                    .map_err(|_| "invalid path stroke")?;
            }
        };
        if mesh.indices.is_empty() || mesh.indices.len() > 16384 {
            return Err("empty or oversized path mesh");
        }
        let vertices: Vec<_> = mesh
            .indices
            .iter()
            .map(|&i| mesh.vertices[usize::from(i)])
            .collect();
        let mut lo = vertices[0];
        let mut hi = lo;
        for p in &vertices {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let bounds = Rect::new(
            lo[0].into(),
            lo[1].into(),
            f64::from(hi[0]) - f64::from(lo[0]),
            f64::from(hi[1]) - f64::from(lo[1]),
        )
        .map_err(|_| "invalid path bounds")?;
        Ok(Self {
            contact: Arc::new(ContactTree::new(&vertices)),
            vertices: vertices.into(),
            bounds,
            paint,
            segments: segments.into(),
        })
    }

    pub fn color(&self) -> [u8; 4] {
        match self.paint {
            PathPaint::Fill { color } | PathPaint::Stroke { color, .. } => color,
        }
    }

    /// Preserve the retained mesh for paint-only changes with the same stroke geometry.
    pub fn updated(
        &self,
        segments: Option<&[PathSegment]>,
        paint: Option<PathPaint>,
    ) -> Result<Self, &'static str> {
        if segments.is_none() && paint.is_none() {
            return Err("path update requires segments or paint");
        }
        let paint = paint.unwrap_or_else(|| self.paint.clone());
        let same_shape = match (&self.paint, &paint) {
            (PathPaint::Fill { .. }, PathPaint::Fill { .. }) => true,
            (
                PathPaint::Stroke {
                    width: a,
                    style: sa,
                    ..
                },
                PathPaint::Stroke {
                    width: b,
                    style: sb,
                    ..
                },
            ) => a == b && sa == sb,
            _ => false,
        };
        if same_shape && segments.is_none_or(|s| s == self.segments.as_ref()) {
            return Ok(Self {
                paint,
                ..self.clone()
            });
        }
        Self::build(segments.unwrap_or(&self.segments), paint)
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        if self.color()[3] == 0 {
            return false;
        }
        self.vertices.as_chunks::<3>().0.iter().any(|t| {
            let edge = |a: [f32; 2], b: [f32; 2]| {
                (f64::from(b[0]) - f64::from(a[0])) * (y - f64::from(a[1]))
                    - (f64::from(b[1]) - f64::from(a[1])) * (x - f64::from(a[0]))
            };
            let sides = [edge(t[0], t[1]), edge(t[1], t[2]), edge(t[2], t[0])];
            sides.iter().any(|v| *v != 0.)
                && (sides.iter().all(|v| *v >= 0.) || sides.iter().all(|v| *v <= 0.))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_odd_fill_keeps_a_hole_with_same_direction_contours() {
        let mut segments = Vec::new();
        for r in [10., 4.] {
            segments.extend([
                PathSegment::Move { to: [-r, -r] },
                PathSegment::Line { to: [r, -r] },
                PathSegment::Line { to: [r, r] },
                PathSegment::Line { to: [-r, r] },
                PathSegment::Close,
            ]);
        }
        let mesh = PathMesh::build(&segments, PathPaint::Fill { color: [255; 4] }).unwrap();
        assert_eq!(mesh.bounds, Rect::new(-10., -10., 20., 20.).unwrap());
        assert!(mesh.contains(-7., 0.));
        assert!(!mesh.contains(0., 0.));
        assert!(!mesh.contains(11., 0.));
    }

    #[test]
    fn closed_seam_uses_join_and_color_edits_reuse_styled_geometry() {
        let segments = [
            PathSegment::Move { to: [20., 0.] },
            PathSegment::Line { to: [40., 80.] },
            PathSegment::Line { to: [0., 80.] },
            PathSegment::Close,
        ];
        let paint = |color, style| PathPaint::Stroke {
            color,
            width: 20.,
            style,
        };
        let style = StrokeStyle {
            start_cap: StrokeCap::Round,
            end_cap: StrokeCap::Square,
            ..Default::default()
        };
        let mesh = PathMesh::build(&segments, paint([255; 4], style)).unwrap();
        assert!(mesh.contains(20., -30.));
        let recolored = mesh.updated(None, Some(paint([127; 4], style))).unwrap();
        assert!(Arc::ptr_eq(&mesh.vertices, &recolored.vertices));
        assert!(Arc::ptr_eq(&mesh.contact, &recolored.contact));
        let beveled = mesh
            .updated(
                None,
                Some(paint(
                    [255; 4],
                    StrokeStyle {
                        miter_limit: 1.,
                        ..style
                    },
                )),
            )
            .unwrap();
        assert!(!beveled.contains(20., -7.));
        assert!(beveled.bounds.y() > mesh.bounds.y());
        for limit in [0.999, f32::NAN, f32::INFINITY] {
            assert!(
                mesh.updated(
                    None,
                    Some(paint(
                        [255; 4],
                        StrokeStyle {
                            miter_limit: limit,
                            ..style
                        }
                    ))
                )
                .is_err()
            );
        }
    }

    #[test]
    fn wire_defaults_preserve_old_strokes_and_reject_unknown_styles() {
        use serde_json::json;
        let mut basic = json!({"kind":"stroke","color":[1,2,3,4],"width":2});
        assert_eq!(
            serde_json::from_value::<PathPaint>(basic.clone()).unwrap(),
            PathPaint::Stroke {
                color: [1, 2, 3, 4],
                width: 2.,
                style: StrokeStyle::default()
            }
        );
        for invalid in [
            json!({"start_cap":"flat"}),
            json!({"join":"sharp"}),
            json!({"limit":2}),
            json!(null),
        ] {
            basic["style"] = invalid;
            assert!(serde_json::from_value::<PathPaint>(basic.clone()).is_err());
        }
    }

    #[test]
    fn rejects_invalid_stroke_and_segment_sequences() {
        let stroke = |width| PathPaint::Stroke {
            color: [255; 4],
            width,
            style: StrokeStyle::default(),
        };
        let line = PathSegment::Line { to: [10., 0.] };
        assert!(PathMesh::build(std::slice::from_ref(&line), stroke(1.)).is_err());
        let segments = [PathSegment::Move { to: [0., 0.] }, line];
        assert!(PathMesh::build(&segments, stroke(f32::NAN)).is_err());
        assert!(PathMesh::build(&segments, stroke(0.)).is_err());
    }
}
