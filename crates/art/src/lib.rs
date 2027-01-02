//! Murals for articles that have no picture of their own.
//!
//! They are the diagrams an arcanist would pin to the wall, and each of them is
//! right: the star chart is a real astrolabe, the seals trace real magic
//! squares, and the crystal really never repeats. Each one is drawn from the
//! article's number alone, so it never changes, and only in strokes and fills
//! of `currentColor`, so it takes the ink of the room it hangs in. They return
//! SVG markup without any text or script.
//!
//! They are also blueprints: squared paper, centre lines, measures, and a stamp
//! with the number of the sheet. The measures are right as well.
//!
//! Somebody lives in every mural. What moves has a class (`tide`, `turn`,
//! `flip`, `glow`, or `critter` for the inhabitants) and the style sheet of
//! the site moves it; without one, the inhabitants are simply not at home.

mod beings;
pub mod keepsakes;

pub use beings::{CORNER, CRYSTAL, GAP, LARGE, SMALL, SPARK, TWO, portrait};

use beings::being;
use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

const W: f64 = 1200.0;
const H: f64 = 1200.0;
const MID: f64 = 600.0;

type Point = (f64, f64);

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
    let (name, body) = match seed % 9 {
        0 => ("circle", circle(&mut dice)),
        1 => ("crystal", crystal(&mut dice)),
        2 => ("gates", gates(&mut dice)),
        3 => ("rule", rule(&mut dice)),
        4 => ("kamea", kamea(&mut dice)),
        5 => ("portals", portals(&mut dice)),
        6 => ("seal", seal(&mut dice)),
        7 => ("astrolabe", astrolabe(&mut dice)),
        _ => ("phases", phases(&mut dice)),
    };
    // Some are full already, and one is a plan from the start.
    let paper = match name {
        "crystal" | "kamea" | "portals" | "rule" => String::new(),
        _ => sheet(),
    };
    let size = match name {
        "circle" => 5.0,
        "portals" => 4.0,
        _ => 7.0,
    };
    let stamp = stamp(seed, size);
    let kept = kept(name);
    frame(name, &(paper + &body + &kept + &stamp + &eyes(&mut dice)))
}

/// The circle that the whole house hangs in.
pub fn threshold() -> String {
    let mut dice = Dice(602);
    let body = sheet() + &circle(&mut dice) + &kept("circle");
    frame("circle", &(body + &stamp(0, 5.0) + &eyes(&mut dice)))
}

/// The room of the article about Endymion: the sky of its photograph (see
/// `crates/sky`), the dune under it, and all the moons of a month around the
/// place where the next door hangs. His sheep walk along the ridge.
pub fn endymion(seed: u64) -> String {
    const FAR: f64 = 1e6;
    const SCALE: f64 = 0.46;
    let on = |(x, y): Point| ((x - 740.0) * SCALE, (y + 60.0) * SCALE);
    let inside = |p: &Point| p.0 > -20.0 && p.0 < W + 20.0 && p.1 > -20.0 && p.1 < H;
    let file = include_bytes!("../../web/assets/sky.bin");
    let sky = sky::Sky::read(file).expect("the file is read by a test");
    let camera = sky::Camera::at(0.0);

    // Right ascension and declination, instead of squared paper.
    let mut net = String::new();
    for hour in 0..12 {
        let way = (-4..=12).filter_map(|d| camera.find(f64::from(hour) * 15.0, f64::from(d) * 7.5));
        curve(&mut net, way.map(on), FAR);
    }
    for ring in -2..=7 {
        let way = (0..=36).filter_map(|a| camera.find(f64::from(a) * 5.0, f64::from(ring) * 10.0));
        curve(&mut net, way.map(on), FAR);
    }
    let places: Vec<Option<Point>> = sky
        .stars
        .iter()
        .map(|s| camera.place(s.to).map(on).filter(inside))
        .collect();
    let mut figures = String::new();
    for &(a, b) in &sky.lines {
        if let (Some(a), Some(b)) = (places[a], places[b]) {
            let far = (a.0 - b.0).hypot(a.1 - b.1);
            if far > 34.0 {
                line(
                    &mut figures,
                    lerp(a, b, 14.0 / far),
                    lerp(a, b, 1.0 - 14.0 / far),
                );
            }
        }
    }
    let mut stars = String::new();
    let seen = places
        .iter()
        .zip(&sky.stars)
        .filter_map(|(p, s)| Some(((*p)?, s)));
    for ((x, y), star) in seen.take(330) {
        let r = (6.6 - star.magnitude).max(1.2) * 1.15;
        let _ = write!(
            stars,
            "M{:.0} {y:.0}a{r:.1} {r:.1} 0 1 0 {:.1} 0a{r:.1} {r:.1} 0 1 0 -{:.1} 0",
            x - r,
            2.0 * r,
            2.0 * r
        );
    }

    // The month, full at the top. It loses its light on the way to the left.
    let (mut rims, mut lights) = (String::new(), String::new());
    for i in 0..24 {
        let turn = f64::from(i) / 24.0;
        let (x, y) = polar(452.0, -TAU * (turn + 0.25));
        let _ = write!(
            rims,
            "<circle class=\"blank\" cx=\"{:.0}\" cy=\"{:.0}\" r=\"33\"/>",
            MID + x,
            MID + y
        );
        let _ = write!(
            lights,
            "<path transform=\"translate({:.0} {:.0})\" d=\"{}\"/>",
            MID + x,
            MID + y,
            moon(27.0, (turn + 0.5).fract())
        );
    }

    let ridge: Vec<Point> = sky::RIDGE.iter().map(|p| on(*p)).collect();
    let mut dune = String::from("M-600 1300");
    for (x, y) in &ridge {
        let _ = write!(dune, "L{x:.0} {y:.0}");
    }
    dune.push_str("L1900 1300Z");
    let mut sand = String::new();
    for k in 1..8 {
        let deep = f64::from(k).powf(1.4) * 9.0;
        let way = ridge
            .iter()
            .map(|(x, y)| (*x, y + deep + (x * 0.011 + f64::from(k)).sin() * 5.0));
        curve(&mut sand, way, FAR);
    }
    let mut way = String::new();
    for (x, y) in ridge.iter().filter(|p| p.0 > -80.0 && p.0 < W + 80.0) {
        let _ = write!(
            way,
            "{}{x:.0} {:.0}",
            if way.is_empty() { "M" } else { "L" },
            y - 24.0
        );
    }
    let body = format!(
        "<g class=\"grid\" stroke-width=\"2\"><path d=\"{net}\"/></g>\
         <path stroke-width=\"2\" d=\"{figures}\"/>\
         <path stroke=\"none\" fill=\"currentColor\" d=\"{stars}\"/>\
         <g stroke-width=\"2.5\"><circle cx=\"600\" cy=\"600\" r=\"452\"/>{rims}</g>\
         <g stroke=\"none\" fill=\"currentColor\">{lights}</g>\
         <g><path class=\"blank\" stroke-width=\"4\" d=\"{dune}\"/>\
         <path stroke-width=\"2\" d=\"{sand}\"/></g>"
    );
    let flock = inhabitants(
        &way,
        90,
        0.7,
        &[(LARGE, 50), (SMALL, 42), (SMALL, 40), (SMALL, 37)],
        8,
    );
    frame("firmament", &(body + &flock + &stamp(seed, 7.0)))
}

