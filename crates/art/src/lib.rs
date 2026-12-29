//! Murals for articles that have no picture of their own.
//!
//! Each one is drawn from the article's number alone, so it never changes, and
//! only in strokes and fills of `currentColor`, so it takes the colours of the
//! room it hangs in. They return SVG markup without any text or script.

use std::f64::consts::PI;
use std::fmt::Write;

const W: f64 = 1200.0;
const H: f64 = 1200.0;

/// A small, fast, well-mixed generator (SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0.0..1.0`.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
}

/// The mural of article number `seed`.
pub fn mural(seed: u64) -> String {
    let mut dice = Dice(seed.wrapping_mul(0x5851_F42D_4C95_7F2D));
    let body = match seed % 6 {
        0 => whirl(&mut dice),
        1 => arcs(&mut dice),
        2 => cubes(&mut dice),
        3 => moire(&mut dice),
        4 => hilbert(&mut dice),
        _ => arches(&mut dice),
    };
    format!(
        "<svg class=\"mural-art\" viewBox=\"0 0 {W} {H}\" preserveAspectRatio=\"xMidYMid slice\" \
         fill=\"none\" stroke=\"currentColor\" aria-hidden=\"true\" focusable=\"false\">{body}</svg>"
    )
}

/// Pursuit polygons: every figure stands on the sides of the one around it.
fn whirl(dice: &mut Dice) -> String {
    let cells = 3;
    let size = W / f64::from(cells);
    let step = 0.055 + dice.unit() * 0.05;
    let mut path = String::new();
    for row in 0..cells {
        for col in 0..cells {
            let (x, y) = (f64::from(col) * size, f64::from(row) * size);
            let mut p = [(x, y), (x + size, y), (x + size, y + size), (x, y + size)];
            let clockwise = (row + col) % 2 == 0;
            for _ in 0..26 {
                polygon(&mut path, &p);
                let q = p;
                for i in 0..4 {
                    let to = if clockwise {
                        q[(i + 1) % 4]
                    } else {
                        q[(i + 3) % 4]
                    };
                    p[i] = lerp(q[i], to, step);
                }
            }
        }
    }
    format!("<path stroke-width=\"1.6\" d=\"{path}\"/>")
}

/// Truchet tiles with several lanes: one tile, two rotations, endless rivers.
fn arcs(dice: &mut Dice) -> String {
    let cells = 6;
    let size = W / f64::from(cells);
    let lanes = 5;
    let mut path = String::new();
    for row in 0..cells {
        for col in 0..cells {
            let (x, y) = (f64::from(col) * size, f64::from(row) * size);
            let turned = dice.below(2) == 0;
            for lane in 1..=lanes {
                let r = size * f64::from(lane) / f64::from(lanes + 1);
                if turned {
                    arc(&mut path, (x + r, y), (x, y + r), r, 1);
                    arc(
                        &mut path,
                        (x + size - r, y + size),
                        (x + size, y + size - r),
                        r,
                        1,
                    );
                } else {
                    arc(&mut path, (x + size - r, y), (x + size, y + r), r, 0);
                    arc(&mut path, (x + r, y + size), (x, y + size - r), r, 0);
                }
            }
        }
    }
    format!("<path stroke-width=\"5\" d=\"{path}\"/>")
}

/// The rhombille tiling: cubes that point out or in, depending on the reader.
fn cubes(dice: &mut Dice) -> String {
    let r = 100.0 + dice.unit() * 25.0;
    let half = r * (PI / 6.0).cos();
    let mut faces = [String::new(), String::new(), String::new()];
    let mut inner = String::new();
    let rows = (H / (1.5 * r)) as i32 + 2;
    let cols = (W / (2.0 * half)) as i32 + 2;
    for row in 0..rows {
        for col in 0..cols {
            let shift = if row % 2 == 0 { 0.0 } else { half };
            let c = (
                f64::from(col) * 2.0 * half + shift,
                f64::from(row) * 1.5 * r,
            );
            let v = |k: i32, scale: f64| {
                let a = PI / 6.0 + f64::from(k) * PI / 3.0;
                (c.0 + scale * r * a.cos(), c.1 + scale * r * a.sin())
            };
            for (f, face) in faces.iter_mut().enumerate() {
                let k = f as i32 * 2;
                polygon(face, &[c, v(k + 5, 1.0), v(k, 1.0), v(k + 1, 1.0)]);
            }
            if dice.below(4) == 0 {
                for k in 0..3 {
                    polygon(
                        &mut inner,
                        &[c, v(2 * k, 0.5), v(2 * k + 1, 0.5), v(2 * k + 2, 0.5)],
                    );
                }
            }
        }
    }
    format!(
        "<g stroke-width=\"2\" fill=\"currentColor\"><path fill-opacity=\".1\" d=\"{}\"/>\
         <path fill-opacity=\".34\" d=\"{}\"/><path fill-opacity=\".72\" d=\"{}\"/>\
         <path fill-opacity=\".12\" d=\"{inner}\"/></g>",
        faces[0], faces[1], faces[2]
    )
}

