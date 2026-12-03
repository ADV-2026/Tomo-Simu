//! Tomography simulation core (no GUI dependencies).
//!
//! Port of the LabVIEW "Tomography" example:
//! an X-ray source travels once around a round body (unit circle) that
//! contains a few objects. For every source position ("take") and every
//! pixel of an N x N grid we compute how much object material the ray
//! source -> pixel passes through. That per-take image is the "current scan"
//! (a fan of shadows). Summing all takes is a plain, unfiltered
//! back-projection: the objects show up as bright, blurred areas.
//!
//! In parallel a ramp-filtered back-projection (FBP) is accumulated, which
//! gives a much sharper "results" image. It uses parallel-beam line integrals
//! at the same angles (the source sits on the body rim, where fan-beam FBP's
//! 1/L^2 weight would blow up). Both are kept so the GUI can
//! switch between them at any time.
//!
//! Phantoms: Christmas tree (default), snowflake, and the classic three
//! round flaws of the LabVIEW demo.

use std::f32::consts::{PI, TAU};

/// A circle `(x0, y0, r)` in world coordinates. The body is the unit circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

/// Geometry of one object inside the body.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Circle(Circle),
    /// Simple (non-self-intersecting) polygon, may be non-convex.
    Polygon(Vec<(f32, f32)>),
}

/// One object of a phantom: a shape, its attenuation and its display colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub shape: Shape,
    /// Attenuation per unit length (the classic flaws all use 1.0).
    pub density: f32,
    /// Colour in the "real situation" view (RGB).
    pub color: [u8; 3],
}

impl Object {
    /// Attenuation along the infinite line through `p1` and `p2`.
    pub fn attenuation(&self, p1: (f32, f32), p2: (f32, f32)) -> f32 {
        let l = match &self.shape {
            Shape::Circle(c) => cut_length(c, p1, p2),
            Shape::Polygon(pts) => polygon_cut_length(pts, p1, p2),
        };
        l * self.density
    }

    /// Angular extent of the object as seen from `src`, as two absolute angles
    /// `(min, max)` in radians: the edges of the shadow it throws.
    /// `None` if the source sits inside the object.
    pub fn shadow_edges(&self, src: (f32, f32)) -> Option<(f32, f32)> {
        match &self.shape {
            Shape::Circle(f) => {
                let (dx, dy) = (f.x - src.0, f.y - src.1);
                let d = dx.hypot(dy);
                if d <= f.r {
                    return None;
                }
                let centre_angle = dy.atan2(dx);
                let half = (f.r / d).asin();
                Some((centre_angle - half, centre_angle + half))
            }
            Shape::Polygon(pts) => {
                // Angles relative to the direction towards the body centre:
                // everything inside the body lies within +-90 deg of it, so
                // there is no wrap-around.
                let reference = (-src.1).atan2(-src.0);
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for &(x, y) in pts {
                    let a = wrap((y - src.1).atan2(x - src.0) - reference);
                    lo = lo.min(a);
                    hi = hi.max(a);
                }
                (lo <= hi).then_some((reference + lo, reference + hi))
            }
        }
    }
}

/// Wrap an angle to `-PI..=PI`.
fn wrap(a: f32) -> f32 {
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

/// Selectable test objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phantom {
    /// Christmas tree: foliage, trunk and baubles (default).
    #[default]
    ChristmasTree,
    /// Simple six-armed snowflake.
    Snowflake,
    /// The three round flaws of the original LabVIEW demo.
    ClassicFlaws,
}

impl Phantom {
    pub const ALL: [Phantom; 3] = [Phantom::ChristmasTree, Phantom::Snowflake, Phantom::ClassicFlaws];