/// Something from France and something from Tunisia for every wall, where the
/// next door does not hang in front of it. Gates, plans with two
/// holes, and walls of squares have theirs built in.
fn kept(name: &str) -> String {
    use keepsakes::{at, eye, fish, framed, harbour, khomsa, metro, rose, tanit, tower};
    match name {
        "circle" => at(158.0, 142.0, 0.95, &khomsa()) + &at(158.0, 1030.0, 1.0, &tower()),
        "crystal" => framed(212.0, 1010.0, 0.8, &fish()) + &framed(985.0, 330.0, 0.8, &rose()),
        "kamea" => framed(200.0, 200.0, 0.8, &eye()) + &framed(200.0, 1000.0, 0.8, &tower()),
        "seal" => framed(200.0, 180.0, 0.8, &tanit()) + &framed(200.0, 1010.0, 0.8, &metro()),
        "astrolabe" => at(150.0, 140.0, 0.9, &harbour()) + &at(150.0, 1050.0, 0.9, &rose()),
        // In the places of two moons.
        "phases" => {
            let size = W / 7.0;
            framed(size * 1.5, size * 1.5, 0.52, &eye())
                + &framed(size * 1.5, size * 5.5, 0.52, &rose())
        }
        _ => String::new(),
    }
}

fn frame(name: &str, body: &str) -> String {
    format!(
        "<svg class=\"mural-art\" data-wall=\"{name}\" viewBox=\"0 0 {W} {H}\" preserveAspectRatio=\"xMidYMid slice\" \
         fill=\"none\" stroke=\"currentColor\" aria-hidden=\"true\" focusable=\"false\">{body}</svg>"
    )
}

/// A magic circle. Its rings turn like clockwork, except for the one with the
/// writing, where now and then a sign lights up.
fn circle(dice: &mut Dice) -> String {
    const RIM: f64 = 520.0;
    let signs = 24 + 2 * dice.below(3);
    let points = [10, 12, 14][dice.below(3)];
    let mut out = String::from("<g transform=\"translate(600 600)\">");

    // Rays, like those around an engraved sun: long, short, broken.
    let mut rays = String::new();
    for i in 0..144 {
        let (from, to) = match i % 4 {
            0 => (RIM + 30.0, 900.0),
            2 => (RIM + 62.0, 900.0),
            _ => (RIM + 30.0, RIM + 46.0),
        };
        let a = f64::from(i) / 144.0 * TAU;
        line(&mut rays, polar(from, a), polar(to, a));
    }
    let _ = write!(
        out,
        "<path class=\"rays\" stroke-width=\"2.5\" d=\"{rays}\"/><g stroke-width=\"3\">{}{}{}{}</g>",
        ring(RIM),
        ring(RIM - 26.0),
        ring(RIM - 104.0),
        ring(RIM - 112.0)
    );
    // Degrees between the two outer lines.
    let _ = write!(
        out,
        "<g class=\"turn\" style=\"--t:360s;--n:360\">{}{}</g>",
        ticks(RIM - 13.0, 14.0, 180, 2.0),
        ticks(RIM - 13.0, 26.0, 36, 4.0)
    );

    // The writing. Every sign is the same on both sides, as faces are.
    let place = |i: usize| {
        let turn = i as f64 / signs as f64 * 360.0;
        format!("rotate({turn:.2}) translate(0 -455)")
    };
    let mut written = String::new();
    let mut lit = String::new();
    for i in 0..signs {
        let sign = sign(dice, 10);
        let _ = write!(written, "<path transform=\"{}\" d=\"{sign}\"/>", place(i));
        if i % 3 == 1 {
            let _ = write!(
                lit,
                "<g transform=\"{}\"><g class=\"glow\" style=\"--i:{}\">\
                 <circle class=\"halo\" r=\"40\"/><path d=\"{sign}\"/></g></g>",
                place(i),
                i / 3
            );
        }
    }
    let _ = write!(
        out,
        "<g fill=\"currentColor\" stroke=\"none\">{written}</g>"
    );

    // A star that is one single line, with the moon going round it.
    let r = RIM - 112.0;
    let mut star_line = String::new();
    star(&mut star_line, points, points / 2 - 1, r, 0.0);
    let mut nodes = String::new();
    for i in 0..points {
        let (x, y) = polar(r - 34.0, (i as f64 + 0.5) / points as f64 * TAU);
        let _ = write!(
            nodes,
            "<g transform=\"translate({x:.1} {y:.1})\"><circle r=\"15\"/>\
             <path fill=\"currentColor\" d=\"{}\"/></g>",
            moon(15.0, i as f64 / points as f64)
        );
    }
    let _ = write!(
        out,
        "<g class=\"turn counter\" style=\"--t:540s;--n:360\" stroke-width=\"2.5\">\
         <path stroke-linejoin=\"round\" d=\"{star_line}\"/>{nodes}</g>"
    );

    // Whoever comes closer finds the same again.
    let mut inner = String::new();
    for k in 0..4 {
        let r = 240.0 * 0.62f64.powi(k);
        let _ = write!(
            inner,
            "{}{}",
            ring(r),
            ticks(r - 9.0 * 0.62f64.powi(k), 14.0 * 0.62f64.powi(k), 60, 2.0)
        );
        let mut figure = String::new();
        star(
            &mut figure,
            points,
            points / 4,
            r - 18.0 * 0.62f64.powi(k),
            f64::from(k) * 0.3,
        );
        let _ = write!(inner, "<path d=\"{figure}\"/>");
    }
    let _ = write!(
        out,
        "<g class=\"turn\" style=\"--t:480s;--n:240\" stroke-width=\"2.5\">{inner}</g></g>"
    );
    // The large one has somewhere to be. The small one is not sure.
    let _ = write!(
        out,
        "<g class=\"life\" transform=\"translate(600 600)\">{lit}\
         <g class=\"critter k{LARGE} leads round\">{}</g>\
         <g class=\"critter k{SMALL} follows round\">{}</g></g>{}",
        sprayed(LARGE, 10),
        sprayed(SMALL, 10),
        // Others live between the lines, and go the other way.
        inhabitants(
            &round(372.0, false),
            72,
            0.7,
            &[(CORNER, 6), (GAP, 40), (SPARK, 44)],
            8
        )
    );
    out
}

