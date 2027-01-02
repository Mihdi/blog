//! The sky over Merzouga, Morocco, on 28 November 2024 at 20:22.
//!
//! The article about Endymion ends with a photograph of it. The stars in the
//! photograph were matched with a catalogue (267 of them, to about one pixel of
//! the 4000), which gave the numbers in [`photo`]. Since then any star can be
//! put where the photograph has it, and where it was an hour before.
//!
//! `crates/web/assets/sky.bin` holds the stars: those the photograph shows, and
//! the brightest of the rest of the sky, which come into view when it turns.
//! Then follow the lines of the constellations. Star positions, magnitudes and
//! lines come from d3-celestial (BSD-3-Clause, Olaf Frohn), which has them from
//! the Hipparcos catalogue.

pub mod moon;

use std::f64::consts::PI;

/// The size of the photograph. All places are in its pixels.
pub const WIDE: f64 = 4000.0;
pub const HIGH: f64 = 3000.0;

/// The edge of the dune against the sky, and the lower edge of its light.
pub const RIDGE: [(f64, f64); 17] = [
    (0.0, 2350.0),
    (600.0, 2450.0),
    (1000.0, 2484.0),
    (1340.0, 2492.0),
    (1600.0, 2476.0),
    (1860.0, 2444.0),
    (2000.0, 2420.0),
    (2200.0, 2396.0),
    (2400.0, 2372.0),
    (2600.0, 2366.0),
    (2800.0, 2380.0),
    (3000.0, 2410.0),
    (3200.0, 2444.0),
    (3400.0, 2474.0),
    (3640.0, 2490.0),
    (3800.0, 2516.0),
    (4000.0, 2548.0),
];
pub const LIT: [(f64, f64); 6] = [
    (4000.0, 2630.0),
    (3600.0, 2606.0),
    (3200.0, 2572.0),
    (2800.0, 2516.0),
    (2400.0, 2456.0),
    (1900.0, 2440.0),
];