    pub fn label(self) -> &'static str {
        match self {
            Phantom::ChristmasTree => "Christmas tree",
            Phantom::Snowflake => "Snowflake",
            Phantom::ClassicFlaws => "3 flaws (classic)",
        }
    }

    /// Caption of the "real situation" view.
    pub fn caption(self) -> &'static str {
        match self {
            Phantom::ChristmasTree => "real situation: Christmas tree",
            Phantom::Snowflake => "real situation: snowflake",
            Phantom::ClassicFlaws => "real situation with 3 flaws",
        }
    }

    pub fn objects(self) -> Vec<Object> {
        match self {
            Phantom::ChristmasTree => christmas_tree(),
            Phantom::Snowflake => snowflake(),
            Phantom::ClassicFlaws => classic_flaws(),
        }
    }
}

/// The three flaws of the LabVIEW demo (positions read from its front panel).
pub const DEFAULT_FLAWS: [Circle; 3] = [
    Circle { x: 0.4, y: 0.0, r: 0.23 },
    Circle { x: -0.4, y: 0.5, r: 0.09 },
    Circle { x: -0.3, y: -0.6, r: 0.18 },
];

const FLAW_COLORS: [[u8; 3]; 3] = [[0, 230, 0], [200, 240, 90], [70, 190, 255]];

fn classic_flaws() -> Vec<Object> {
    DEFAULT_FLAWS
        .iter()
        .zip(FLAW_COLORS)
        .map(|(c, color)| Object {
            shape: Shape::Circle(*c),
            density: 1.0,
            color,
        })
        .collect()
}

/// Outline of the three-tier foliage (counter-clockwise, starting at the tip).
/// Sized to fill the body while keeping a margin to the rim (max radius ~0.89).
pub const TREE_FOLIAGE: [(f32, f32); 11] = [
    (0.0, 0.85),
    (-0.34, 0.40),
    (-0.18, 0.40),
    (-0.54, -0.08),
    (-0.30, -0.08),
    (-0.70, -0.55),
    (0.70, -0.55),
    (0.30, -0.08),
    (0.54, -0.08),
    (0.18, 0.40),
    (0.34, 0.40),
];

/// Trunk rectangle below the foliage.
pub const TREE_TRUNK: [(f32, f32); 4] = [(-0.12, -0.55), (-0.12, -0.85), (0.12, -0.85), (0.12, -0.55)];

/// Baubles hanging on the tree: they overlap the foliage, so their pixels
/// add up foliage + bauble density and come out brightest.
pub const TREE_BAUBLES: [Circle; 4] = [
    Circle { x: 0.05, y: 0.52, r: 0.06 },
    Circle { x: -0.18, y: 0.15, r: 0.07 },
    Circle { x: 0.22, y: -0.25, r: 0.07 },
    Circle { x: -0.30, y: -0.42, r: 0.07 },
];

const BAUBLE_COLORS: [[u8; 3]; 4] = [[220, 30, 40], [250, 200, 30], [60, 120, 240], [200, 60, 200]];

fn christmas_tree() -> Vec<Object> {
    let mut objects = vec![
        Object {
            shape: Shape::Polygon(TREE_FOLIAGE.to_vec()),
            density: 1.0,
            color: [30, 140, 50],
        },
        Object {
            shape: Shape::Polygon(TREE_TRUNK.to_vec()),
            density: 1.5,
            color: [120, 70, 30],
        },
    ];
    objects.extend(TREE_BAUBLES.iter().enumerate().map(|(i, c)| Object {
        shape: Shape::Circle(*c),
        density: 2.0,
        color: BAUBLE_COLORS[i % BAUBLE_COLORS.len()],
    }));
    objects
}

/// Snowflake: six straight arms of width `w` and length `len`, as one
/// non-convex polygon (so the arms do not double-count in the centre).
/// Each arm contributes its two tip corners; between neighbouring arms sits
/// the inner corner where their edges meet, at radius `w` (= (w/2) / sin 30 deg).
pub fn snowflake_outline(len: f32, w: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(18);
    for k in 0..6 {
        let a = PI / 2.0 + k as f32 * PI / 3.0;
        let (u, n) = ((a.cos(), a.sin()), (-a.sin(), a.cos()));
        let h = w / 2.0;
        pts.push((len * u.0 - h * n.0, len * u.1 - h * n.1));
        pts.push((len * u.0 + h * n.0, len * u.1 + h * n.1));
        let b = a + PI / 6.0;
        pts.push((w * b.cos(), w * b.sin()));
    }
    pts
}