/// Every phase of the moon, spreading from one place like a wave.
fn phases(dice: &mut Dice) -> String {
    let cells = 7;
    let size = W / f64::from(cells);
    let r = size * 0.36;
    let from = (
        (dice.unit() * 0.6 + 0.2) * f64::from(cells),
        (dice.unit() * 0.6 + 0.2) * f64::from(cells),
    );
    let length = 4.2 + dice.unit() * 2.0;
    let mut rims = String::new();
    // Moons of one phase are full together.
    let mut waves: Vec<String> = vec![String::new(); 12];
    for row in 0..cells {
        for col in 0..cells {
            let (x, y) = (f64::from(col) + 0.5, f64::from(row) + 0.5);
            let far = (x - from.0).hypot(y - from.1);
            let phase = (far / length + 0.5).fract();
            let _ = write!(
                rims,
                "<circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"{r:.0}\"/>",
                x * size,
                y * size
            );
            let _ = write!(
                waves[(phase * 12.0) as usize],
                "<path transform=\"translate({:.0} {:.0})\" d=\"{}\"/>",
                x * size,
                y * size,
                moon(r - 7.0, phase)
            );
        }
    }
    let mut out = format!("<g stroke-width=\"3\">{rims}</g><g stroke-width=\"2\">");
    // Between the moons, where four of them meet, there is a small star.
    let mut stars = String::new();
    for row in 0..=cells {
        for col in 0..=cells {
            let c = (f64::from(col) * size, f64::from(row) * size);
            for k in 0..4 {
                let a = f64::from(k) * PI / 4.0;
                let r = if k % 2 == 0 { 20.0 } else { 9.0 };
                let (dx, dy) = polar(r, a);
                line(&mut stars, (c.0 - dx, c.1 - dy), (c.0 + dx, c.1 + dy));
            }
        }
    }
    let _ = write!(
        out,
        "<path d=\"{stars}\"/></g><g stroke=\"none\" fill=\"currentColor\">"
    );
    for (i, wave) in waves.iter().enumerate().filter(|(_, w)| !w.is_empty()) {
        let _ = write!(out, "<g class=\"wax\" style=\"--i:{i}\">{wave}</g>");
    }
    out.push_str("</g>");
    // Along the gaps between them.
    let way = format!(
        "M-60 {0:.0}H{1:.0}V{2:.0}H1260",
        size * 2.0,
        size * 4.0,
        size * 5.0
    );
    out + &inhabitants(
        &way,
        60,
        0.55,
        &[(LARGE, 22), (SMALL, 18), (SMALL, 16), (GAP, 48)],
        9,
    )
}

/// Penrose's rhombs around one star. They fill any wall, have five directions,
/// which no crystal is supposed to have, and never repeat.
fn crystal(dice: &mut Dice) -> String {
    let (tiles, edge) = penrose(dice.unit() * TAU, 5);
    // One brightness for each of the ten ways a tile can lie: the reader sees
    // stairs and boxes, and changes their mind.
    let mut faces: HashMap<(bool, i64), String> = HashMap::new();
    let mut around: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut next: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
    let key = |p: Point| (p.0.round() as i64, p.1.round() as i64);
    for (n, tile) in tiles.iter().enumerate() {
        let [a, b, c, d] = tile.corners;
        let axis = (c.1 - a.1).atan2(c.0 - a.0).rem_euclid(PI);
        let way = (axis / (PI / 5.0) * 2.0).round() as i64 % 10;
        polygon(faces.entry((tile.wide, way)).or_default(), &[a, b, c, d]);
        if tile.wide {
            for corner in [a, c] {
                around.entry(key(corner)).or_default().push(n);
            }
        }
        for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
            next.entry(key(p)).or_default().push(q);
            next.entry(key(q)).or_default().push(p);
        }
    }
    let mut faces: Vec<_> = faces.into_iter().collect();
    faces.sort_by_key(|(k, _)| *k);
    let mut out = String::from("<g stroke-width=\"2\" fill=\"currentColor\">");
    for ((wide, way), path) in &faces {
        let shade = if *wide {
            [0.04, 0.12, 0.26, 0.4, 0.18][(*way % 5) as usize]
        } else {
            [0.55, 0.8, 0.66, 0.9, 0.72][(*way % 5) as usize]
        };
        let _ = write!(out, "<path fill-opacity=\"{shade}\" d=\"{path}\"/>");
    }
    // Where five wide ones meet they are a star, and it can turn inside out.
    let mut stars: Vec<_> = around
        .iter()
        .filter(|(p, t)| t.len() == 5 && (60..1140).contains(&p.0) && (60..1140).contains(&p.1))
        .map(|(p, _)| *p)
        .collect();
    stars.sort_unstable();
    for (i, p) in stars.iter().enumerate().take(12) {
        let c = (p.0 as f64, p.1 as f64);
        let mut tips: Vec<Point> = next[p].clone();
        tips.sort_by_key(|q| ((q.1 - c.1).atan2(q.0 - c.0) * 1e6) as i64);
        tips.dedup_by_key(|q| key(*q));
        let mut rose = String::new();
        for (k, tip) in tips.iter().enumerate() {
            let after = tips[(k + 1) % tips.len()];
            let far = (tip.0 + after.0 - c.0, tip.1 + after.1 - c.1);
            polygon(
                &mut rose,
                &[c, lerp(c, *tip, 0.38), far, lerp(c, after, 0.38)],
            );
        }
        let _ = write!(
            out,
            "<g class=\"flip\" style=\"--i:{i}\"><path d=\"{rose}\"/></g>"
        );
    }
    out.push_str("</g>");
    // Edges are all of the same length, so a walk along them has a rhythm.
    let start = next
        .keys()
        .filter(|p| p.0 < -20 && p.0 > -140)
        .min_by_key(|p| ((p.1 - 760).abs(), p.0))
        .copied()
        .unwrap_or((0, 700));
    let mut at = (start.0 as f64, start.1 as f64);
    let mut way = format!("M{} {}", start.0, start.1);
    let mut steps = 0;
    let mut seen = HashSet::from([start]);
    while at.0 < W + 40.0 && steps < 60 {
        // Not too far up or down on the way to the other side.
        let rank = |q: &Point| (q.0 - at.0 - (q.1 - 760.0).abs() * 0.25) as i64;
        let Some(to) = next[&key(at)]
            .iter()
            .filter(|q| !seen.contains(&key(**q)))
            .max_by_key(|q| rank(q))
        else {
            break;
        };
        seen.insert(key(*to));
        let _ = write!(way, "L{:.0} {:.0}", to.0, to.1);
        at = *to;
        steps += 1;
    }
    debug_assert!(edge > 10.0);
    out + &inhabitants(
        &way,
        steps * 3,
        0.4,
        &[
            (CRYSTAL, 9),
            (CORNER, steps * 3 / 2),
            (SMALL, steps * 3 / 2 - 5),
        ],
        8,
    )
}

struct Tile {
    wide: bool,
    /// Around the tile, so 0 and 2 are the ends of one diagonal. In a wide one
    /// they are the sharp corners.
    corners: [Point; 4],
}

/// Cuts a wheel of ten triangles `times` times and glues their halves together.
/// Returns the tiles that can be seen and the length of their sides.
fn penrose(turn: f64, times: usize) -> (Vec<Tile>, f64) {
    const GOLD: f64 = std::f64::consts::GOLDEN_RATIO;
    const R: f64 = 980.0;
    // Half a tile each: whether it is of the wide kind, its tip, and its base.
    let mut halves: Vec<(bool, Point, Point, Point)> = (0..10)
        .map(|i| {
            let at = |k: i32| {
                let (x, y) = polar(R, turn + f64::from(2 * k - 1) * PI / 10.0);
                (MID + x, MID + y)
            };
            let (b, c) = if i % 2 == 0 {
                (at(i), at(i + 1))
            } else {
                (at(i + 1), at(i))
            };
            (false, (MID, MID), b, c)
        })
        .collect();
    for _ in 0..times {
        let mut cut = Vec::with_capacity(halves.len() * 3);
        for (wide, a, b, c) in halves {
            if wide {
                let q = lerp(b, a, 1.0 / GOLD);
                let r = lerp(b, c, 1.0 / GOLD);
                cut.extend([(true, r, c, a), (true, q, r, b), (false, r, q, a)]);
            } else {
                let p = lerp(a, b, 1.0 / GOLD);
                cut.extend([(false, c, p, b), (true, p, c, a)]);
            }
        }
        halves = cut;
    }
    let key = |p: Point, q: Point| ((p.0 + q.0).round() as i64, (p.1 + q.1).round() as i64);
    let mut tiles = Vec::new();
    let mut done = HashSet::new();
    for (wide, a, b, c) in halves {
        // The two halves share their base, so its middle names the tile.
        let other = (b.0 + c.0 - a.0, b.1 + c.1 - a.1);
        let seen = [a, b, c, other]
            .iter()
            .any(|p| (-90.0..W + 90.0).contains(&p.0) && (-90.0..H + 90.0).contains(&p.1));
        if seen && done.insert((wide, key(b, c))) {
            let corners = if wide {
                [b, a, c, other]
            } else {
                [a, b, other, c]
            };
            tiles.push(Tile { wide, corners });
        }
    }
    (tiles, R / GOLD.powi(times as i32))
}

