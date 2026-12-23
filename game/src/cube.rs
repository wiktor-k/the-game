//! The star cube on the start screen: a glass cube, its edges and corners
//! bevelled a little unevenly, a faceted star inside, see-through. Its
//! facets give back a studio's lights as they turn. Drawn with vectors at
//! the screen's own pixels, a row at a time: each row is painted back to
//! front, blending, then sent to the screen, so no frame is kept.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use libm::{acosf, atan2f, cosf, floorf, powf, sinf, sqrtf};

/// A turn, as a quaternion: w, x, y, z.
pub type Turn = [f32; 4];
type V = [f32; 3];

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(v: V) -> V {
    scale(v, 1.0 / sqrtf(dot(v, v)))
}

/// 0 below `a`, 1 above `b`, smoothly between.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn qmul(a: Turn, b: Turn) -> Turn {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

/// A turn of `angle` radians about `v`.
pub fn axis(v: V, angle: f32) -> Turn {
    let (s, n) = (sinf(angle / 2.0), norm(v));
    [cosf(angle / 2.0), n[0] * s, n[1] * s, n[2] * s]
}

/// Turned `yaw` about the vertical, then `pitch` about the horizontal,
/// then `roll` in the screen's plane.
pub fn euler([yaw, pitch, roll]: [f32; 3]) -> Turn {
    qmul(
        axis([0.0, 0.0, 1.0], roll),
        qmul(axis([1.0, 0.0, 0.0], pitch), axis([0.0, 1.0, 0.0], yaw)),
    )
}

/// `b` after `a`.
pub fn then(a: Turn, b: Turn) -> Turn {
    qmul(b, a)
}

fn turn(q: Turn, v: V) -> V {
    let p = qmul(
        qmul(q, [0.0, v[0], v[1], v[2]]),
        [q[0], -q[1], -q[2], -q[3]],
    );
    [p[1], p[2], p[3]]
}

/// The way from `a` to `b`, `t` of it.
pub fn slerp(a: Turn, b: Turn, t: f32) -> Turn {
    let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let b = match d < 0.0 {
        true => {
            d = -d;
            b.map(|x| -x)
        }
        false => b,
    };
    if d > 0.9995 {
        let r: Turn = core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        let l = sqrtf(r.iter().map(|x| x * x).sum());
        return r.map(|x| x / l);
    }
    let th = acosf(d);
    let s = sinf(th);
    core::array::from_fn(|i| (a[i] * sinf((1.0 - t) * th) + b[i] * sinf(t * th)) / s)
}

/// How far apart two turns are, in radians.
pub fn angle_between(a: Turn, b: Turn) -> f32 {
    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    2.0 * acosf(d.abs().min(1.0))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Face,
    Edge,
    Corner,
}

/// A flat piece of the cube's surface: its corners in order round it, and
/// which way it faces.
#[derive(Clone, Copy)]
struct Facet {
    kind: Kind,
    ids: [u8; 4],
    len: usize,
    n: V,
}

const VERTS: usize = 24;
/// Six faces, twelve bevelled edges, eight cut corners.
const FACETS: usize = 26;
const BUBBLES: usize = 40;
/// A little longer one way than the others.
const SIZE: V = [1.0, 0.97, 1.03];
/// The eye looks along z, from `EYE` away, at the screen's plane.
const EYE: f32 = 6.0;
/// The star: points out and in, and its middle's height above and below.
const STAR_OUT: f32 = 0.72;
const STAR_IN: f32 = 0.29;
const STAR_APEX: f32 = 0.22;

/// The studio: a big soft light up right, smaller ones up left, overhead
/// and to the right, the floor dark. Each: where from, how bright, and how
/// wide (the cosine its light starts at).
struct Light(V, f32, f32);

/// The cube, its shape worked out once.
pub struct Cube {
    verts: [V; VERTS],
    facets: [Facet; FACETS],
    /// Inside the glass: where, and how big (0 to 1).
    bubbles: [[f32; 4]; BUBBLES],
    lights: [Light; 4],
}

