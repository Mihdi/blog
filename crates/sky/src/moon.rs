//! The moon as an engraver would do it: in dots. Its seas and craters are
//! where they are on the real one.

use crate::{TAU, chance};

/// From one full moon to the next, in days.
pub const MONTH: f64 = 29.530_589;

/// Latitude, longitude (east is right), radius in degrees, and how dark.
const SEAS: [(f64, f64, f64, f64); 21] = [
    (33.0, -16.0, 18.5, 0.62), // Imbrium
    (28.0, 17.5, 11.5, 0.66),  // Serenitatis
    (9.0, 30.0, 13.0, 0.7),    // Tranquillitatis
    (2.0, 24.0, 7.0, 0.6),     //
    (17.0, 59.0, 8.0, 0.72),   // Crisium
    (-6.0, 51.0, 11.0, 0.55),  // Fecunditatis
    (-15.0, 35.0, 6.0, 0.55),  // Nectaris
    (-20.0, -16.0, 11.5, 0.5), // Nubium
    (-24.0, -39.0, 7.0, 0.66), // Humorum
    (-10.0, -23.0, 6.5, 0.5),  // Cognitum
    (7.0, -31.0, 10.0, 0.4),   // Insularum
    (13.0, 4.0, 4.5, 0.5),     // Vaporum
    (2.0, 1.0, 4.0, 0.4),      // Sinus Medii
    (20.0, -56.0, 15.0, 0.62), // Oceanus Procellarum
    (36.0, -58.0, 11.0, 0.56), //
    (3.0, -52.0, 13.0, 0.58),  //
    (-9.0, -44.0, 8.0, 0.5),   //
    (56.0, -28.0, 5.5, 0.42),  // Frigoris
    (58.0, -8.0, 5.5, 0.45),   //
    (57.0, 12.0, 5.5, 0.42),   //
    (53.0, 30.0, 5.0, 0.38),   //
];

/// Latitude, longitude, radius in degrees, and how far its rays reach.
const CRATERS: [(f64, f64, f64, f64); 26] = [
    (-43.3, -11.2, 1.6, 46.0), // Tycho
    (9.6, -20.1, 1.7, 13.0),   // Copernicus
    (8.1, -38.0, 0.9, 9.0),    // Kepler
    (23.7, -47.5, 1.0, 7.0),   // Aristarchus
    (16.1, 46.8, 0.8, 7.0),    // Proclus
    (-8.9, 61.0, 2.2, 8.0),    // Langrenus
    (51.6, -9.4, 1.7, 0.0),    // Plato
    (-58.8, -14.1, 3.8, 0.0),  // Clavius
    (-9.3, -1.9, 2.5, 0.0),    // Ptolemaeus
    (-13.4, -2.8, 1.9, 0.0),   // Alphonsus
    (-18.2, -1.9, 1.6, 0.0),   // Arzachel
    (-11.4, 26.4, 1.7, 0.0),   // Theophilus
    (-13.2, 24.0, 1.6, 0.0),   // Cyrillus
    (-18.0, 23.6, 1.6, 0.0),   // Catharina
    (-17.6, -40.1, 1.8, 0.0),  // Gassendi
    (-25.3, 60.4, 2.9, 0.0),   // Petavius
    (-41.1, 14.0, 2.0, 0.0),   // Maurolycus
    (-45.0, 32.0, 1.6, 0.0),   // Metius and its neighbours
    (-49.5, 0.0, 2.1, 0.0),    // Maginus
    (-32.7, -5.0, 2.2, 0.0),   // Regiomontanus, Walther
    (50.2, 17.4, 1.4, 0.0),    // Aristoteles
    (44.3, 16.3, 1.1, 0.0),    // Eudoxus
    (29.7, -4.0, 1.4, 0.0),    // Archimedes
    (31.8, 29.9, 1.6, 0.0),    // Posidonius
    (-51.9, -39.0, 3.0, 0.0),  // Schiller and its neighbours
    (46.7, 44.4, 1.5, 0.0),    // Atlas, Hercules
];

#[derive(Clone, Copy, Debug)]
pub struct Dot {
    /// On a disc of radius one, with north up.
    pub x: f64,
    pub y: f64,
    /// How bright the ground is, from 0 to 1.
    pub ground: f64,
    /// Which way the ground faces. `z` is towards the reader.
    pub faces: [f64; 3],
}

fn on_sphere(lat: f64, lon: f64) -> [f64; 3] {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    [lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos()]
}