/// The front of an astrolabe: the sky above one town, flattened from the pole,
/// and over it a net with the brightest stars, which turns once a day.
fn astrolabe(dice: &mut Dice) -> String {
    /// The equator on the plate. The rim is the tropic of Capricorn.
    const EQUATOR: f64 = 356.0;
    const TILT: f64 = 23.44;
    let rim = EQUATOR * (45.0 + TILT / 2.0).to_radians().tan();
    let town = (30.0 + dice.unit() * 22.0).to_radians();
    // Where a height above the horizon and a direction are on the plate.
    let sky = |height: f64, way: f64| {
        let (h, w) = (height.to_radians(), way.to_radians());
        let up = town.sin() * h.sin() + town.cos() * h.cos() * w.cos();
        let south = town.cos() * h.sin() - town.sin() * h.cos() * w.cos();
        let east = h.cos() * w.sin();
        let k = EQUATOR / (1.0 + up);
        (east * k, south * k)
    };
    let mut heights = String::new();
    for h in (0..85).step_by(6) {
        curve(
            &mut heights,
            (0..=90).map(|i| sky(f64::from(h), f64::from(i) * 4.0)),
            rim,
        );
    }
    let mut ways = String::new();
    for w in (0..360).step_by(10) {
        let top = if w % 30 == 0 { 90 } else { 78 };
        curve(
            &mut ways,
            (0..=top / 6).map(|i| sky(f64::from(i) * 6.0, f64::from(w))),
            rim,
        );
    }
    let mut horizon = String::new();
    curve(
        &mut horizon,
        (0..=120).map(|i| sky(0.0, f64::from(i) * 3.0)),
        rim,
    );
    let mut hours = String::new();
    for i in 0..24 {
        let a = f64::from(i) / 24.0 * TAU;
        line(&mut hours, polar(rim + 48.0, a), polar(rim + 250.0, a));
    }
    // The net: the way of the sun, and pointers for the stars.
    let tilt = TILT.to_radians();
    let sun = (EQUATOR * tilt.tan(), EQUATOR / tilt.cos());
    let mut net = format!(
        "<g transform=\"translate(0 {:.1})\">{}{}{}</g>",
        -sun.0,
        ring(sun.1),
        ring(sun.1 - 30.0),
        ticks(sun.1 - 15.0, 30.0, 36, 3.0)
    );
    let mut stars = String::new();
    let mut lines = String::new();
    let places: Vec<Point> = (0..13)
        .map(|i| {
            let a = (f64::from(i) + dice.unit() * 0.7) / 13.0 * TAU;
            // Far and near in turn, so that the lines between them are a star.
            let near = if i % 2 == 0 { 0.95 } else { 0.42 };
            polar(EQUATOR * (near + dice.unit() * 0.3), a)
        })
        .collect();
    for (i, c) in places.iter().enumerate() {
        line(&mut lines, *c, places[(i + 1) % places.len()]);
        let size = 16.0 + dice.unit() * 24.0;
        let tips: [Point; 8] = std::array::from_fn(|k| {
            let r = if k % 2 == 0 { size } else { size * 0.24 };
            let (dx, dy) = polar(r, k as f64 * PI / 4.0);
            (c.0 + dx, c.1 + dy)
        });
        polygon(&mut stars, &tips);
    }
    let _ = write!(
        net,
        "<path stroke-width=\"2\" d=\"{lines}\"/><path stroke=\"none\" fill=\"currentColor\" d=\"{stars}\"/>\
         <path stroke-width=\"7\" d=\"M0 {0:.0}V-{0:.0}\"/>",
        rim - 4.0
    );
    let start = dice.below(360);
    let walk = rim + 74.0;
    format!(
        "<g transform=\"translate(600 600)\">\
         <g stroke-width=\"1.6\"><path d=\"{heights}\"/><path d=\"{ways}\"/></g>\
         <path stroke-width=\"5\" d=\"{horizon}\"/>\
         <g stroke-width=\"3\">{}{}{}<path d=\"{hours}\"/>{}{}</g>\
         <g transform=\"rotate({start})\"><g class=\"turn\" style=\"--t:360s;--n:360\" stroke-width=\"4\">{net}</g></g>\
         </g>{}",
        ring(rim),
        ring(rim + 40.0),
        ring(EQUATOR),
        ticks(rim + 14.0, 14.0, 360, 1.6),
        ticks(rim + 20.0, 38.0, 72, 3.0),
        inhabitants(
            &format!(
                "M{:.0} 600A{walk:.0} {walk:.0} 0 0 1 {:.0} 600A{walk:.0} {walk:.0} 0 0 1 {:.0} 600",
                MID - walk,
                MID + walk,
                MID - walk
            ),
            96,
            0.6,
            &[(CORNER, 30), (SMALL, 26), (CRYSTAL, 78)],
            9
        )
    )
}

/// The seal of a magic square: one line through all its numbers, in order. In
/// the square itself, every row, column and diagonal has the same sum.
fn kamea(dice: &mut Dice) -> String {
    let n = [8, 12][dice.below(2)];
    let square = magic(n);
    let cell = W / n as f64;
    let mut at = vec![(0.0, 0.0); n * n];
    for (i, number) in square.iter().enumerate() {
        at[number - 1] = (((i % n) as f64 + 0.5) * cell, ((i / n) as f64 + 0.5) * cell);
    }
    let mut path = String::new();
    for (i, p) in at.iter().enumerate() {
        let _ = write!(
            path,
            "{}{:.0} {:.0}",
            if i == 0 { "M" } else { "L" },
            p.0,
            p.1
        );
    }
    let mut grid = String::new();
    for i in 0..=n {
        let x = i as f64 * cell;
        line(&mut grid, (x, 0.0), (x, H));
        line(&mut grid, (0.0, x), (W, x));
    }
    // Larger numbers have larger rings.
    let mut rings = String::new();
    for (i, p) in at.iter().enumerate() {
        let r = cell * (0.08 + 0.3 * (i as f64 / at.len() as f64));
        let _ = write!(
            rings,
            "<circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"{r:.0}\"/>",
            p.0, p.1
        );
    }
    let turn = dice.below(4) * 90;
    let (first, last) = (at[0], at[n * n - 1]);
    let steps = n * n * 6;
    let procession: Vec<_> = [40, 41, 42, 43, 44, 45, 150, 151, 152, 260]
        .map(|ahead| (SMALL, ahead))
        .to_vec();
    format!(
        "<g transform=\"rotate({turn} 600 600)\">\
         <path data-n=\"{n}\" stroke-width=\"1\" d=\"{grid}\"/><g stroke-width=\"2\">{rings}</g>\
         <path stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\" d=\"{path}\"/>\
         <circle fill=\"currentColor\" cx=\"{:.0}\" cy=\"{:.0}\" r=\"20\"/>\
         <circle fill=\"currentColor\" cx=\"{:.0}\" cy=\"{:.0}\" r=\"20\"/></g>\
         <g class=\"life\" transform=\"rotate({turn} 600 600)\">{}</g>",
        cell / 18.0,
        first.0,
        first.1,
        last.0,
        last.1,
        // Alone, each is a square. In a row, they are somebody.
        inhabitants(&path, steps, 0.34, &procession, 7)
    )
}