/// The same numbers as the mockup's: its `Math` was in doubles, and so
/// is this, so the cuts and the bubbles come out the same.
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        let v = f64::from(self.0) * 1_103_515_245.0 + 12345.0;
        self.0 = (v as u64 & 0x7fff_ffff) as u32;
        (f64::from(self.0) / f64::from(0x7fff_ffff)) as f32
    }
}

impl Default for Cube {
    fn default() -> Self {
        Self::new()
    }
}

impl Cube {
    pub fn new() -> Self {
        let mut rand = Random(11);
        let corners: [V; 8] = core::array::from_fn(|k| {
            let s = |bit: usize| if k >> bit & 1 == 1 { 1.0 } else { -1.0 };
            [s(2), s(1), s(0)]
        });
        // Each corner cut by its own amount, so no two facets are quite
        // alike.
        let cut: [f32; 8] = core::array::from_fn(|_| 0.06 + rand.next() * 0.11);
        // Corner k's point on the face across axis a: number k * 3 + a.
        let verts: [V; VERTS] = core::array::from_fn(|i| {
            let (k, a) = (i / 3, i % 3);
            core::array::from_fn(|j| {
                let v = corners[k][j];
                (if j == a { v } else { v * (1.0 - cut[k]) }) * SIZE[j]
            })
        });
        let order = |kind: Kind, ids: &[u8]| {
            let c = scale(
                ids.iter()
                    .fold([0.0; 3], |m, &i| add(m, verts[usize::from(i)])),
                1.0 / ids.len() as f32,
            );
            let n = norm(c);
            let u = norm(sub(verts[usize::from(ids[0])], c));
            let w = cross(n, u);
            let at = |i: u8| {
                let a = sub(verts[usize::from(i)], c);
                atan2f(dot(a, w), dot(a, u))
            };
            let mut sorted = [0; 4];
            sorted[..ids.len()].copy_from_slice(ids);
            sorted[..ids.len()].sort_unstable_by(|&p, &q| at(p).total_cmp(&at(q)));
            Facet {
                kind,
                ids: sorted,
                len: ids.len(),
                n,
            }
        };
        let mut facets = heapless::Vec::<Facet, FACETS>::new();
        // A face across each axis, either side.
        for (a, s) in (0..3).flat_map(|a| [(a, -1.0), (a, 1.0)]) {
            let ids: heapless::Vec<u8, 4> = (0..8)
                .filter(|&k| corners[k][a] == s)
                .map(|k| (k * 3 + a) as u8)
                .collect();
            let _ = facets.push(order(Kind::Face, &ids));
        }
        for a in 0..3 {
            let (b, c) = match a {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            for sb in [-1.0, 1.0] {
                for sc in [-1.0, 1.0] {
                    let ids: heapless::Vec<u8, 4> = (0..8)
                        .filter(|&k| corners[k][b] == sb && corners[k][c] == sc)
                        .flat_map(|k| [(k * 3 + b) as u8, (k * 3 + c) as u8])
                        .collect();
                    let _ = facets.push(order(Kind::Edge, &ids));
                }
            }
        }
        for k in 0..8 {
            let ids = [k * 3, k * 3 + 1, k * 3 + 2].map(|i| i as u8);
            let _ = facets.push(order(Kind::Corner, &ids));
        }
        let bubbles = core::array::from_fn(|_| {
            let mut b: [f32; 4] = core::array::from_fn(|_| rand.next());
            for v in &mut b[..3] {
                *v = *v * 1.6 - 0.8;
            }
            b
        });
        let key = norm([0.6, -0.65, -0.45]);
        Self {
            verts,
            facets: facets.into_array().unwrap_or_else(|_| unreachable!()),
            bubbles,
            lights: [
                Light(key, 1.2, 0.8),
                Light(norm([-0.7, -0.4, -0.6]), 0.6, 0.86),
                Light(norm([0.05, -1.0, 0.1]), 0.7, 0.9),
                Light(norm([1.0, 0.1, 0.2]), 0.8, 0.9),
            ],
        }
    }

    /// The big light's direction.
    fn key(&self) -> V {
        self.lights[0].0
    }

    /// How bright the studio is seen along `r`.
    fn env(&self, r: V) -> f32 {
        let lit: f32 = (self.lights.iter())
            .map(|Light(d, k, from)| k * smooth(*from, 0.98, dot(r, *d)))
            .sum();
        lit + 0.1 * (-r[1]).max(0.0)
    }

    /// Draws the cube turned by `q`, its middle at `centre` and `size`
    /// pixels across, `ms` into its shimmer, on what's there: only where
    /// it is, black under it.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        centre: (f32, f32),
        size: f32,
        q: Turn,
        ms: u32,
    ) -> Result<(), D::Error> {
        let shapes = self.shapes(centre, size, q, ms);
        paint(d, &shapes)
    }

