//! Positive-area contact against the retained tessellation, in path-local coordinates.
use super::PathMesh;
use crate::scene::Rect;

type Point = [f64; 2];
type Triangle = [Point; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    min: Point,
    max: Point,
}

impl Bounds {
    fn triangle([a, b, c]: Triangle) -> Self {
        Self {
            min: [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])],
            max: [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])],
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: [self.min[0].min(other.min[0]), self.min[1].min(other.min[1])],
            max: [self.max[0].max(other.max[0]), self.max[1].max(other.max[1])],
        }
    }

    fn overlaps(self, other: Self) -> bool {
        (0..2).all(|i| self.min[i] < other.max[i] && other.min[i] < self.max[i])
    }

    fn corners(self) -> [Point; 4] {
        [
            self.min,
            [self.max[0], self.min[1]],
            self.max,
            [self.min[0], self.max[1]],
        ]
    }
}

fn side(a: Point, b: Point, p: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

// For each triangle edge at least one vertex of the other convex shape must
// lie strictly on its interior side. Equality alone is edge or vertex contact.
fn inside_edge_axes(t: Triangle, polygon: &[Point]) -> bool {
    let area = side(t[0], t[1], t[2]);
    if area == 0. {
        return false;
    }
    let winding = area.signum();
    (0..3).all(|i| {
        polygon
            .iter()
            .any(|&p| winding * side(t[i], t[(i + 1) % 3], p) > 0.)
    })
}

fn triangle(vertices: &[[f32; 2]], index: usize) -> Triangle {
    vertices.as_chunks::<3>().0[index].map(|p| p.map(f64::from))
}

/// A broad-phase tree built once per tessellation. Leaves refer to the same
/// triangles that the renderer draws; translation and recoloring reuse it.
#[derive(Debug, PartialEq)]
pub(super) struct ContactTree {
    bounds: Bounds,
    contents: Contents,
}

#[derive(Debug, PartialEq)]
enum Contents {
    Leaf(Box<[usize]>),
    Branch(Box<[ContactTree; 2]>),
}

impl ContactTree {
    pub(super) fn new(vertices: &[[f32; 2]]) -> Self {
        let mut entries: Vec<_> = vertices
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .map(|(i, t)| (i, Bounds::triangle(t.map(|p| p.map(f64::from)))))
            .collect();
        Self::partition(&mut entries)
    }

    fn partition(entries: &mut [(usize, Bounds)]) -> Self {
        let bounds = entries
            .iter()
            .map(|entry| entry.1)
            .reduce(Bounds::union)
            .expect("nonempty tessellation");
        let contents = if entries.len() <= 8 {
            Contents::Leaf(entries.iter().map(|entry| entry.0).collect())
        } else {
            let axis = usize::from(bounds.max[1] - bounds.min[1] > bounds.max[0] - bounds.min[0]);
            let middle = entries.len() / 2;
            let center = |b: Bounds| b.min[axis] + b.max[axis];
            entries.select_nth_unstable_by(middle, |a, b| center(a.1).total_cmp(&center(b.1)));
            let (left, right) = entries.split_at_mut(middle);
            Contents::Branch(Box::new([Self::partition(left), Self::partition(right)]))
        };
        Self { bounds, contents }
    }

    fn any(&self, area: Bounds, test: &impl Fn(usize) -> bool) -> bool {
        self.bounds.overlaps(area)
            && match &self.contents {
                Contents::Leaf(indices) => indices.iter().copied().any(test),
                Contents::Branch(children) => children.iter().any(|child| child.any(area, test)),
            }
    }
}

impl PathMesh {
    pub(crate) fn intersects_rect(&self, world: Rect, area: Rect) -> bool {
        if self.color()[3] == 0 {
            return false;
        }
        let Some(area) = world.intersection(area) else {
            return false;
        };
        let x = (area.x() - world.x()) + self.bounds.x();
        let y = (area.y() - world.y()) + self.bounds.y();
        let query = Bounds {
            min: [x, y],
            max: [x + area.width(), y + area.height()],
        };
        let corners = query.corners();
        self.contact.any(query, &|index| {
            let t = triangle(&self.vertices, index);
            // The box contributes its two axes, the triangle the remaining three.
            Bounds::triangle(t).overlaps(query) && inside_edge_axes(t, &corners)
        })
    }

    pub(crate) fn intersects_path(&self, world: Rect, other: &Self, other_world: Rect) -> bool {
        if self.color()[3] == 0 || other.color()[3] == 0 {
            return false;
        }
        let (small, a, large, b) = if self.vertices.len() <= other.vertices.len() {
            (self, world, other, other_world)
        } else {
            (other, other_world, self, world)
        };
        let dx = (a.x() - b.x()) + (large.bounds.x() - small.bounds.x());
        let dy = (a.y() - b.y()) + (large.bounds.y() - small.bounds.y());
        small.vertices.as_chunks::<3>().0.iter().any(|vertices| {
            let t = vertices.map(|[x, y]| [f64::from(x) + dx, f64::from(y) + dy]);
            let bounds = Bounds::triangle(t);
            large.contact.any(bounds, &|index| {
                let u = triangle(&large.vertices, index);
                Bounds::triangle(u).overlaps(bounds)
                    && inside_edge_axes(t, &u)
                    && inside_edge_axes(u, &t)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_path::{PathPaint, PathSegment};

    fn filled([a, b, c]: [[f32; 2]; 3]) -> PathMesh {
        PathMesh::build(
            &[
                PathSegment::Move { to: a },
                PathSegment::Line { to: b },
                PathSegment::Line { to: c },
                PathSegment::Close,
            ],
            PathPaint::Fill { color: [255; 4] },
        )
        .unwrap()
    }

    #[test]
    fn diagonal_contact_requires_positive_area_in_both_directions() {
        let a = filled([[0., 0.], [4., 0.], [0., 4.]]);
        let b = filled([[4., 4.], [4., 0.], [0., 4.]]);
        let world = Rect::new(20.25, -100.5, 4., 4.).unwrap();
        for (dx, expected) in [(0., false), (0.000001, false), (-0.000001, true)] {
            let moved = Rect::new(world.x() + dx, world.y(), 4., 4.).unwrap();
            assert_eq!(a.intersects_path(world, &b, moved), expected);
            assert_eq!(b.intersects_path(moved, &a, world), expected);
        }
        // The lower-left corner is the rectangle's only point on the hypotenuse.
        let corner = Rect::new(world.x() + 2., world.y() + 2., 1., 1.).unwrap();
        assert!(!a.intersects_rect(world, corner));
        let sliver = Rect::new(corner.x() - 0.000001, corner.y(), 1., 1.).unwrap();
        assert!(a.intersects_rect(world, sliver));
        assert!(a.intersects_path(world, &a, world));
    }

    #[test]
    fn crossing_interiors_and_fully_transparent_paint() {
        let wide = filled([[-6., -1.], [6., -1.], [0., 1.]]);
        let tall = filled([[-1., -6.], [1., -6.], [0., 6.]]);
        assert!(wide.intersects_path(wide.bounds, &tall, tall.bounds));
        let clear = tall
            .updated(None, Some(PathPaint::Fill { color: [0; 4] }))
            .unwrap();
        assert!(!wide.intersects_path(wide.bounds, &clear, clear.bounds));
        assert!(!clear.intersects_rect(clear.bounds, wide.bounds));
    }
}