/// The magic square of an order that four divides, as Duerer engraved it.
fn magic(n: usize) -> Vec<usize> {
    (0..n * n)
        .map(|i| {
            let (row, col) = (i / n % 4, i % n % 4);
            let diagonal = row == col || row + col == 3;
            if diagonal { n * n - i } else { i + 1 }
        })
        .collect()
}

/// Rule 30: every square looks at the three above it and follows one small rule,
/// and nobody has found an order in what comes out. One of them stopped
/// following. It walks around in the empty part of the wall.
fn rule(dice: &mut Dice) -> String {
    const ROWS: usize = 50;
    let size = W / 50.0;
    let peak = 20 + dice.below(10) as i32;
    let mut row: Vec<bool> = (0..151).map(|i| i == 50 + peak as usize).collect();
    let mut path = String::new();
    for y in 0..ROWS {
        let mut x = 0;
        while x < 50 {
            let run = row[50 + x..100].iter().take_while(|c| **c).count();
            if run > 0 {
                // A little space, so that they stay squares.
                for i in x..x + run {
                    let _ = write!(
                        path,
                        "M{:.0} {:.0}h21v21h-21z",
                        i as f64 * size + 1.5,
                        y as f64 * size + 1.5
                    );
                }
            }
            x += run.max(1);
        }
        row = (0..row.len())
            .map(|i| {
                let at = |k: usize| row.get(k).copied().unwrap_or(false);
                (i > 0 && at(i - 1)) != (at(i) || at(i + 1))
            })
            .collect();
    }
    // Down the stairs that the pattern makes on its left side, and back up.
    let mut way = format!("M{:.0} -40", (f64::from(peak) - 0.5) * size);
    for y in 0..peak + 2 {
        let _ = write!(
            way,
            "V{:.0}H{:.0}",
            f64::from(y) * size + size * 0.5,
            (f64::from(peak - y) - 1.5) * size
        );
    }
    let steps = 2 * (peak as usize + 2);
    format!("<path stroke=\"none\" fill=\"currentColor\" d=\"{path}\"/>")
        + &keepsakes::weaving(size, peak)
        + &inhabitants(
            &way,
            steps,
            0.9,
            &[(SMALL, 12), (SMALL, 14), (LARGE, steps / 2 + 12)],
            9,
        )
}

/// A star whose heart is a star whose heart is a star.
fn seal(dice: &mut Dice) -> String {
    let n = 7 + dice.below(3);
    let half = PI / n as f64;
    // The heart of {n/2} is a polygon with this share of its size, turned by
    // half a point, and there the next star has its tips.
    let share = (2.0 * half).cos() / half.cos();
    let mut out = String::from("<g transform=\"translate(600 600)\" stroke-width=\"3\">");
    let mut r = 1500.0;
    let mut depth = 0;
    while r > 7.0 {
        let turn = depth as f64 * half - PI / 2.0;
        let mut figure = String::new();
        star(&mut figure, n, 2, r, turn);
        // One side of every tip lies in the shadow.
        let mut shadow = String::new();
        for k in 0..n {
            let tip = polar(r, turn + 2.0 * half * k as f64);
            let foot = polar(r * share, turn + 2.0 * half * k as f64 + half);
            let axis = polar(r * share * half.cos(), turn + 2.0 * half * k as f64);
            polygon(&mut shadow, &[tip, foot, axis]);
        }
        let shade = [0.5, 0.16, 0.3][depth % 3];
        let _ = write!(
            out,
            "<path stroke=\"none\" fill=\"currentColor\" fill-opacity=\"{shade}\" d=\"{shadow}\"/>\
             <g class=\"tide\" style=\"--i:{depth}\"><path d=\"{figure}\"/>{}</g>",
            ring(r)
        );
        r *= share;
        depth += 1;
    }
    let walk = 1500.0 * share * share * share;
    let walk = if walk > 560.0 { walk * share } else { walk };
    out + "</g>"
        + &inhabitants(
            &format!(
                "M{:.0} 600A{walk:.0} {walk:.0} 0 0 0 {:.0} 600A{walk:.0} {walk:.0} 0 0 0 {:.0} 600",
                MID - walk,
                MID + walk,
                MID - walk
            ),
            72,
            0.6,
            &[(GAP, 20), (LARGE, 50), (SMALL, 46)],
            9,
        )
}

/// Gates seen through gates seen through gates, and something shines through
/// the last ones.
fn gates(dice: &mut Dice) -> String {
    let mut path = String::new();
    let mut stones = String::new();
    let mut glows = String::new();
    let mut doors = String::new();
    let cols = 3;
    let width = W / f64::from(cols);
    let rows = 2;
    let height = H / f64::from(rows);
    for row in 0..rows {
        for col in 0..cols {
            let cx = (f64::from(col) + 0.5) * width;
            let base = f64::from(row + 1) * height;
            let lean = (dice.unit() - 0.5) * 0.5;
            for k in 0..11 {
                let s = 0.94 * 0.82f64.powi(k);
                let r = width / 2.0 * s;
                let x = cx + lean * width * (1.0 - s) * 0.5;
                let foot = base - (1.0 - s) * height * 0.32;
                let spring = foot - (height * s - r).max(0.0) * 0.94;
                let gate = format!(
                    "M{:.1} {foot:.1}V{spring:.1}A{r:.1} {r:.1} 0 0 1 {:.1} {spring:.1}V{foot:.1}Z",
                    x - r,
                    x + r
                );
                // Two of them are not seen through: one door is from Sidi Bou
                // Said, the other from a cathedral.
                if col == 0 && k < 7 {
                    match (k, row) {
                        (1, 0) => doors += &keepsakes::studded(x, foot, spring, r),
                        (1, _) => doors += &keepsakes::tympanum(x, foot, spring, r),
                        _ => {}
                    }
                    if k > 0 {
                        continue;
                    }
                }
                if col == 0 && k == 7 {
                    let _ = write!(
                        doors,
                        "<g class=\"keepsake\" stroke-width=\"3\"><path class=\"blank\" d=\"{gate}\"/></g>"
                    );
                }
                path.push_str(&gate);
                // Every other arch is built of stones.
                if k % 2 == 0 && k < 7 {
                    for i in 1..12 {
                        let a = PI + f64::from(i) / 12.0 * PI;
                        let (p, q) = (polar(r, a), polar(r * 0.84, a));
                        line(
                            &mut stones,
                            (x + p.0, spring + p.1),
                            (x + q.0, spring + q.1),
                        );
                    }
                }
                if k == 7 {
                    // Lit from behind, and two dark squares in it.
                    let eyes = "M-25 -15h15v28h-15zM10 -15h15v28h-15z";
                    let _ = write!(
                        glows,
                        "<g class=\"glow\" style=\"--i:{}\"><path d=\"{gate}\"/>\
                         <g transform=\"translate({x:.0} {:.0})\"><path class=\"look\" d=\"{eyes}\"/></g></g>",
                        row * cols + col,
                        spring + 16.0
                    );
                }
            }
        }
    }
    format!(
        "<path stroke-width=\"3\" d=\"{path}\"/><path stroke-width=\"2.5\" d=\"{stones}\"/>{doors}\
         <g class=\"life\">{glows}\
         <g class=\"critter k{LARGE} leads\">{}</g><g class=\"critter k{SMALL} follows\">{}</g></g>",
        sprayed(LARGE, 11),
        sprayed(SMALL, 11)
    )
}