    /// What to paint, back to front.
    fn shapes(&self, (x, y): (f32, f32), size: f32, q: Turn, ms: u32) -> Shapes {
        let h = size / 2.0;
        let project = |p: V| {
            let k = EYE / (EYE + p[2]);
            (x + p[0] * h * k, y + p[1] * h * k)
        };
        let points = self.verts.map(|v| turn(q, v));
        // Each facet: which way it faces now, and how far it is.
        let mut back: heapless::Vec<(f32, usize, V), FACETS> = heapless::Vec::new();
        let mut front: heapless::Vec<(f32, usize, V), FACETS> = heapless::Vec::new();
        for (i, f) in self.facets.iter().enumerate() {
            let n = turn(q, f.n);
            let z = f.ids[..f.len]
                .iter()
                .map(|&v| points[usize::from(v)][2])
                .sum::<f32>()
                / f.len as f32;
            let _ = match n[2] > 0.0 {
                true => back.push((z, i, n)),
                false => front.push((z, i, n)),
            };
        }
        let far_first =
            |a: &(f32, usize, V), b: &(f32, usize, V)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
        back.sort_unstable_by(far_first);
        front.sort_unstable_by(far_first);
        let outline = |i: usize| {
            let f = &self.facets[i];
            let mut pts: heapless::Vec<(f32, f32), 4> = heapless::Vec::new();
            for &v in &f.ids[..f.len] {
                let _ = pts.push(project(points[usize::from(v)]));
            }
            pts
        };
        let mut shapes = Shapes::new();
        let mut put = |form: Form, paint: Paint| {
            let _ = shapes.push(Shape::new(form, paint));
        };

        // Inside: the far facets, lit by what comes through them.
        for &(_, i, n) in &back {
            let through = self.env(norm([-n[0], -n[1], n[2]]));
            let deep = 0.55 + 0.45 * dot(n, [0.3, -0.5, 0.8]).max(0.0);
            let color = [
                6.0 + 50.0 * through,
                18.0 + 80.0 * through * deep,
                95.0 + 90.0 * deep + 60.0 * through,
            ];
            put(Form::Poly(outline(i)), Paint::Fill(color, 1.0));
        }
        for &(_, i, _) in &back {
            outlined(&mut put, &outline(i), [140.0, 185.0, 255.0], 0.35, 1.0);
        }

        // Bubbles behind the star, the star far facets to near, the rest.
        let bubble = |put: &mut dyn FnMut(Form, Paint), b: &[f32; 4]| {
            let (bx, by) = project(turn(q, [b[0], b[1], b[2]]));
            let rad = (0.5 + b[3] * 1.4) * size / 300.0;
            put(
                Form::Disc((bx + rad * 0.3, by + rad * 0.3), rad * 1.2),
                Paint::Fill([10.0, 30.0, 120.0], 0.6),
            );
            put(
                Form::Disc((bx, by), rad),
                Paint::Fill([215.0, 235.0, 255.0], 0.45 + 0.45 * b[3]),
            );
        };
        let behind = |b: &&[f32; 4]| turn(q, [b[0], b[1], b[2]])[2] > 0.0;
        for b in self.bubbles.iter().filter(behind) {
            bubble(&mut put, b);
        }
        let point = |i: usize| {
            let a = -core::f32::consts::FRAC_PI_2 + i as f32 * core::f32::consts::PI / 5.0;
            let r = if i % 2 == 1 { STAR_IN } else { STAR_OUT };
            [cosf(a) * r, sinf(a) * r, 0.0]
        };
        let mut star: heapless::Vec<(f32, [V; 3], V), 20> = heapless::Vec::new();
        for apex in [-STAR_APEX, STAR_APEX] {
            for i in 0..10 {
                let [a, b, c] =
                    [[0.0, 0.0, apex], point(i), point((i + 1) % 10)].map(|v| turn(q, v));
                let mut n = norm(cross(sub(b, a), sub(c, a)));
                if n[2] > 0.0 {
                    n = scale(n, -1.0);
                }
                let _ = star.push(((a[2] + b[2] + c[2]) / 3.0, [a, b, c], n));
            }
        }
        star.sort_unstable_by(|s, t| t.0.total_cmp(&s.0));
        for (_, tri, n) in &star {
            let lit = dot(*n, self.key()).max(0.0);
            let shine = powf(lit, 6.0);
            let color = [
                255.0 - 20.0 * (1.0 - lit),
                150.0 + 85.0 * lit + 15.0 * shine,
                20.0 * lit + 110.0 * shine,
            ];
            put(
                Form::Poly(tri.iter().map(|&v| project(v)).collect()),
                Paint::Fill(color, 1.0),
            );
        }
        for b in self.bubbles.iter().filter(|b| !behind(b)) {
            bubble(&mut put, b);
        }

        // The near facets: glass, each giving back the studio as it faces,
        // more of it at a glance; big faces thin, bevels thick.
        let view = [0.0, 0.0, 1.0];
        let bounce = |n: V| norm(sub(view, scale(n, 2.0 * dot(n, view))));
        for &(_, i, n) in &front {
            let kind = self.facets[i].kind;
            let pts = outline(i);
            let glance = 1.0 - n[2].abs();
            let big = kind == Kind::Face;
            let shine = (self.env(bounce(n)) * (0.35 + 0.65 * glance) + 0.15 * powf(glance, 3.0))
                * if big { 0.35 } else { 1.0 };
            let diffuse = dot(n, self.key()).max(0.0);
            let thick = match kind {
                Kind::Face => 0.06 + 0.14 * glance,
                Kind::Edge => 0.32,
                Kind::Corner => 0.4,
            };
            let color = [
                15.0 + 40.0 * diffuse + 240.0 * shine,
                45.0 + 70.0 * diffuse + 220.0 * shine,
                215.0 + 40.0 * diffuse + 60.0 * shine,
            ];
            put(
                Form::Poly(pts.clone()),
                Paint::Fill(color, (thick + 0.8 * shine).min(1.0)),
            );
            if big {
                // A sheen across the face, sliding as it turns.
                let at = 0.5 + 0.45 * sinf(n[0] * 2.2 + n[1] * 1.3);
                put(
                    Form::Poly(pts.clone()),
                    Paint::Sheen {
                        from: pts[0],
                        to: pts[2],
                        stops: [
                            ((at - 0.18).max(0.0), 0.0),
                            (at, 0.1 + 0.35 * shine),
                            ((at + 0.06).min(1.0), 0.0),
                        ],
                    },
                );
            }
            let rim = [170.0 + 85.0 * shine, 205.0 + 50.0 * shine, 255.0];
            let alpha = 0.45 + 0.5 * (shine + diffuse * 0.5).min(1.0);
            outlined(&mut put, &pts, rim, alpha, (size / 220.0).max(1.0));
        }

        // A glint on the corner facet that shines most.
        let glint = (front.iter())
            .filter(|&&(_, i, _)| self.facets[i].kind == Kind::Corner)
            .map(|&(_, i, n)| (i, self.env(bounce(n))))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, s)) = glint.filter(|&(_, s)| s > 0.05) {
            let f = &self.facets[i];
            let c = f.ids[..f.len]
                .iter()
                .fold([0.0; 3], |m, &v| add(m, points[usize::from(v)]));
            let (gx, gy) = project(scale(c, 1.0 / f.len as f32));
            let len = size / 30.0 * (1.0 + 0.35 * sinf(ms as f32 / 300.0)) * (s * 2.0).min(1.0);
            let w = len / 10.0;
            let white = Paint::Fill([255.0; 3], (0.4 + s).min(0.95));
            let diamond = |pts: [(f32, f32); 4]| Form::Poly(pts.into_iter().collect());
            put(
                diamond([(gx - len, gy), (gx, gy - w), (gx + len, gy), (gx, gy + w)]),
                white,
            );
            put(
                diamond([(gx, gy - len), (gx + w, gy), (gx, gy + len), (gx - w, gy)]),
                white,
            );
            put(Form::Disc((gx, gy), w * 1.6), white);
        }
        shapes
    }
}