/// The dots, spread evenly over the disc.
pub fn dots(count: usize) -> Vec<Dot> {
    let seas = SEAS.map(|(lat, lon, r, dark)| (on_sphere(lat, lon), r, dark));
    // The highlands are full of small ones that nobody knows by name.
    let small = (0..150).filter_map(|i| {
        let (lat, lon) = (
            (chance(i * 3 + 7) * 1.7 - 0.95).clamp(-1.0, 1.0).asin(),
            chance(i * 3 + 8) * 3.0 - 1.5,
        );
        let at = on_sphere(lat.to_degrees(), lon.to_degrees());
        let dry = seas.iter().all(|s| apart(s.0, at) > s.1);
        dry.then(|| (at, 0.7 + chance(i * 3 + 9) * 1.3, 0.0))
    });
    let craters: Vec<_> = CRATERS
        .iter()
        .map(|&(lat, lon, r, rays)| (on_sphere(lat, lon), r, rays))
        .chain(small)
        .collect();

    // Three neighbours at the same distance, and a hand that shakes a little.
    let gap = (TAU / 3.0_f64.sqrt() / count as f64).sqrt();
    let rows = (1.0 / (gap * 0.75_f64.sqrt())).ceil() as i32;
    let columns = (1.0 / gap).ceil() as i32 + 1;
    (-rows..=rows)
        .flat_map(|row| (-columns..=columns).map(move |column| (row, column)))
        .enumerate()
        .filter_map(|(i, (row, column))| {
            let shake = |n: usize| (chance(i * 2 + n) - 0.5) * 0.42;
            let odd = f64::from(row.rem_euclid(2)) / 2.0;
            let (x, y) = (
                (f64::from(column) + odd + shake(900)) * gap,
                (f64::from(row) * 0.75_f64.sqrt() + shake(901)) * gap,
            );
            let r = x.hypot(y);
            (r < 0.995).then_some((i, x, y, r))
        })
        .map(|(i, x, y, r)| {
            let here = [x, y, (1.0 - r * r).sqrt()];

            let mut dark = 0.0_f64;
            for &(at, size, depth) in &seas {
                let edge = size * (1.02 + 0.3 * coast(here));
                let inside = ((edge - apart(at, here)) / 3.0).clamp(0.0, 1.0);
                dark = dark.max(inside * depth);
            }
            let mut ground = 0.76 - dark * 0.72 + 0.1 * (chance(i + 70_000) - 0.5);
            let mut faces = here;
            for (n, &(at, size, rays)) in craters.iter().enumerate() {
                let far = apart(at, here);
                if rays > 0.0 && far < rays && far > size {
                    let turn = bearing(at, here);
                    let spokes = (turn * 11.0 + n as f64).sin() * (turn * 7.0 + 1.3).cos();
                    ground += spokes.max(0.0) * 0.5 * (1.0 - far / rays);
                    ground += (0.3 * (1.0 - far / (size * 4.0))).max(0.0);
                }
                if far < size * 1.35 {
                    // Up to the rim and down on the other side.
                    let slope = if far < size * 0.55 {
                        0.0
                    } else if far < size {
                        1.0
                    } else {
                        -0.7
                    };
                    for k in 0..3 {
                        faces[k] += slope * 0.55 * (at[k] - here[k]) / size.to_radians();
                    }
                    if slope < 0.0 {
                        ground += 0.12;
                    }
                }
            }
            let long = faces.iter().map(|f| f * f).sum::<f64>().sqrt();
            Dot {
                x,
                y: -y,
                ground: ground.clamp(0.08, 1.0),
                faces: faces.map(|f| f / long),
            }
        })
        .collect()
}

/// Lava does not flow in circles. From -1 to 1.
fn coast(p: [f64; 3]) -> f64 {
    let wave = |a: f64, b: f64, c: f64| (p[0] * a + p[1] * b + p[2] * c).sin();
    (wave(9.0, 4.0, 3.0)
        + wave(-5.0, 13.0, 1.0)
        + 0.7 * wave(23.0, -17.0, 8.0)
        + 0.5 * wave(-31.0, -37.0, 5.0))
        / 3.2
}

/// The angle between two directions, in degrees.
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    crate::dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
}

fn bearing(from: [f64; 3], to: [f64; 3]) -> f64 {
    (to[1] - from[1]).atan2(to[0] - from[0])
}

/// Where the sun stands, seen from the moon, so many days after a full one.
/// North of the equator, she is eaten from the right and comes back from there.
pub fn sun(days: f64) -> [f64; 3] {
    let a = days / MONTH * TAU;
    [-a.sin(), 0.0, a.cos()]
}

/// How much light a dot gives back, from 0 to 1.
pub fn light(dot: &Dot, sun: [f64; 3]) -> f64 {
    let z = (1.0 - dot.x * dot.x - dot.y * dot.y).max(0.0).sqrt();
    // The round ground decides about night, the slopes only about shades.
    let high = dot.x * sun[0] + z * sun[2];
    if high <= 0.0 {
        return 0.0;
    }
    // Dust throws light back to where it came from, so a full moon is as bright
    // at its edge as in its middle (Lommel and Seeliger).
    let steep = crate::dot(dot.faces, sun).max(0.0);
    let dust = (2.0 * steep / (steep + z.max(0.05))).min(1.25);
    (dot.ground * (high * 6.0).min(1.0) * dust).min(1.0)
}

/// How much of the disc is lit, from 0 to 1.
pub fn lit(days: f64) -> f64 {
    (1.0 + (days / MONTH * TAU).cos()) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_wanes_from_the_right_and_returns_from_there() {
        let dots = dots(4000);
        let sides = |days: f64| {
            let s = sun(days);
            let sum = |right: bool| -> f64 {
                dots.iter()
                    .filter(|d| (d.x > 0.0) == right)
                    .map(|d| light(d, s))
                    .sum()
            };
            (sum(false), sum(true))
        };
        let (left, right) = sides(7.4);
        assert!(left > 50.0 * right.max(0.1));
        let (left, right) = sides(MONTH - 7.4);
        assert!(right > 50.0 * left.max(0.1));
        let (left, right) = sides(MONTH / 2.0);
        assert!(left + right < 1.0);
    }

    #[test]
    fn half_a_month_after_full_she_is_gone() {
        assert!(lit(0.0) > 0.999 && lit(MONTH / 2.0) < 0.001);
        assert!((lit(MONTH / 4.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn seas_are_darker_than_highlands() {
        let dots = dots(8000);
        let around = |lat: f64, lon: f64| {
            let at = on_sphere(lat, lon);
            let near: Vec<f64> = dots
                .iter()
                .filter(|d| (d.x - at[0]).hypot(-d.y - at[1]) < 0.06)
                .map(|d| d.ground)
                .collect();
            near.iter().sum::<f64>() / near.len() as f64
        };
        assert!(around(17.0, 59.0) < 0.5);
        assert!(around(-35.0, 15.0) > 0.65);
    }
}