/// Two pairs of eyes somewhere in the pattern, closed most of the time and
/// hardly ever open together. The middle stays free for the next door.
fn eyes(dice: &mut Dice) -> String {
    let first = dice.unit() * TAU;
    [(first, 0), (first + 2.4, 1)]
        .map(|(angle, i)| {
            let (x, y) = polar(420.0 + dice.unit() * 90.0, angle);
            format!(
                "<g class=\"life\"><g transform=\"translate({:.0} {:.0})\">\
                 <g class=\"critter k{TWO} peek\" style=\"--i:{i}\">{}</g></g></g>",
                MID + x,
                MID + y,
                being(TWO, 9)
            )
        })
        .concat()
}

/// Once around the middle, for `inhabitants`.
fn round(r: f64, clockwise: bool) -> String {
    let sweep = u8::from(clockwise);
    let (left, right) = (MID - r, MID + r);
    format!(
        "M{left:.0} 600A{r:.0} {r:.0} 0 0 {sweep} {right:.0} 600A{r:.0} {r:.0} 0 0 {sweep} {left:.0} 600"
    )
}

/// Two holes in one wall. Whoever goes in at the bottom comes out at the top,
/// falls down, and is on the way to the bottom one again: a loop that never
/// goes up. It is drawn as an engineer would, cut open and with its measures.
fn portals(dice: &mut Dice) -> String {
    const LEFT: f64 = 170.0;
    const RIGHT: f64 = 1050.0;
    let ledge = 220.0 + 10.0 * dice.below(4) as f64;
    let floor = 1000.0 - 10.0 * dice.below(4) as f64;
    let edge = 860.0;
    let shelf = 610.0;
    let mut hatch = String::new();
    let mut walls = String::new();
    for (x, y, w, h) in [
        (-300.0, -20.0, LEFT + 300.0, H + 40.0),
        (LEFT, -20.0, RIGHT - LEFT, 80.0),
        (RIGHT, -20.0, 450.0, H + 40.0),
        (LEFT, floor, RIGHT - LEFT, H + 20.0 - floor),
        (LEFT, ledge, edge - LEFT, 34.0),
        (LEFT, shelf, 150.0, 26.0),
        (RIGHT - 110.0, shelf + 40.0, 110.0, 26.0),
    ] {
        hatching(&mut hatch, x, y, w, h);
    }
    // The outline of the room, once around, and the things that stand in it.
    let _ = write!(
        walls,
        "M{LEFT} 60H{RIGHT}V{0}h-110v26h110V{floor}H{LEFT}V{1}h150v-26h-150V{2}H{edge}v-34H{LEFT}Z",
        shelf + 40.0,
        shelf + 26.0,
        ledge + 34.0
    );
    // Where somebody falls, with the way they fly at every moment.
    let land = 975.0;
    let mut flight = String::new();
    let mut arrows = String::new();
    let fall = |t: f64| {
        (
            edge + (land - edge) * t,
            ledge - 36.0 + (floor - ledge) * t * t,
        )
    };
    for i in 0..=20 {
        let p = fall(f64::from(i) / 20.0);
        let _ = write!(
            flight,
            "{}{:.0} {:.0}",
            if i == 0 { "M" } else { "L" },
            p.0,
            p.1
        );
    }
    for i in 1..5 {
        let p = fall(f64::from(i) / 5.0);
        arrow(&mut arrows, p, (p.0, p.1 + 18.0 * f64::from(i)));
        arrow(&mut arrows, p, (p.0 + 34.0, p.1));
    }
    let mut out = sheet();
    let _ = write!(
        out,
        "<path stroke-width=\"1.6\" d=\"{hatch}\"/><path stroke-width=\"5\" stroke-linejoin=\"round\" d=\"{walls}\"/>\
         <path stroke-width=\"3\" stroke-dasharray=\"14 10\" d=\"{flight}\"/><path stroke-width=\"2\" d=\"{arrows}\"/>"
    );
    out += &measure((LEFT, ledge + 100.0), (edge, ledge + 100.0));
    out += &measure((RIGHT - 34.0, 60.0), (RIGHT - 34.0, shelf + 40.0));
    out += &measure((LEFT + 40.0, ledge + 34.0), (LEFT + 40.0, shelf));
    // A detail, ten times as large: how to build one of the inhabitants.
    let (x, y, r) = (LEFT + 150.0, 800.0, 112.0);
    let mut cells = String::new();
    for i in 0..=7 {
        let k = f64::from(i) * 20.0 - 70.0;
        line(&mut cells, (x + k, y - 70.0), (x + k, y + 70.0));
        line(&mut cells, (x - 70.0, y + k), (x + 70.0, y + k));
    }
    let _ = write!(
        out,
        "<g stroke-width=\"3\"><circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\"/>\
         <path d=\"M{0:.0} {1:.0}L{2:.0} {3:.0}\"/></g><path stroke-width=\"1.4\" d=\"{cells}\"/>\
         <g transform=\"translate({x} {y})\" fill=\"currentColor\" stroke=\"none\">{4}</g>",
        x + 79.0,
        y + 79.0,
        x + 150.0,
        floor - 8.0,
        plan_of(LARGE, 20)
    );
    // Somebody has parked up there, and nobody has dug down here yet.
    out += &keepsakes::at(470.0, ledge - 60.0, 1.2, &keepsakes::deux_chevaux());
    out += &keepsakes::at(430.0, floor + 100.0, 0.8, &keepsakes::tanit());
    out += &format!(
        "<g transform=\"rotate(64 640 {0:.0})\">{1}</g>",
        floor + 90.0,
        keepsakes::at(640.0, floor + 90.0, 0.8, &keepsakes::amphora())
    );
    // A wheel that lifts nothing, and its teeth.
    let _ = write!(
        out,
        "<g transform=\"translate({:.0} {:.0})\" stroke-width=\"3\">{}{}<g class=\"turn\" style=\"--t:60s;--n:120\">{}{}\
         <path d=\"M-58 0H58M0 -58V58\"/></g></g>",
        880.0,
        floor - 96.0,
        ring(14.0),
        ring(62.0),
        ticks(78.0, 22.0, 18, 14.0),
        ring(68.0)
    );
    let way = format!(
        "M{LEFT} {0:.0}H{edge}Q{land} {0:.0} {land} {1:.0}H{LEFT}",
        ledge - 36.0,
        floor - 36.0
    );
    let hole = |class: &str, y: f64| {
        format!(
            "<g class=\"portal {class}\"><ellipse cx=\"{LEFT}\" cy=\"{y:.0}\" rx=\"17\" ry=\"62\"/>\
             <ellipse cx=\"{LEFT}\" cy=\"{y:.0}\" rx=\"30\" ry=\"76\"/></g>"
        )
    };
    out + "<g class=\"life\">"
        + &hole("out", ledge - 58.0)
        + &hole("in", floor - 58.0)
        + "</g>"
        + &inhabitants(
            &way,
            76,
            0.45,
            &[(LARGE, 4), (SMALL, 1), (SMALL, 71), (CORNER, 38)],
            9,
        )
        + &inhabitants(
            &format!("M{0} {1}H{2}H{0}", LEFT + 30.0, shelf - 32.0, LEFT + 120.0),
            10,
            1.1,
            &[(GAP, 3)],
            8,
        )
}