/// The shapes of a frame: facets filled and their sides drawn, bubbles,
/// the star's facets, a glint.
type Shapes = heapless::Vec<Shape, 320>;

/// The sides of the polygon `pts`, lines `w` wide, each its own shape.
fn outlined(
    put: &mut dyn FnMut(Form, Paint),
    pts: &[(f32, f32)],
    color: [f32; 3],
    alpha: f32,
    w: f32,
) {
    for i in 0..pts.len() {
        let side = thick((pts[i], pts[(i + 1) % pts.len()]), w);
        put(
            Form::Poly(side.into_iter().collect()),
            Paint::Fill(color, alpha),
        );
    }
}

/// Where a shape is: a convex polygon's corners in order, or a disc's
/// middle and radius.
#[derive(Clone)]
enum Form {
    Poly(heapless::Vec<(f32, f32), 4>),
    Disc((f32, f32), f32),
}

/// How a shape is painted: colour (0 to 255 each) and opacity, or a sheen
/// whose opacity goes up to and down from a peak along a line.
#[derive(Clone, Copy)]
enum Paint {
    Fill([f32; 3], f32),
    Sheen {
        from: (f32, f32),
        to: (f32, f32),
        /// Where along it (0 to 1), and how opaque: none, the peak, none.
        stops: [(f32, f32); 3],
    },
}