fn snowflake() -> Vec<Object> {
    vec![Object {
        shape: Shape::Polygon(snowflake_outline(0.8, 0.12)),
        density: 1.0,
        color: [90, 160, 230],
    }]
}

/// Length of the chord that the infinite line through `p1` and `p2` cuts out
/// of `circle` (0 if the line misses it).
///
/// LabVIEW's "Cut Length.vi" solves the line/circle quadratic explicitly
/// (`y = m*x + n`, discriminant `d`, `l = sqrt(d) * sqrt(1 + m^2)`).
/// This is the same quantity written without the slope, so vertical rays need
/// no `+0.00001` fudge: chord = 2 * sqrt(r^2 - dist^2).
pub fn cut_length(circle: &Circle, p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let (dx, dy) = (p2.0 - p1.0, p2.1 - p1.1);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return 0.0;
    }
    // Perpendicular distance from the circle centre to the line.
    let dist = ((circle.x - p1.0) * dy - (circle.y - p1.1) * dx).abs() / len;
    if dist >= circle.r {
        0.0
    } else {
        2.0 * (circle.r * circle.r - dist * dist).sqrt()
    }
}

/// Total length of the infinite line through `p1` and `p2` that lies inside
/// the simple polygon `pts` (works for non-convex polygons too).
///
/// The line is `p1 + t * u` with unit `u`; every edge crossing gives a `t`.
/// Sorted crossings alternate outside -> inside -> outside, so the inside
/// length is the sum of every second interval.
pub fn polygon_cut_length(pts: &[(f32, f32)], p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let (dx, dy) = (p2.0 - p1.0, p2.1 - p1.1);
    let len = dx.hypot(dy);
    if len < 1e-9 || pts.len() < 3 {
        return 0.0;
    }
    let (ux, uy) = (dx / len, dy / len);
    // Signed distance of a point from the line (normal = (-uy, ux)).
    let side = |p: (f32, f32)| (p.0 - p1.0) * -uy + (p.1 - p1.1) * ux;

    // Stack buffer: this runs for every pixel of every take, so no allocation.
    const MAX: usize = 64;
    let mut ts = [0.0_f32; MAX];
    let mut m = 0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let (sa, sb) = (side(a), side(b));
        // Half-open test so a vertex exactly on the line is counted once.
        if (sa > 0.0) != (sb > 0.0) {
            let k = sa / (sa - sb);
            let x = (a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1));
            if m < MAX {
                ts[m] = (x.0 - p1.0) * ux + (x.1 - p1.1) * uy;
                m += 1;
            }
        }
    }
    let ts = &mut ts[..m];
    ts.sort_unstable_by(f32::total_cmp);
    ts.chunks_exact(2).map(|w| w[1] - w[0]).sum()
}