/// Lines at half a right angle: here the drawing cuts through something solid.
fn hatching(path: &mut String, x: f64, y: f64, w: f64, h: f64) {
    const GAP: f64 = 16.0;
    // Every line has x + y = sum. Neighbours use the same lines, so they join.
    let mut sum = ((x + y) / GAP).ceil() * GAP;
    while sum < x + w + y + h {
        let from = (sum - y - h).max(x);
        let to = (sum - y).min(x + w);
        line(path, (from, sum - from), (to, sum - to));
        sum += GAP;
    }
}

fn arrow(path: &mut String, from: Point, to: Point) {
    line(path, from, to);
    let back = (from.1 - to.1).atan2(from.0 - to.0);
    for side in [-0.4, 0.4] {
        let (x, y) = polar(13.0, back + side);
        line(path, to, (to.0 + x, to.1 + y));
    }
}

/// How far it is from one point to another, in the way of engineers. Only for
/// lines along the edges of the sheet.
fn measure(a: Point, b: Point) -> String {
    let flat = a.1 == b.1;
    let middle = lerp(a, b, 0.5);
    let mut path = String::new();
    arrow(&mut path, middle, a);
    arrow(&mut path, middle, b);
    for p in [a, b] {
        let (x, y) = if flat { (0.0, 16.0) } else { (16.0, 0.0) };
        line(&mut path, (p.0 - x, p.1 - y), (p.0 + x, p.1 + y));
    }
    let long = (a.0 - b.0).hypot(a.1 - b.1).round() as u64;
    let turn = if flat { 0 } else { -90 };
    format!(
        "<path stroke-width=\"2\" d=\"{path}\"/><g transform=\"translate({:.0} {:.0}) rotate({turn})\">\
         <path class=\"blank\" stroke=\"none\" d=\"M-38 -16h76v32h-76z\"/>\
         <path stroke=\"none\" fill=\"currentColor\" d=\"{}\"/></g>",
        middle.0,
        middle.1,
        number(long, 4.0)
    )
}

/// Squared paper and its centre lines.
fn sheet() -> String {
    let (mut fine, mut wide) = (String::new(), String::new());
    for i in -10..=40 {
        let at = f64::from(i) * 40.0;
        let path = if i % 5 == 0 { &mut wide } else { &mut fine };
        line(path, (at, -400.0), (at, 1600.0));
        line(path, (-400.0, at), (1600.0, at));
    }
    format!(
        "<g class=\"grid\"><path stroke-width=\"1\" d=\"{fine}\"/><path stroke-width=\"2\" d=\"{wide}\"/></g>\
         <path stroke-width=\"2\" stroke-dasharray=\"60 10 8 10\" d=\"M600 -400V1600M-400 600H1600\"/>"
    )
}

/// What the corner of every sheet says: its number, how many of ten are done,
/// and who has been seen there. One square of the number is `size` wide.
fn stamp(seed: u64, size: f64) -> String {
    let mut done = String::new();
    let mut open = String::new();
    for i in 0..10 {
        let path = if i <= seed % 10 { &mut done } else { &mut open };
        let _ = write!(path, "M{} 0h1.3v1.6h-1.3z", i as f64 * 2.0 - 10.0);
    }
    let who = [LARGE, SMALL, CORNER, GAP, CRYSTAL];
    let mut seen = String::new();
    let mut boxes = String::new();
    for i in 0..3 {
        let x = f64::from(i) * 6.6 - 6.6;
        let _ = write!(boxes, "M{:.1} 3.4h6v6h-6z", x - 3.0);
        let _ = write!(
            seen,
            "<g transform=\"translate({x:.1} 6.4) scale(.6)\">{}</g>",
            plan_of(who[(seed as usize + i as usize * 2) % who.len()], 1)
        );
    }
    format!(
        "<g class=\"plate\" transform=\"translate({:.0} {:.0}) scale({size})\">\
         <path class=\"blank\" stroke-width=\".4\" d=\"M-12 -13h24v24h-24z\"/>\
         <g stroke=\"none\" fill=\"currentColor\"><path d=\"{}\" transform=\"translate(0 -6.2)\"/>\
         <path d=\"{done}\"/>{seen}</g><path stroke-width=\".25\" d=\"{open}{boxes}\"/></g>",
        1070.0 - 12.0 * size,
        1110.0 - 11.0 * size,
        number(seed % 100, 2.0)
    )
}

/// The first pose of a being, for a drawing of one that is not alive.
fn plan_of(kind: usize, size: i32) -> String {
    let being = being(kind, size);
    let end = being.find("/>").map_or(0, |i| i + 2);
    being[..end].replace("class=\"pose\" ", "")
}

/// A number in the squares of the inhabitants, around the origin.
fn number(n: u64, size: f64) -> String {
    // Three by five, a row after the other.
    const DIGITS: [&str; 10] = [
        "####.##.##.####",
        ".#.##..#..#.###",
        "###..#####..###",
        "###..####..####",
        "#.##.####..#..#",
        "####..###..####",
        "####..####.####",
        "###..#.#..#..#.",
        "####.#####.####",
        "####.####..####",
    ];
    let text = format!("{n:02}");
    let left = -(text.len() as f64 * 4.0 - 1.0) / 2.0;
    let mut path = String::new();
    for (i, digit) in text.bytes().enumerate() {
        for (k, _) in DIGITS[usize::from(digit - b'0')].match_indices('#') {
            let x = (left + (i * 4 + k % 3) as f64) * size;
            let y = ((k / 3) as f64 - 2.5) * size;
            let _ = write!(path, "M{x:.1} {y:.1}h{size}v{size}h-{size}z");
        }
    }
    path
}

/// A being, and the paint that landed next to it.
fn sprayed(kind: usize, size: i32) -> String {
    let mist: String = [6, 5, 4]
        .iter()
        .map(|r| format!("<circle class=\"mist\" r=\"{}\"/>", r * size))
        .collect();
    mist + &being(kind, size)
}