/// How high the ridge is at `x`.
pub fn ridge(x: f64) -> f64 {
    let after = RIDGE.partition_point(|p| p.0 < x).clamp(1, RIDGE.len() - 1);
    let (a, b) = (RIDGE[after - 1], RIDGE[after]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// What the camera was looking at, and how its lens bends the sky.
pub mod photo {
    pub const RA: f64 = 62.054_237;
    pub const DEC: f64 = 24.482_588;
    pub const ROLL: f64 = 290.215_990;
    pub const FOCAL: f64 = 2671.914;
    pub const BEND: (f64, f64) = (0.096_490_7, -0.102_583_1);
    pub const MIDDLE: (f64, f64) = (1988.073, 1481.521);
}

type Vector = [f64; 3];

fn direction(ra: f64, dec: f64) -> Vector {
    let (ra, dec) = (ra.to_radians(), dec.to_radians());
    [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The camera, `hours` after the photograph was taken.
pub struct Camera {
    ahead: Vector,
    east: Vector,
    north: Vector,
    roll: (f64, f64),
}

impl Camera {
    pub fn at(hours: f64) -> Camera {
        // A star takes a day of four minutes less to come round. The camera
        // stands still, so it is the one that turns against the stars.
        let ra = photo::RA + hours * 360.0 / 23.934_47;
        let (r, d) = (ra.to_radians(), photo::DEC.to_radians());
        Camera {
            ahead: direction(ra, photo::DEC),
            east: [-r.sin(), r.cos(), 0.0],
            north: [-d.sin() * r.cos(), -d.sin() * r.sin(), d.cos()],
            roll: (
                photo::ROLL.to_radians().cos(),
                photo::ROLL.to_radians().sin(),
            ),
        }
    }

    /// Where on the photograph something in this direction is, if it can be
    /// there or not far outside.
    pub fn place(&self, star: Vector) -> Option<(f64, f64)> {
        let depth = dot(star, self.ahead);
        // Further out, the lens was never measured.
        if depth < 0.66 {
            return None;
        }
        let (x, y) = (
            -dot(star, self.east) / depth,
            -dot(star, self.north) / depth,
        );
        let r = x * x + y * y;
        let bend = photo::FOCAL * (1.0 + photo::BEND.0 * r + photo::BEND.1 * r * r);
        let (cos, sin) = self.roll;
        Some((
            photo::MIDDLE.0 + bend * (cos * x - sin * y),
            photo::MIDDLE.1 + bend * (sin * x + cos * y),
        ))
    }

    /// The same for a right ascension and a declination in degrees.
    pub fn find(&self, ra: f64, dec: f64) -> Option<(f64, f64)> {
        self.place(direction(ra, dec))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub ra: f64,
    pub dec: f64,
    pub to: Vector,
    /// Small is bright.
    pub magnitude: f64,
    /// From blue, about -0.3, to red, about 1.8.
    pub colour: f64,
}

/// Stars, brightest first, and which of them a line connects. The lines start
/// with the constellations in the photograph.
pub struct Sky {
    pub stars: Vec<Star>,
    pub lines: Vec<(usize, usize)>,
}

impl Sky {
    /// Reads `sky.bin`: how many stars and lines, then the stars with six bytes
    /// each, then the lines with four.
    pub fn read(file: &[u8]) -> Option<Sky> {
        let word = |at: usize| {
            Some(u16::from_le_bytes([
                *file.get(at)?,
                *file.get(at.checked_add(1)?)?,
            ]))
        };
        let (stars, lines) = (usize::from(word(0)?), usize::from(word(2)?));
        let end = 4 + stars * 6;
        let stars = (0..stars)
            .map(|i| {
                let at = 4 + i * 6;
                let ra = f64::from(word(at)?) / 65536.0 * 360.0;
                let dec = f64::from(word(at + 2)?.cast_signed()) / 32767.0 * 90.0;
                Some(Star {
                    ra,
                    dec,
                    to: direction(ra, dec),
                    magnitude: f64::from(*file.get(at + 4)?) / 25.0 - 3.0,
                    colour: f64::from(*file.get(at + 5)?) / 100.0 - 0.4,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let lines = (0..lines)
            .map(|i| {
                let at = end + i * 4;
                let pair = (usize::from(word(at)?), usize::from(word(at + 2)?));
                (pair.0 < stars.len() && pair.1 < stars.len()).then_some(pair)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Sky { stars, lines })
    }
}

/// Those in the photograph that have a name people use, in degrees.
pub const NAMES: [(&str, f64, f64); 11] = [
    ("Jupiter", 75.88, 22.23),
    ("Capella", 79.17, 46.0),
    ("Aldébaran", 68.98, 16.51),
    ("Pléiades", 56.87, 24.11),
    ("Algol", 47.04, 40.96),
    ("Mirfak", 51.08, 49.86),
    ("Elnath", 81.57, 28.61),
    ("Hamal", 31.79, 23.46),
    ("Menkar", 45.57, 4.09),
    ("Menkalinan", 89.88, 44.95),
    ("Bételgeuse", 88.79, 7.41),
];

/// Hours, minutes, degrees and minutes, as in a catalogue.
pub fn coordinates(star: &Star) -> String {
    let time = (star.ra / 15.0 * 60.0).round() as i64 % 1440;
    let arc = (star.dec.abs() * 60.0).round() as i64;
    let sign = if star.dec < 0.0 { '−' } else { '+' };
    format!(
        "{}h{:02} {sign}{}°{:02}′",
        time / 60,
        time % 60,
        arc / 60,
        arc % 60
    )
}

/// A number from 0 to 1 that only depends on `n`.
pub fn chance(n: usize) -> f64 {
    let mut z = (n as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub(crate) const TAU: f64 = 2.0 * PI;

#[cfg(test)]
mod tests {
    use super::*;

    fn sky() -> Sky {
        Sky::read(include_bytes!("../../web/assets/sky.bin")).unwrap()
    }

    #[test]
    fn the_stars_are_where_the_photograph_has_them() {
        // Measured in the photograph.
        let seen = [
            ("Capella", 705.0, 1663.0),
            ("Aldébaran", 2226.0, 1904.0),
            ("Algol", 1385.0, 656.0),
            ("Hamal", 2381.0, 111.0),
            ("Menkalinan", 492.0, 2040.0),
            ("Jupiter", 1850.0, 2080.0),
        ];
        let camera = Camera::at(0.0);
        for (name, x, y) in seen {
            let (_, ra, dec) = NAMES.iter().find(|n| n.0 == name).unwrap();
            let at = camera.find(*ra, *dec).unwrap();
            assert!(
                (at.0 - x).hypot(at.1 - y) < 10.0,
                "{name} is at {at:?}, not at {x}, {y}"
            );
        }
    }

    #[test]
    fn in_the_east_stars_climb_to_the_right() {
        let (before, after) = (Camera::at(-1.0), Camera::at(0.0));
        let (a, b) = (
            before.find(68.98, 16.51).unwrap(),
            after.find(68.98, 16.51).unwrap(),
        );
        assert!(b.0 > a.0 && b.1 < a.1, "{a:?} {b:?}");
        // After a day, everything is back.
        let day = Camera::at(23.934_47).find(68.98, 16.51).unwrap();
        assert!((day.0 - b.0).hypot(day.1 - b.1) < 1e-6);
    }

    #[test]
    fn the_file_is_whole() {
        let sky = sky();
        assert!(sky.stars.len() > 2000 && sky.lines.len() > 500);
        assert!(
            sky.stars
                .is_sorted_by(|a, b| a.magnitude <= b.magnitude + 0.05)
        );
        let named = |ra: f64, dec: f64| {
            sky.stars
                .iter()
                .any(|s| (s.ra - ra).abs() < 0.3 && (s.dec - dec).abs() < 0.3)
        };
        for (name, ra, dec) in NAMES {
            assert!(named(ra, dec), "{name}");
        }
    }

    #[test]
    fn a_broken_file_is_no_sky() {
        let whole = include_bytes!("../../web/assets/sky.bin");
        assert!(Sky::read(&whole[..whole.len() - 1]).is_none());
        assert!(Sky::read(&[]).is_none());
    }

    #[test]
    fn coordinates_read_like_a_catalogue() {
        let star = |ra, dec| Star {
            ra,
            dec,
            to: [0.0; 3],
            magnitude: 0.0,
            colour: 0.0,
        };
        assert_eq!(coordinates(&star(68.98, 16.51)), "4h36 +16°31′");
        assert_eq!(coordinates(&star(359.99, -0.5)), "0h00 −0°30′");
    }
}