/// The sheen's colour.
const SHEEN: [f32; 3] = [220.0, 235.0, 255.0];

struct Shape {
    form: Form,
    paint: Paint,
    /// The rows and columns it's on.
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

impl Shape {
    fn new(form: Form, paint: Paint) -> Self {
        let (left, top, right, bottom) = match &form {
            Form::Poly(pts) => pts.iter().fold(
                (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
                |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)),
            ),
            &Form::Disc((x, y), r) => (x - r, y - r, x + r, y + r),
        };
        Self {
            form,
            paint,
            top,
            bottom,
            left,
            right,
        }
    }

    /// Where it crosses the row at `y`, left to right.
    fn span(&self, y: f32) -> Option<(f32, f32)> {
        match &self.form {
            Form::Poly(pts) => span(pts, y),
            // Too small to cross a row's samples: a dot.
            &Form::Disc(c, r) => disc_span(c, r.max(0.6), y),
        }
    }
}

/// Where a convex polygon crosses the row at `y`, left to right.
fn span(pts: &[(f32, f32)], y: f32) -> Option<(f32, f32)> {
    let mut found: Option<(f32, f32)> = None;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.1 <= y && y < b.1) || (b.1 <= y && y < a.1) {
            let x = a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1);
            found = Some(found.map_or((x, x), |(l, r)| (l.min(x), r.max(x))));
        }
    }
    found
}