/// Beings on one way. They do not glide: they take `steps` steps from one end
/// to the other. Each comes with how many steps it is ahead of the start, so a
/// difference of a few steps makes one follow the other.
fn inhabitants(way: &str, steps: usize, pace: f64, who: &[(usize, usize)], size: i32) -> String {
    let seconds = steps as f64 * pace;
    let mut out = format!(
        "<g class=\"life\" style=\"--way:path('{way}');--time:{seconds:.1}s;--steps:{steps}\">"
    );
    for (kind, ahead) in who {
        let _ = write!(
            out,
            "<g class=\"critter k{kind}\" style=\"animation-delay:-{:.1}s\">{}</g>",
            *ahead as f64 * pace,
            sprayed(*kind, size)
        );
    }
    out + "</g>"
}

/// A sign that nobody has written before: five by five squares, the same on
/// both sides. It means nothing, but it looks back.
fn sign(dice: &mut Dice, size: i32) -> String {
    loop {
        let bits = dice.next();
        let on = |x: i32, y: i32| bits >> (y * 3 + x.min(4 - x)) & 1 == 1;
        let cells = |y| (0..5).filter(|x| on(*x, y)).count();
        let count: usize = (0..5).map(cells).sum();
        // Neither a dust nor a block, and as tall as its line.
        if !(9..=16).contains(&count) || cells(0) == 0 || cells(4) == 0 || cells(2) == 5 {
            continue;
        }
        let mut path = String::new();
        for y in 0..5 {
            let mut x = 0;
            while x < 5 {
                let run = (x..5).take_while(|x| on(*x, y)).count() as i32;
                if run > 0 {
                    let (left, top) = ((2 * x - 5) * size / 2, (2 * y - 5) * size / 2);
                    let wide = run * size;
                    let _ = write!(path, "M{left} {top}h{wide}v{size}h-{wide}z");
                }
                x += run.max(1);
            }
        }
        return path;
    }
}

/// The lit part of a moon: 0 is new, a half is full.
fn moon(r: f64, phase: f64) -> String {
    let waning = phase > 0.5;
    let lit = if waning { 1.0 - phase } else { phase } * 2.0;
    if lit < 0.04 {
        return String::new();
    }
    let edge = r * (1.0 - 2.0 * lit);
    // The bright side is on the right while it grows.
    let (side, back) = (u8::from(!waning), u8::from((edge < 0.0) != waning));
    format!(
        "M0 {0:.1}A{r:.1} {r:.1} 0 0 {side} 0 {r:.1}A{1:.1} {r:.1} 0 0 {back} 0 {0:.1}Z",
        -r,
        edge.abs().max(0.1)
    )
}

fn polar(r: f64, angle: f64) -> Point {
    (r * angle.cos(), r * angle.sin())
}

fn ring(r: f64) -> String {
    format!("<circle r=\"{r:.1}\"/>")
}

/// `count` short lines across a circle, as the dashes of one wide line.
fn ticks(r: f64, long: f64, count: u32, wide: f64) -> String {
    let gap = r * TAU / f64::from(count) - wide;
    format!(
        "<circle r=\"{r:.1}\" stroke-width=\"{long:.1}\" stroke-dasharray=\"{wide} {gap:.4}\"/>"
    )
}

/// The star {n/k}: every point is joined to the one `k` further on.
fn star(path: &mut String, n: usize, k: usize, r: f64, turn: f64) {
    let mut seen = vec![false; n];
    for start in 0..n {
        if seen[start] {
            continue;
        }
        let mut points = Vec::new();
        let mut i = start;
        while !seen[i] {
            seen[i] = true;
            points.push(polar(r, turn + i as f64 / n as f64 * TAU));
            i = (i + k) % n;
        }
        polygon(path, &points);
    }
}

/// The parts of a curve that lie within a circle around the origin.
fn curve(path: &mut String, points: impl Iterator<Item = Point>, within: f64) {
    let mut last: Option<Point> = None;
    let mut drawing = false;
    for p in points {
        let inside = p.0.hypot(p.1) <= within;
        if let Some(q) = last.filter(|q| inside != (q.0.hypot(q.1) <= within)) {
            // Halves the way until it meets the circle.
            let (mut a, mut b) = (q, p);
            for _ in 0..12 {
                let m = lerp(a, b, 0.5);
                if (m.0.hypot(m.1) <= within) == inside {
                    b = m;
                } else {
                    a = m;
                }
            }
            let _ = write!(
                path,
                "{}{:.0} {:.0}",
                if drawing { "L" } else { "M" },
                a.0,
                a.1
            );
            drawing = true;
        }
        if inside {
            let _ = write!(
                path,
                "{}{:.0} {:.0}",
                if drawing { "L" } else { "M" },
                p.0,
                p.1
            );
        }
        drawing = inside;
        last = Some(p);
    }
}

fn line(path: &mut String, from: Point, to: Point) {
    let _ = write!(path, "M{:.0} {:.0}L{:.0} {:.0}", from.0, from.1, to.0, to.1);
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn polygon(path: &mut String, points: &[Point]) {
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(path, "{}{x:.0} {y:.0}", if i == 0 { "M" } else { "L" });
    }
    path.push('Z');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn murals_are_stable_and_small() {
        for seed in 0..36 {
            let svg = mural(seed);
            assert_eq!(svg, mural(seed));
            assert!(svg.len() < 48_000, "seed {seed}: {} bytes", svg.len());
            assert!(!svg.contains("NaN") && !svg.contains("inf"));
        }
    }

    #[test]
    fn the_sky_of_endymion_is_drawn_once_and_whole() {
        let svg = endymion(6);
        assert_eq!(svg, endymion(6));
        assert!(svg.len() < 64_000, "{} bytes", svg.len());
        assert!(!svg.contains("NaN") && !svg.contains("inf"));
    }

    #[test]
    fn the_squares_are_magic() {
        for n in [8, 12] {
            let square = magic(n);
            let mut all = square.clone();
            all.sort_unstable();
            assert!(all.into_iter().eq(1..=n * n));
            let sum = n * (n * n + 1) / 2;
            for i in 0..n {
                assert_eq!(square[i * n..][..n].iter().sum::<usize>(), sum);
                assert_eq!((0..n).map(|k| square[k * n + i]).sum::<usize>(), sum);
            }
            assert_eq!((0..n).map(|k| square[k * n + k]).sum::<usize>(), sum);
            assert_eq!((1..=n).map(|k| square[k * (n - 1)]).sum::<usize>(), sum);
        }
    }

    #[test]
    fn every_side_of_a_tile_is_equally_long() {
        let (tiles, edge) = penrose(0.3, 5);
        assert!(tiles.iter().any(|t| t.wide) && tiles.iter().any(|t| !t.wide));
        for tile in &tiles {
            for i in 0..4 {
                let (p, q) = (tile.corners[i], tile.corners[(i + 1) % 4]);
                let side = (p.0 - q.0).hypot(p.1 - q.1);
                assert!((side - edge).abs() < 0.01, "{side} is not {edge}");
            }
        }
    }

    #[test]
    fn a_moon_is_lit_as_much_as_its_phase_says() {
        assert_eq!(moon(10.0, 0.0), "");
        // Growing on the right, shrinking on the left.
        assert!(moon(10.0, 0.25).starts_with("M0 -10.0A10.0 10.0 0 0 1 "));
        assert!(moon(10.0, 0.75).starts_with("M0 -10.0A10.0 10.0 0 0 0 "));
    }
}