/// Ear-clipping triangulation of a simple polygon (either orientation).
/// Returns vertex index triples; used for drawing non-convex shapes.
pub fn triangulate(pts: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let area2: f32 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let orient = if area2 >= 0.0 { 1.0 } else { -1.0 };
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        ((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)) * orient
    };

    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 0.0 {
                continue; // reflex vertex
            }
            let blocked = idx.iter().any(|&j| {
                j != ia
                    && j != ib
                    && j != ic
                    && cross(a, b, pts[j]) >= 0.0
                    && cross(b, c, pts[j]) >= 0.0
                    && cross(c, a, pts[j]) >= 0.0
            });
            if !blocked {
                out.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break; // degenerate input
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// State of one acquisition: source walks 360 degrees in `takes` steps.
pub struct Tomograph {
    /// Grid resolution (LabVIEW: "number of points", 70).
    pub n: usize,
    /// Number of source positions on the full circle (LabVIEW: "number of takes", 360).
    pub takes: usize,
    /// Index of the next take to acquire; `take == takes` means finished.
    pub take: usize,
    pub phantom: Phantom,
    pub objects: Vec<Object>,
    /// Back-projection of the latest take, `n * n`, row-major, row 0 = top (y = +1).
    pub scan: Vec<f32>,
    /// Sum of all scans so far (unfiltered back-projection), same layout.
    pub result: Vec<f32>,
    /// Filtered back-projection so far (parallel-beam FBP), same layout;
    /// values approximate the object density once the scan is complete.
    /// Contains negative values (ramp-filter undershoot); display clamps them.
    pub result_filtered: Vec<f32>,
    /// Number of detector bins per projection (sinogram width).
    pub detectors: usize,
    /// Sinogram, `detectors * takes`, row-major: row = take (source angle,
    /// 0 at the top), column = position in the fan (-90..+90 degrees around
    /// the ray through the body centre). Rows not acquired yet are 0.
    pub sinogram: Vec<f32>,
    /// Exponent `a` of the filter |f|^a used for `result_filtered`:
    /// 0 = plain sum, 1 = full ramp (FBP). Default `DEFAULT_FILTER_STRENGTH`.
    pub filter_strength: f32,
    /// Convolution kernel for the current strength, offsets 0..detectors.
    kernel: Vec<f32>,
}

/// Gentle default: halfway between the plain sum (0) and full FBP (1).
pub const DEFAULT_FILTER_STRENGTH: f32 = 0.5;

impl Tomograph {
    /// New acquisition of the default phantom (Christmas tree).
    pub fn new(n: usize, takes: usize) -> Self {
        Self::with_phantom(n, takes, Phantom::default())
    }

    pub fn with_phantom(n: usize, takes: usize, phantom: Phantom) -> Self {
        let n = n.max(2);
        let takes = takes.max(1);
        Self {
            n,
            takes,
            detectors: n,
            sinogram: vec![0.0; n * takes],
            take: 0,
            phantom,
            objects: phantom.objects(),
            scan: vec![0.0; n * n],
            result: vec![0.0; n * n],
            result_filtered: vec![0.0; n * n],
            filter_strength: DEFAULT_FILTER_STRENGTH,
            kernel: filter_kernel(n, 2.0 / n as f32, DEFAULT_FILTER_STRENGTH),
        }
    }

    /// Change the filter exponent (clamped to 0..=1); restarts the scan.
    pub fn set_filter_strength(&mut self, a: f32) {
        self.filter_strength = a.clamp(0.0, 1.0);
        self.kernel = filter_kernel(self.detectors, 2.0 / self.detectors as f32, self.filter_strength);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.take = 0;
        self.scan.fill(0.0);
        self.result.fill(0.0);
        self.result_filtered.fill(0.0);
        self.sinogram.fill(0.0);
    }

    pub fn finished(&self) -> bool {
        self.take >= self.takes
    }

    /// Source angle in radians for take `i`.
    pub fn angle(&self, i: usize) -> f32 {
        i as f32 * TAU / self.takes as f32
    }

    /// Source position on the unit circle for take `i`.
    pub fn source(&self, i: usize) -> (f32, f32) {
        let a = self.angle(i);
        (a.cos(), a.sin())
    }

    /// Source position to display: the take that produced the current scan.
    pub fn current_source(&self) -> (f32, f32) {
        self.source(self.take.saturating_sub(1))
    }

    /// World coordinates of the centre of pixel (`col`, `row`).
    pub fn pixel_center(&self, col: usize, row: usize) -> (f32, f32) {
        let step = 2.0 / self.n as f32;
        (
            -1.0 + (col as f32 + 0.5) * step,
            1.0 - (row as f32 + 0.5) * step,
        )
    }

    /// Total attenuation along the line through `p1` and `p2`.
    fn attenuation(&self, p1: (f32, f32), p2: (f32, f32)) -> f32 {
        self.objects.iter().map(|o| o.attenuation(p1, p2)).sum()
    }

    /// Acquire one take: compute its scan and add it to both results.
    /// Returns `false` (and does nothing) once the full circle is done.
    pub fn step(&mut self) -> bool {
        if self.finished() {
            return false;
        }
        let beta = self.angle(self.take);
        let src = self.source(self.take);
        let towards_centre = beta + PI;
        let dets = self.detectors;

        // Projection of this take = one sinogram row: what a detector on the
        // far side would measure along each ray of the fan.
        let row = self.take * dets;
        for d in 0..dets {
            let a = towards_centre + fan_angle(d, dets);
            let p = (src.0 + a.cos(), src.1 + a.sin());
            self.sinogram[row + d] = self.attenuation(src, p);
        }

        // Parallel-beam projection at the same angle for the filtered
        // reconstruction: rays along -src, detector `axis` perpendicular,
        // detector coordinate s in [-1, 1].
        let (u, axis) = ((-src.0, -src.1), (-src.1, src.0));
        let ds = 2.0 / dets as f32;
        let parallel: Vec<f32> = (0..dets)
            .map(|d| {
                let sd = -1.0 + (d as f32 + 0.5) * ds;
                let a = (sd * axis.0, sd * axis.1);
                self.attenuation(a, (a.0 + u.0, a.1 + u.1))
            })
            .collect();
        let filtered = convolve(&parallel, &self.kernel);
        // full 360 deg scan sees every line twice -> half weight
        let weight = 0.5 * TAU / self.takes as f32;

        for r in 0..self.n {
            for col in 0..self.n {
                let p = self.pixel_center(col, r);
                let idx = r * self.n + col;
                // "inside of circle?" - only pixels inside the body are reconstructed.
                if p.0 * p.0 + p.1 * p.1 >= 1.0 {
                    self.scan[idx] = 0.0;
                    continue;
                }
                // "add all flaw lengths" (weighted by density)
                let v = self.attenuation(src, p);
                self.scan[idx] = v;
                self.result[idx] += v;

                // FBP: look up the filtered projection at this pixel's
                // detector coordinate (linear interpolation).
                let sp = p.0 * axis.0 + p.1 * axis.1;
                let pos = (sp + 1.0) / ds - 0.5;
                let i0 = pos.floor();
                let t = pos - i0;
                let at = |i: f32| {
                    if i < 0.0 || i >= dets as f32 { 0.0 } else { filtered[i as usize] }
                };
                let q = at(i0) * (1.0 - t) + at(i0 + 1.0) * t;
                self.result_filtered[idx] += q * weight;
            }
        }

        self.take += 1;
        true
    }
}

/// Fan angle of detector bin `d` of `dets`: -90..+90 deg around the central ray.
fn fan_angle(d: usize, dets: usize) -> f32 {
    ((d as f32 + 0.5) / dets as f32 - 0.5) * PI
}

/// Kernel (offsets 0..n, symmetric) of the filter H(f) = |f|^a * hann(f)
/// for `n` detector bins spaced `ds`, built by an inverse DFT over 2n points
/// (zero-padded, so the linear convolution has no wrap-around).
///
/// `a = 1` is the ramp filter of FBP (Ram-Lak; values = density),
/// `a = 0` reduces to a smoothing of the plain sum; values in between give a
/// partial de-blur. The Hann window rolls off the highest frequencies to
/// suppress ringing and pixel noise.
pub fn filter_kernel(n: usize, ds: f32, a: f32) -> Vec<f32> {
    let m = 2 * n;
    let f_max = 1.0 / (2.0 * ds);
    let h: Vec<f64> = (0..m)
        .map(|k| {
            let f = k.min(m - k) as f64 / (m as f64 * ds as f64);
            let hann = 0.5 * (1.0 + (std::f64::consts::PI * f / f_max as f64).cos());
            // |f|^a scaled so that a = 1 keeps FBP's absolute scale
            let mag = if f == 0.0 { if a == 0.0 { 1.0 } else { 0.0 } } else { f.powf(a as f64) };
            mag * hann
        })
        .collect();
    (0..n)
        .map(|k| {
            let sum: f64 = h
                .iter()
                .enumerate()
                .map(|(j, &hj)| hj * (std::f64::consts::TAU * (j * k) as f64 / m as f64).cos())
                .sum();
            (sum / m as f64) as f32
        })
        .collect()
}

/// Convolve projection `p` with the symmetric `kernel` (offsets 0..p.len()).
pub fn convolve(p: &[f32], kernel: &[f32]) -> Vec<f32> {
    (0..p.len())
        .map(|i| {
            p.iter()
                .enumerate()
                .map(|(j, &pj)| pj * kernel[i.abs_diff(j)])
                .sum()
        })
        .collect()
}

/// Black -> blue -> white colour ramp (like the LabVIEW intensity graphs), `t` in 0..=1.
pub fn colormap(t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let (rg, b) = if t < 0.5 {
        (0.0, t * 2.0)
    } else {
        (t * 2.0 - 1.0, 1.0)
    };
    let c = (rg * 255.0) as u8;
    [c, c, (b * 255.0) as u8]
}

/// Convert a scalar image to RGB bytes, normalised to its own maximum.
pub fn to_rgb(data: &[f32]) -> Vec<u8> {
    let max = data.iter().copied().fold(0.0_f32, f32::max);
    let scale = if max > 0.0 { 1.0 / max } else { 0.0 };
    data.iter().flat_map(|&v| colormap(v * scale)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value_at(t: &Tomograph, x: f32, y: f32) -> f32 {
        let col = ((x + 1.0) / 2.0 * t.n as f32) as usize;
        let row = ((1.0 - y) / 2.0 * t.n as f32) as usize;
        t.result[row * t.n + col]
    }

    fn all_points(objects: &[Object]) -> Vec<(f32, f32, f32)> {
        objects
            .iter()
            .flat_map(|o| match &o.shape {
                Shape::Circle(c) => vec![(c.x, c.y, c.r)],
                Shape::Polygon(p) => p.iter().map(|&(x, y)| (x, y, 0.0)).collect(),
            })
            .collect()
    }

    #[test]
    fn chord_through_centre_is_diameter() {
        let c = Circle { x: 0.2, y: -0.1, r: 0.3 };
        // horizontal, vertical and diagonal lines through the centre
        for d in [(1.0, 0.0), (0.0, 1.0), (0.7, 0.7)] {
            let l = cut_length(&c, (c.x - d.0, c.y - d.1), (c.x + d.0, c.y + d.1));
            assert!((l - 0.6).abs() < 1e-5, "{l}");
        }
        // a line that misses
        assert_eq!(cut_length(&c, (-1.0, 0.9), (1.0, 0.9)), 0.0);
    }

    #[test]
    fn polygon_chords() {
        let square = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let l = polygon_cut_length(&square, (-1.0, 0.1), (1.0, 0.1));
        assert!((l - 1.0).abs() < 1e-5, "{l}");
        let l = polygon_cut_length(&square, (-1.0, -1.0), (1.0, 1.0));
        assert!((l - 2f32.sqrt()).abs() < 1e-5, "{l}");
        assert_eq!(polygon_cut_length(&square, (-1.0, 0.9), (1.0, 0.9)), 0.0);
        // non-convex: horizontal line through the foliage at y = 0 crosses the
        // middle tier only, whose half-width there is 0.18 + 0.36 * 0.40/0.48
        let l = polygon_cut_length(&TREE_FOLIAGE, (-1.0, 0.0), (1.0, 0.0));
        let expected = 2.0 * (0.18 + 0.36 * 0.40 / 0.48);
        assert!((l - expected).abs() < 1e-4, "{l} vs {expected}");
        // vertical line through the side branches crosses two separate tiers
        let l = polygon_cut_length(&TREE_FOLIAGE, (0.45, 1.0), (0.45, -1.0));
        assert!(l > 0.0);
    }

    #[test]
    fn triangulation_covers_area() {
        let area = |p: &[(f32, f32)]| {
            (0..p.len())
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum::<f32>()
                .abs()
                / 2.0
        };
        let l_shape = vec![(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
        for poly in [TREE_FOLIAGE.to_vec(), l_shape, snowflake_outline(0.8, 0.12)] {
            let tris = triangulate(&poly);
            assert_eq!(tris.len(), poly.len() - 2);
            let sum: f32 = tris
                .iter()
                .map(|t| area(&[poly[t[0]], poly[t[1]], poly[t[2]]]))
                .sum();
            assert!((sum - area(&poly)).abs() < 1e-4, "{sum} vs {}", area(&poly));
        }
    }

    #[test]
    fn phantoms_fit_inside_body() {
        for ph in Phantom::ALL {
            for (x, y, r) in all_points(&ph.objects()) {
                assert!(x.hypot(y) + r < 0.92, "{ph:?}: ({x}, {y}, {r}) too close to the rim");
            }
        }
    }

    #[test]
    fn tree_has_four_baubles_inside_foliage() {
        assert_eq!(TREE_BAUBLES.len(), 4);
        for b in TREE_BAUBLES {
            // horizontal chord through the bauble centre covers the whole bauble
            let l = polygon_cut_length(&TREE_FOLIAGE, (-1.0, b.y), (1.0, b.y));
            assert!(l > 0.0 && b.x.abs() + b.r < l / 2.0, "{b:?}");
        }
    }

    #[test]
    fn snowflake_geometry() {
        let pts = snowflake_outline(0.8, 0.12);
        assert_eq!(pts.len(), 18);
        // a line along an arm axis (vertical, through the centre) covers two
        // opposite arms: 2 * 0.8 tip to tip
        let l = polygon_cut_length(&pts, (0.0, -1.0), (0.0, 1.0));
        assert!((l - 1.6).abs() < 1e-4, "{l}");
        // across one arm, perpendicular: exactly the arm width
        let l = polygon_cut_length(&pts, (-1.0, 0.5), (1.0, 0.5));
        assert!((l - 0.12).abs() < 1e-4, "{l}");
    }

    fn value_in(img: &[f32], n: usize, x: f32, y: f32) -> f32 {
        let col = ((x + 1.0) / 2.0 * n as f32) as usize;
        let row = ((1.0 - y) / 2.0 * n as f32) as usize;
        img[row * n + col]
    }

    #[test]
    fn full_ramp_is_sharper_and_quantitative() {
        let mut t = Tomograph::with_phantom(96, 360, Phantom::ClassicFlaws);
        t.set_filter_strength(1.0);
        while t.step() {}
        let n = t.n;
        let max = |v: &[f32]| v.iter().copied().fold(0.0_f32, f32::max);
        let (mu, mf) = (max(&t.result), max(&t.result_filtered));
        // background relative to peak: much lower when filtered
        let bu = value_in(&t.result, n, 0.5, -0.6) / mu;
        let bf = value_in(&t.result_filtered, n, 0.5, -0.6) / mf;
        assert!(bf < bu * 0.5, "filtered bg {bf} vs unfiltered {bu}");
        // all flaws have density 1: filtered centre values nearly equal
        // (unfiltered strongly favours the big flaw)
        let vals: Vec<f32> = DEFAULT_FLAWS
            .iter()
            .map(|f| value_in(&t.result_filtered, n, f.x, f.y))
            .collect();
        let (lo, hi) = (vals.iter().copied().fold(f32::MAX, f32::min), max(&vals));
        assert!(lo > 0.7 * hi, "{vals:?}");
        // values approximate the true density: 1 inside, ~0 outside
        for v in &vals {
            assert!((v - 1.0).abs() < 0.25, "{vals:?}");
        }
        let bg = value_in(&t.result_filtered, n, 0.5, -0.6);
        assert!(bg.abs() < 0.15, "bg {bg}");
    }

    #[test]
    fn gentle_filter_is_between_sum_and_full_ramp() {
        let bg_ratio = |a: f32| {
            let mut t = Tomograph::with_phantom(96, 360, Phantom::ClassicFlaws);
            t.set_filter_strength(a);
            while t.step() {}
            let img = if a == 0.0 { &t.result } else { &t.result_filtered };
            let max = img.iter().copied().fold(0.0_f32, f32::max);
            value_in(img, t.n, 0.5, -0.6) / max
        };
        let (none, gentle, full) = (bg_ratio(0.0), bg_ratio(DEFAULT_FILTER_STRENGTH), bg_ratio(1.0));
        assert!(full < gentle && gentle < none, "{full} < {gentle} < {none}");
    }

    #[test]
    fn default_phantom_is_christmas_tree() {
        assert_eq!(Phantom::default(), Phantom::ChristmasTree);
        assert_eq!(Tomograph::new(16, 4).phantom, Phantom::ChristmasTree);
    }

    #[test]
    fn classic_reconstruction_is_brightest_at_flaws() {
        let mut t = Tomograph::with_phantom(70, 360, Phantom::ClassicFlaws);
        while t.step() {}
        assert!(t.finished());

        let background = value_at(&t, 0.5, -0.6); // empty spot inside the body
        for f in DEFAULT_FLAWS {
            assert!(
                value_at(&t, f.x, f.y) > background,
                "flaw at ({}, {}) not brighter than background",
                f.x,
                f.y
            );
        }
        // every take sees the big central flaw, so every sinogram row is non-empty,
        // and its peak equals that flaw's diameter (ray through its centre)
        for row in t.sinogram.chunks(t.detectors) {
            let peak = row.iter().copied().fold(0.0_f32, f32::max);
            assert!(peak > 0.4 && peak <= 0.4601 + 0.36, "{peak}");
        }
        // nothing is reconstructed outside the body
        assert_eq!(value_at(&t, -0.95, 0.95), 0.0);
    }

    #[test]
    fn tree_reconstruction() {
        let mut t = Tomograph::new(70, 180);
        while t.step() {}
        let background = value_at(&t, 0.65, 0.5); // empty corner inside the body
        assert!(value_at(&t, 0.0, -0.3) > background, "foliage");
        assert!(value_at(&t, 0.0, -0.75) > background, "trunk");
        assert!(value_at(&t, 0.0, 0.75) > background, "tip");
        // a bauble (foliage + bauble density) beats plain foliage next to it
        let b = TREE_BAUBLES[3];
        assert!(value_at(&t, b.x, b.y) > value_at(&t, b.x + 0.15, b.y));
        // every projection crosses the tree
        assert!(t.sinogram.chunks(t.detectors).all(|r| r.iter().any(|&v| v > 0.0)));
        assert_eq!(value_at(&t, -0.95, 0.95), 0.0);
    }

    #[test]
    fn shadow_edges_bracket_object() {
        let src = (1.0, 0.0);
        for o in Phantom::ChristmasTree.objects() {
            let (lo, hi) = o.shadow_edges(src).expect("source outside");
            assert!(lo < hi);
            // a ray through the middle of the shadow hits the object... at least
            // for convex shapes; rays just outside the edges must miss it
            let eps = 1e-3;
            for a in [lo - eps, hi + eps] {
                let p = (src.0 + a.cos(), src.1 + a.sin());
                assert!(o.attenuation(src, p) < 1e-3, "{:?}", o.color);
            }
        }
    }
}