/// Where a disc crosses the row at `y`.
fn disc_span((x, cy): (f32, f32), r: f32, y: f32) -> Option<(f32, f32)> {
    let dy = y - cy;
    let w = r * r - dy * dy;
    (w >= 0.0).then(|| (x - sqrtf(w), x + sqrtf(w)))
}

/// A line `w` wide from `a` to `b`, its ends rounded off by half that: as
/// a polygon.
fn thick((a, b): ((f32, f32), (f32, f32)), w: f32) -> [(f32, f32); 4] {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = sqrtf(dx * dx + dy * dy).max(1e-3);
    let (ux, uy) = (dx / l * w / 2.0, dy / l * w / 2.0);
    [
        (a.0 - ux - uy, a.1 - uy + ux),
        (b.0 + ux - uy, b.1 + uy + ux),
        (b.0 + ux + uy, b.1 + uy - ux),
        (a.0 - ux + uy, a.1 - uy - ux),
    ]
}

/// Widest stretch of a row painted at once.
const CHUNK: usize = 256;
/// Each row is looked at twice, a quarter of the way down and three
/// quarters, and each pixel covered as much as a span overlaps it: edges
/// come out smooth.
const SUBROWS: [f32; 2] = [0.25, 0.75];

/// Adds `weight` times how much of each pixel from `x0` the span `l..r`
/// covers, into `cover`.
fn cover(cover: &mut [f32], x0: i32, (l, r): (f32, f32), weight: f32) {
    // A cast rounds towards 0, a pixel off left of 0: covered by nothing
    // there. Cheaper than flooring, which has no instruction here.
    let first = (l as i32 - x0).max(0);
    let last = (r as i32 - x0).min(cover.len() as i32 - 1);
    for i in first..=last {
        let px = (x0 + i) as f32;
        let c = (r.min(px + 1.0) - l.max(px)).clamp(0.0, 1.0) * weight;
        let at = &mut cover[i as usize];
        *at += c;
    }
}

/// Paints `shapes` over the screen, where they are, black under them.
fn paint<D: DrawTarget<Color = Rgb565>>(d: &mut D, shapes: &[Shape]) -> Result<(), D::Error> {
    let area = d.bounding_box();
    let (l, t, r, b) = shapes.iter().fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(l, t, r, b), s| (l.min(s.left), t.min(s.top), r.max(s.right), b.max(s.bottom)),
    );
    let Some(br) = area.bottom_right() else {
        return Ok(());
    };
    let x0 = (floorf(l) as i32).max(area.top_left.x);
    let x1 = (floorf(r) as i32 + 1).min(br.x + 1);
    let y0 = (floorf(t) as i32).max(area.top_left.y);
    let y1 = (floorf(b) as i32 + 1).min(br.y + 1);
    let mut row = [[0.0f32; 3]; CHUNK];
    let mut cov = [0.0f32; CHUNK];
    for y in y0..y1 {
        let mut cx = x0;
        while cx < x1 {
            let w = ((x1 - cx) as usize).min(CHUNK);
            let row = &mut row[..w];
            row.fill([0.0; 3]);
            for s in shapes {
                let (fy, ly) = (y as f32, y as f32 + 1.0);
                if s.bottom < fy
                    || s.top > ly
                    || s.right < cx as f32
                    || s.left > (cx + w as i32) as f32
                {
                    continue;
                }
                // Only the pixels its spans cover.
                let spans = SUBROWS.map(|sub| s.span(y as f32 + sub));
                let Some((l, r)) =
                    spans
                        .iter()
                        .flatten()
                        .fold(None, |m: Option<(f32, f32)>, &(l, r)| {
                            Some(m.map_or((l, r), |(ml, mr)| (ml.min(l), mr.max(r))))
                        })
                else {
                    continue;
                };
                let from = (l as i32 - cx).clamp(0, w as i32) as usize;
                let to = (r as i32 + 1 - cx).clamp(0, w as i32) as usize;
                let sx = cx + from as i32;
                let cov = &mut cov[from..to];
                cov.fill(0.0);
                for sp in spans.into_iter().flatten() {
                    cover(cov, sx, sp, 1.0 / SUBROWS.len() as f32);
                }
                for (i, (px, &c)) in row[from..to].iter_mut().zip(cov.iter()).enumerate() {
                    if c <= 0.0 {
                        continue;
                    }
                    let (color, alpha) = match s.paint {
                        Paint::Fill(color, a) => (color, a),
                        Paint::Sheen { from, to, stops } => {
                            let (gx, gy) = (to.0 - from.0, to.1 - from.1);
                            let p = (
                                (sx + i as i32) as f32 + 0.5 - from.0,
                                y as f32 + 0.5 - from.1,
                            );
                            let along = (p.0 * gx + p.1 * gy) / (gx * gx + gy * gy).max(1e-6);
                            (SHEEN, sheen(stops, along))
                        }
                    };
                    let a = (alpha * c).min(1.0);
                    for k in 0..3 {
                        px[k] += (color[k].min(255.0) - px[k]) * a;
                    }
                }
            }
            let colors = row
                .iter()
                .enumerate()
                .map(|(i, &[r, g, b])| dither([r, g, b], cx + i as i32, y));
            d.fill_contiguous(
                &Rectangle::new(Point::new(cx, y), Size::new(w as u32, 1)),
                colors,
            )?;
            cx += w as i32;
        }
    }
    Ok(())
}