/// Two sets of rings that interfere.
fn moire(dice: &mut Dice) -> String {
    let angle = dice.unit() * 2.0 * PI;
    let gap = 90.0 + dice.unit() * 120.0;
    let mut out = String::from("<g stroke-width=\"5.5\">");
    for (cx, cy) in [
        (W / 2.0 - gap * angle.cos(), H / 2.0 - gap * angle.sin()),
        (W / 2.0 + gap * angle.cos(), H / 2.0 + gap * angle.sin()),
    ] {
        for i in 1..64 {
            let _ = write!(
                out,
                "<circle cx=\"{cx:.0}\" cy=\"{cy:.0}\" r=\"{}\"/>",
                i * 16
            );
        }
    }
    out + "</g>"
}

/// One line that visits every point.
fn hilbert(dice: &mut Dice) -> String {
    let order = 5;
    let n = 1usize << order;
    let cell = W / n as f64;
    let mut path = String::new();
    for i in 0..n * n {
        let (x, y) = hilbert_point(n, i);
        let (px, py) = ((x as f64 + 0.5) * cell, (y as f64 + 0.5) * cell);
        let _ = write!(path, "{}{px:.0} {py:.0}", if i == 0 { "M" } else { "L" });
    }
    let turn = dice.below(4) * 90;
    let thick = 9.0 + dice.unit() * 9.0;
    format!(
        "<path transform=\"rotate({turn} {0} {0})\" stroke-width=\"{thick:.1}\" \
         stroke-linejoin=\"round\" d=\"{path}\"/>",
        W / 2.0
    )
}

fn hilbert_point(n: usize, mut i: usize) -> (usize, usize) {
    let (mut x, mut y) = (0, 0);
    let mut s = 1;
    while s < n {
        let rx = 1 & (i / 2);
        let ry = 1 & (i ^ rx);
        if ry == 0 {
            if rx == 1 {
                (x, y) = (s - 1 - x, s - 1 - y);
            }
            (x, y) = (y, x);
        }
        x += s * rx;
        y += s * ry;
        i /= 4;
        s *= 2;
    }
    (x, y)
}

/// An arcade seen through an arcade seen through an arcade.
fn arches(dice: &mut Dice) -> String {
    let mut path = String::new();
    let cols = 3 + dice.below(2);
    let width = W / cols as f64;
    let rows = 2;
    let height = H / f64::from(rows);
    for row in 0..rows {
        for col in 0..cols {
            let cx = (col as f64 + 0.5) * width;
            let base = f64::from(row + 1) * height;
            let lean = (dice.unit() - 0.5) * 0.7;
            for k in 0..13 {
                let s = 0.94 * 0.84f64.powi(k);
                let r = width / 2.0 * s;
                let x = cx + lean * width * (1.0 - s) * 0.5;
                let foot = base - (1.0 - s) * height * 0.32;
                let spring = foot - (height * s - r).max(0.0) * 0.94;
                let _ = write!(
                    path,
                    "M{:.1} {foot:.1}V{spring:.1}A{r:.1} {r:.1} 0 0 1 {:.1} {spring:.1}V{foot:.1}Z",
                    x - r,
                    x + r
                );
            }
        }
    }
    format!("<path stroke-width=\"3\" d=\"{path}\"/>")
}

fn lerp(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn polygon(path: &mut String, points: &[(f64, f64)]) {
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(path, "{}{x:.0} {y:.0}", if i == 0 { "M" } else { "L" });
    }
    path.push('Z');
}

fn arc(path: &mut String, from: (f64, f64), to: (f64, f64), r: f64, sweep: u8) {
    let _ = write!(
        path,
        "M{:.0} {:.0}A{r:.0} {r:.0} 0 0 {sweep} {:.0} {:.0}",
        from.0, from.1, to.0, to.1
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn murals_are_stable_and_small() {
        for seed in 0..24 {
            let svg = mural(seed);
            assert_eq!(svg, mural(seed));
            assert!(svg.len() < 48_000, "seed {seed}: {} bytes", svg.len());
            assert!(!svg.contains("NaN"));
        }
    }

    #[test]
    fn the_curve_visits_every_cell_once_and_never_jumps() {
        let n = 16;
        let points: Vec<_> = (0..n * n).map(|i| hilbert_point(n, i)).collect();
        assert_eq!(
            points
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            n * n
        );
        for pair in points.windows(2) {
            let ((a, b), (c, d)) = (pair[0], pair[1]);
            assert_eq!(a.abs_diff(c) + b.abs_diff(d), 1);
        }
    }
}
