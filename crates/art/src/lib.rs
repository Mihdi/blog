//! Murals for articles that have no picture of their own.
//!
//! Each one is drawn from the article's number alone, so it never changes, and
//! only in strokes and fills of `currentColor`, so it takes the colours of the
//! room it hangs in. They return SVG markup without any text or script.
//!
//! Something lives in every mural. What moves has a class (`tide`, `flip`,
//! `drift`, `glow`, or `critter` for the inhabitants) and the style sheet of
//! the site moves it; without one, the inhabitants are simply not at home.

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
    // One path for each depth, so that a wave can fall into all of them.
    let mut depths = vec![String::new(); 26];
    for row in 0..cells {
        for col in 0..cells {
            let (x, y) = (f64::from(col) * size, f64::from(row) * size);
            let mut p = [(x, y), (x + size, y), (x + size, y + size), (x, y + size)];
            let clockwise = (row + col) % 2 == 0;
            for path in &mut depths {
                polygon(path, &p);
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
    let mut out = String::from("<g stroke-width=\"1.6\">");
    for (i, path) in depths.iter().enumerate() {
        let _ = write!(out, "<path class=\"tide\" style=\"--i:{i}\" d=\"{path}\"/>");
    }
    out + "</g>" + &inhabitants("M-60 798H1260", 150.0, 1, SNAIL)
}

/// Truchet tiles with several lanes: one tile, two rotations, endless rivers.
fn arcs(dice: &mut Dice) -> String {
    let cells = 6;
    let size = W / f64::from(cells);
    let lanes = 5;
    let mut path = String::new();
    let mut tiles = Vec::new();
    for row in 0..cells {
        for col in 0..cells {
            let (x, y) = (f64::from(col) * size, f64::from(row) * size);
            let turned = dice.below(2) == 0;
            tiles.push(turned);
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
    let (river, bends) = longest_river(&tiles, cells as usize, size);
    format!(
        "<path stroke-width=\"5\" d=\"{path}\"/>{}",
        inhabitants(&river, bends as f64 * 2.6, 2, FISH)
    )
}

/// Follows the middle lane from every edge of the floor and keeps the longest
/// way through, with the number of tiles it crosses.
fn longest_river(tiles: &[bool], n: usize, size: f64) -> (String, usize) {
    // Sides of a tile: 0 top, 1 right, 2 bottom, 3 left.
    const STEP: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let middle = |x: i32, y: i32, side: usize| {
        let (dx, dy) = STEP[side];
        (
            (f64::from(x) + 0.5 + f64::from(dx) * 0.5) * size,
            (f64::from(y) + 0.5 + f64::from(dy) * 0.5) * size,
        )
    };
    let end = n as i32;
    let mut best = (String::new(), 0);
    for start in 0..4 * n {
        let k = (start % n) as i32;
        let (mut x, mut y, mut side) = match start / n {
            0 => (k, 0, 0),
            1 => (end - 1, k, 1),
            2 => (k, end - 1, 2),
            _ => (0, k, 3),
        };
        let from = middle(x, y, side);
        let mut river = format!("M{:.0} {:.0}", from.0, from.1);
        let mut bends = 0;
        while (0..end).contains(&x) && (0..end).contains(&y) {
            let turned = tiles[y as usize * n + x as usize];
            let out = if turned { 3 - side } else { side ^ 1 };
            // Turning to the right on the way through is clockwise.
            let sweep = u8::from((side + 3) % 4 == out);
            let to = middle(x, y, out);
            let r = size / 2.0;
            let _ = write!(river, "A{r:.0} {r:.0} 0 0 {sweep} {:.0} {:.0}", to.0, to.1);
            (x, y) = (x + STEP[out].0, y + STEP[out].1);
            side = (out + 2) % 4;
            bends += 1;
        }
        if bends > best.1 {
            best = (river, bends);
        }
    }
    best
}

const FISH: &str = "<path class=\"tail\" d=\"M-16 0L-44-16L-36 0L-44 16Z\"/>\
    <path d=\"M36 0C20-20-8-16-24 0C-8 16 20 20 36 0Z\"/>\
    <circle class=\"eye\" cx=\"22\" cy=\"-3\" r=\"3\"/>";

const ANT: &str = "<g class=\"legs\" stroke-width=\"2.5\"><path d=\"M-3-3L-12-14M1-3L1-15M5-3L14-14\"/>\
    <path d=\"M-3 3L-12 14M1 3L1 15M5 3L14 14\"/></g>\
    <path d=\"M-20 0a9 7 0 1 0 18 0a9 7 0 1 0-18 0M-4 0a5 4 0 1 0 10 0a5 4 0 1 0-10 0M6 0a7 6 0 1 0 14 0a7 6 0 1 0-14 0\"/>";

const BEETLE: &str = "<g class=\"legs\" stroke-width=\"3\"><path d=\"M-10-10L-18-24M0-12L2-27M10-9L20-22\"/>\
    <path d=\"M-10 10L-18 24M0 12L2 27M10 9L20 22\"/></g>\
    <path d=\"M14-9a10 9 0 0 1 0 18z\"/><path d=\"M14 0A19 15 0 1 1 14-1zM14 0H-23\"/>";

const SNAIL: &str = "<path d=\"M-44 0C-30-12 10-8 24-12C30-22 32-30 40-30C50-28 46 0 34 0z\"/>\
    <path d=\"M38-28L36-44M44-28L50-42\" fill=\"none\" class=\"horns\"/>\
    <circle cx=\"-6\" cy=\"-28\" r=\"22\"/>\
    <path class=\"shell\" fill=\"none\" d=\"M-6-28a5 5 0 0 1 10 0a10 10 0 0 1-20 0a14 14 0 0 1 28 0\"/>";

/// A few of the same kind, one after the other on one way.
fn inhabitants(way: &str, seconds: f64, count: usize, body: &str) -> String {
    let mut out = format!("<g class=\"life\" style=\"--way:path('{way}');--time:{seconds:.0}s\">");
    for i in 0..count {
        let late = seconds * i as f64 / count as f64 + 2.0;
        let _ = write!(
            out,
            "<g class=\"critter\" style=\"animation-delay:-{late:.0}s\">{body}</g>"
        );
    }
    out + "</g>"
}

/// The rhombille tiling: cubes that point out or in, depending on the reader.
fn cubes(dice: &mut Dice) -> String {
    let r = 100.0 + dice.unit() * 25.0;
    let half = r * (PI / 6.0).cos();
    let mut faces = [String::new(), String::new(), String::new()];
    let mut inner = String::new();
    let mut flips = String::new();
    let mut flipped = 0;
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
            if (row * 7 + col * 3) % 8 == 4 {
                // The same cube, seen from the inside.
                let _ = write!(
                    flips,
                    "<g class=\"flip\" style=\"--i:{flipped}\"><path class=\"back\" d=\""
                );
                flipped += 1;
                polygon(
                    &mut flips,
                    &std::array::from_fn::<_, 6, _>(|k| v(k as i32, 1.0)),
                );
                flips.push_str("\"/>");
                for (f, shade) in [".72", ".1", ".34"].iter().enumerate() {
                    let k = f as i32 * 2;
                    let _ = write!(flips, "<path fill-opacity=\"{shade}\" d=\"");
                    polygon(&mut flips, &[c, v(k, 1.0), v(k + 1, 1.0), v(k + 2, 1.0)]);
                    flips.push_str("\"/>");
                }
                flips.push_str("</g>");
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
    // Along the edges of two rows of cubes.
    let mut way = format!("M{:.0} {:.0}", -2.0 * half, 2.0 * r);
    for i in -1..2 * cols {
        let _ = write!(
            way,
            "L{:.0} {:.0}",
            f64::from(i) * half,
            if i % 2 == 0 { 2.0 * r } else { 2.5 * r }
        );
    }
    let beetles = inhabitants(&way, 44.0, 2, BEETLE);
    format!(
        "<g stroke-width=\"2\" fill=\"currentColor\"><path fill-opacity=\".1\" d=\"{}\"/>\
         <path fill-opacity=\".34\" d=\"{}\"/><path fill-opacity=\".72\" d=\"{}\"/>\
         <path fill-opacity=\".12\" d=\"{inner}\"/>{flips}</g>{beetles}",
        faces[0], faces[1], faces[2]
    )
}

/// Two sets of rings that interfere.
fn moire(dice: &mut Dice) -> String {
    let angle = dice.unit() * 2.0 * PI;
    let gap = 90.0 + dice.unit() * 120.0;
    let mut out = String::from("<g stroke-width=\"5.5\">");
    for (class, (cx, cy)) in [
        (
            "",
            (W / 2.0 - gap * angle.cos(), H / 2.0 - gap * angle.sin()),
        ),
        (
            "drift",
            (W / 2.0 + gap * angle.cos(), H / 2.0 + gap * angle.sin()),
        ),
    ] {
        let _ = write!(out, "<g class=\"{class}\">");
        for i in 1..64 {
            let _ = write!(
                out,
                "<circle cx=\"{cx:.0}\" cy=\"{cy:.0}\" r=\"{}\"/>",
                i * 16
            );
        }
        out.push_str("</g>");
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
        "<g transform=\"rotate({turn} {0} {0})\"><path stroke-width=\"{thick:.1}\" \
         stroke-linejoin=\"round\" d=\"{path}\"/></g>\
         <g class=\"life\" transform=\"rotate({turn} {0} {0})\">{1}</g>",
        W / 2.0,
        inhabitants(&path, 640.0, 14, ANT)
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
    let mut glows = String::new();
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
                let arch = format!(
                    "M{:.1} {foot:.1}V{spring:.1}A{r:.1} {r:.1} 0 0 1 {:.1} {spring:.1}V{foot:.1}Z",
                    x - r,
                    x + r
                );
                path.push_str(&arch);
                if k == 12 {
                    let i = row * cols as i32 + col as i32;
                    let _ = write!(
                        glows,
                        "<path class=\"glow\" style=\"--i:{i}\" d=\"{arch}\"/>"
                    );
                }
            }
        }
    }
    // The watchman does his round on the lower floor.
    format!(
        "<path stroke-width=\"3\" d=\"{path}\"/>{glows}{}",
        "<g class=\"critter mouse\"><path class=\"tail\" fill=\"none\" stroke-width=\"4\" d=\"M-28-8C-48 0-54-22-74-12\"/>\
         <g class=\"legs\" stroke-width=\"5\"><path d=\"M-16-6V2M12-6V2\"/><path d=\"M-8-6V2M20-6V2\"/></g>\
         <path d=\"M-32-4C-34-34 0-38 14-28C26-28 38-14 42-8C38-3 10-2-32-4z\"/><circle cx=\"14\" cy=\"-29\" r=\"8\"/>\
         <circle class=\"eye\" cx=\"28\" cy=\"-15\" r=\"2.6\"/></g>\
         <g class=\"critter watchman\"><g class=\"step\">\
         <path class=\"leg\" d=\"M-6-42h12l1 42h-12z\"/><path class=\"leg\" d=\"M-6-42h12l1 42h-12z\"/></g>\
         <path d=\"M-9-112h18l13 76h-44z\"/><circle cy=\"-126\" r=\"13\"/>\
         <path d=\"M-20-134h40l-9-5l-2-15h-18l-2 15z\"/>\
         <g class=\"lantern\"><path d=\"M4-96L34-82V-70\" fill=\"none\" stroke-width=\"5\"/>\
         <path class=\"light\" d=\"M26-70h16l3 22h-22z\"/></g></g>"
    )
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
    fn a_river_runs_from_edge_to_edge() {
        let mut dice = Dice(7);
        let tiles: Vec<_> = (0..36).map(|_| dice.below(2) == 0).collect();
        let (river, bends) = longest_river(&tiles, 6, 200.0);
        assert!(bends >= 6, "{river}");
        let numbers: Vec<f64> = river
            .split(['M', 'A', ' '])
            .filter_map(|n| n.parse().ok())
            .collect();
        for end in [&numbers[..2], &numbers[numbers.len() - 2..]] {
            assert!(end.iter().any(|v| *v == 0.0 || *v == 1200.0), "{river}");
        }
    }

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