/// A sheen's opacity `along` its line: rising from none to the peak and
/// back, none outside.
fn sheen(stops: [(f32, f32); 3], along: f32) -> f32 {
    let [(a, _), (b, peak), (c, _)] = stops;
    if along <= a || along >= c {
        0.0
    } else if along < b {
        peak * (along - a) / (b - a).max(1e-6)
    } else {
        peak * (c - along) / (c - b).max(1e-6)
    }
}

/// A colour (0 to 255 each) on the screen's fewer: ordered dithering, so
/// the glass's soft changes don't band.
fn dither([r, g, b]: [f32; 3], x: i32, y: i32) -> Rgb565 {
    const BAYER: [[f32; 4]; 4] = [
        [0.0, 8.0, 2.0, 10.0],
        [12.0, 4.0, 14.0, 6.0],
        [3.0, 11.0, 1.0, 9.0],
        [15.0, 7.0, 13.0, 5.0],
    ];
    let t = (BAYER[(y & 3) as usize][(x & 3) as usize] + 0.5) / 16.0;
    // Never below 0: the cast floors.
    let q = |v: f32, max: f32| ((v.clamp(0.0, 255.0) * (max / 255.0) + t) as u8).min(max as u8);
    Rgb565::new(q(r, 31.0), q(g, 63.0), q(b, 31.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_come_back_round() {
        let a = euler([1.2, -0.3, 0.5]);
        let b = euler([0.3, 0.4, -0.2]);
        assert!(angle_between(a, a) < 1e-3);
        let half = slerp(a, b, 0.5);
        let (ab, ah) = (angle_between(a, b), angle_between(a, half));
        assert!((ah * 2.0 - ab).abs() < 1e-3, "halfway: {ah} of {ab}");
        assert!(angle_between(slerp(a, b, 1.0), b) < 1e-3);
    }

    #[test]
    fn it_has_six_faces_twelve_edges_and_eight_corners() {
        let cube = Cube::new();
        let count = |k: Kind| cube.facets.iter().filter(|f| f.kind == k).count();
        assert_eq!(
            (count(Kind::Face), count(Kind::Edge), count(Kind::Corner)),
            (6, 12, 8)
        );
        // Every facet faces out, its points round it in order.
        for f in &cube.facets {
            let c = f.ids[..f.len]
                .iter()
                .fold([0.0; 3], |m, &i| add(m, cube.verts[usize::from(i)]));
            assert!(dot(c, f.n) > 0.0);
        }
    }
}
