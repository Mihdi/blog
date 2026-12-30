//! The orchestra. Each instrument is a few lines of arithmetic.

use crate::Dice;
use std::f64::consts::TAU;

/// Samples per second.
pub const RATE: u32 = 44_100;
const RATE_F: f64 = RATE as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    /// Plucked, and left to ring.
    Harp,
    /// A wet finger on the rim of a glass.
    Glass,
    /// A few people, far away, on one vowel.
    Choir,
    /// Between a celesta and a music box.
    Bell,
    /// Many bows, for a bar or two.
    Strings,
    /// A large bell. Most of them have a minor third in them and mourn. This
    /// one was cast with a major third.
    Toll,
    /// One tooth of a small wheel.
    Tick,
}

impl Voice {
    /// One note. `pitch` is as in MIDI, and no sample is beyond -1 and 1.
    pub fn play(self, pitch: i32) -> Vec<f32> {
        let f = 440.0 * 2f64.powf(f64::from(pitch - 69) / 12.0);
        let mut out = match self {
            Self::Harp => harp(f, pitch),
            Self::Glass => glass(f),
            Self::Choir => choir(f, pitch),
            Self::Bell => bell(f),
            Self::Strings => strings(f, pitch),
            Self::Toll => toll(f),
            Self::Tick => tick(f),
        };
        // No clicks at either end, and the same peak for everybody.
        for (i, x) in out.iter_mut().take(66).enumerate() {
            *x *= i as f64 / 66.0;
        }
        let n = out.len();
        let fade = (n / 8).min(2000);
        for (i, x) in out[n - fade..].iter_mut().enumerate() {
            *x *= 1.0 - i as f64 / fade as f64;
        }
        let peak = out.iter().fold(1e-9, |p: f64, x| p.max(x.abs()));
        out.iter().map(|x| (x / peak * 0.9) as f32).collect()
    }

    /// How loud it is among the others, and how much of it goes to the hall.
    pub fn seat(self) -> (f64, f64) {
        match self {
            Self::Harp => (0.62, 0.55),
            Self::Glass => (0.16, 0.70),
            Self::Choir => (0.17, 0.80),
            Self::Bell => (0.22, 0.80),
            Self::Strings => (0.13, 0.45),
            Self::Toll => (0.27, 0.42),
            Self::Tick => (0.32, 0.60),
        }
    }
}

fn samples(seconds: f64) -> usize {
    (seconds * RATE_F) as usize
}

fn formant(f: f64, middle: f64, width: f64) -> f64 {
    (-((f - middle) / width).powi(2)).exp()
}

/// Adds a sine that starts at `phase`. `shape` is its loudness over time.
fn sine(out: &mut [f64], f: f64, phase: f64, shape: impl Fn(f64) -> f64) {
    if f > RATE_F * 0.45 {
        return;
    }
    // Each sample follows from the two before it, which is far cheaper than sin.
    let w = TAU * f / RATE_F;
    let k = 2.0 * w.cos();
    let (mut before, mut now) = ((phase - w).sin(), phase.sin());
    for (i, x) in out.iter_mut().enumerate() {
        *x += now * shape(i as f64 / RATE_F);
        (before, now) = (now, k * now - before);
    }
}

/// A string: noise that runs around in a loop and loses its edge (Karplus and
/// Strong), heard through a wooden body.
fn harp(f: f64, pitch: i32) -> Vec<f64> {
    let mut out = vec![0.0; samples((2.8 - f / 700.0).max(1.1))];
    let period = RATE_F / f;
    // The averaging below delays by half a sample.
    let whole = (period - 0.6).floor();
    let part = period - 0.5 - whole;
    let tune = (1.0 - part) / (1.0 + part);
    let len = whole as usize;

    // A finger is soft: it takes the edge off the noise twice.
    let mut dice = Dice(0x9E37 + pitch as u32);
    let mut line = vec![0.0; len];
    let soft = (0.16 + f / 2600.0).min(0.6);
    let (mut a, mut b) = (0.0, 0.0);
    for _ in 0..2 {
        for x in &mut line {
            a += (dice.noise() - a) * soft;
            b += (a - b) * soft;
            *x = b;
        }
    }
    let middle = line.iter().sum::<f64>() / len as f64;
    line.iter_mut().for_each(|x| *x -= middle);
    // Plucked near its middle, where the sound is round.
    let bridge = len * 2 / 5;
    let line_was = line.clone();
    for i in 0..len {
        line[i] -= 0.8 * line_was[(i + len - bridge) % len];
    }

    // Down to a thousandth after this long.
    let ring = (3.4 - f / 500.0).max(1.2);
    let loss = 10f64.powf(-3.0 / (f * ring));
    let (mut last, mut tuned, mut fed) = (0.0, 0.0, 0.0);
    for (i, x) in out.iter_mut().enumerate() {
        let at = i % len;
        let y = line[at];
        *x = y;
        let mean = (y + last) * 0.5 * loss;
        last = y;
        tuned = tune * (mean - tuned) + fed;
        fed = mean;
        line[at] = tuned;
    }
    let dry = out.clone();
    for (middle, sharpness, share) in [(160.0, 4.0, 0.35), (330.0, 4.0, 0.25)] {
        resonate(&dry, &mut out, middle, sharpness, share);
    }
    // The flesh of a finger and not a hammer.
    for (i, x) in out.iter_mut().take(samples(0.06)).enumerate() {
        *x *= 1.0 - (-(i as f64) / RATE_F / 0.009).exp();
    }
    out
}

/// Adds what of `dry` lies around `f`.
fn resonate(dry: &[f64], out: &mut [f64], f: f64, sharpness: f64, share: f64) {
    let w = TAU * f / RATE_F;
    let alpha = w.sin() / (2.0 * sharpness);
    let a0 = 1.0 + alpha;
    let (b, a1, a2) = (alpha / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for (x, o) in dry.iter().zip(out) {
        let y = b * (x - x2) - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, *x, y1, y);
        *o += y * share;
    }
}

/// It takes a moment to speak, and trembles against its neighbour.
fn glass(f: f64) -> Vec<f64> {
    let seconds = 2.4;
    let mut out = vec![0.0; samples(seconds)];
    for (ratio, share, late) in [
        (1.0, 1.0, 0.07),
        (1.0022, 0.45, 0.16),
        (2.0, 0.10, 0.05),
        (3.01, 0.05, 0.03),
    ] {
        sine(&mut out, f * ratio, 0.0, |t| {
            let fall = ((seconds - t) / 1.9).min(1.0);
            share * (1.0 - (-t / late).exp()) * fall * fall
        });
    }
    out
}

/// Between "oo" and "ah".
fn choir(f: f64, pitch: i32) -> Vec<f64> {
    let seconds = 3.0;
    let mut out = vec![0.0; samples(seconds)];
    let mut dice = Dice(0xC401 + pitch as u32);
    for cents in [-7.0, 0.0, 6.0] {
        let f = f * 2f64.powf(cents / 1200.0);
        let (slow, start) = (0.5 + 0.4 * dice.roll(), dice.roll());
        for h in 1..=9 {
            let h = f64::from(h);
            let share = (formant(f * h, 520.0, 260.0)
                + 0.30 * formant(f * h, 950.0, 220.0)
                + 0.05 * formant(f * h, 2700.0, 400.0)
                + 0.25 / h)
                / h.sqrt();
            if share < 0.01 {
                continue;
            }
            sine(&mut out, f * h, dice.roll() * TAU, |t| {
                let rise = (t / 0.28).min(1.0);
                let sink = ((seconds - t) / 1.7).min(1.0);
                let turn = ((t * slow + start) % 1.0 - 0.5).abs() * 2.0;
                share * rise * rise * sink * sink * (0.7 + 0.3 * turn)
            });
        }
    }
    out
}

fn bell(f: f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(2.8)];
    // A bar on a wooden box. It has no use for whole numbers.
    for (ratio, share, ring) in [
        (1.0, 1.0, 0.95),
        (2.003, 0.14, 0.60),
        (3.0, 0.05, 0.30),
        (3.93, 0.07, 0.12),
    ] {
        let ring = ring * (700.0 / f).powf(0.35);
        sine(&mut out, f * ratio, 0.0, |t| {
            share * (1.0 - (-t / 0.002).exp()) * (-t / ring).exp()
        });
    }
    out
}

fn strings(f: f64, pitch: i32) -> Vec<f64> {
    let seconds = 7.6;
    let mut out = vec![0.0; samples(seconds)];
    let mut dice = Dice(0x57A1 + pitch as u32);
    for player in 0..4 {
        let apart = 2f64.powf((f64::from(player) - 1.5) * 4.0 / 1200.0);
        let (slow, start) = (0.13 + 0.11 * dice.roll(), dice.roll() * TAU);
        for h in 1..=7 {
            let h = f64::from(h);
            let share = 1.0 / h / (1.0 + (f * h / 750.0).powi(2));
            if share < 0.004 {
                break;
            }
            sine(&mut out, f * apart * h, dice.roll() * TAU, |t| {
                let rise = (t / 2.4).min(1.0);
                let sink = ((seconds - t) / 3.4).min(1.0);
                // A triangle wave is enough of a swell.
                let turn = ((t * slow + start) % 1.0 - 0.5).abs() * 2.0;
                share * rise * rise * sink * sink * (0.6 + 0.4 * turn)
            });
        }
    }
    out
}

fn toll(f: f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(4.5)];
    for (ratio, share, ring) in [
        (1.0, 0.7, 1.5),
        (2.0, 1.0, 1.1),
        (2.003, 0.4, 1.3),
        (2.5, 0.28, 0.8),
        (3.0, 0.25, 0.6),
        (4.0, 0.3, 0.5),
        (5.33, 0.08, 0.25),
    ] {
        sine(&mut out, f * ratio, 0.0, |t| {
            share * (1.0 - (-t / 0.006).exp()) * (-t / ring).exp()
        });
    }
    out
}

fn tick(f: f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(0.12)];
    for (ratio, share, ring) in [(2.0, 1.0, 0.012), (5.4, 0.5, 0.006), (8.9, 0.2, 0.003)] {
        sine(&mut out, f * ratio, 0.0, |t| {
            share * (1.0 - (-t / 0.0006).exp()) * (-t / ring).exp()
        });
    }
    out
}

/// How a large hall of stone answers a clap, for the left ear and the right, at
/// `rate` samples per second.
pub fn hall(rate: f64) -> [Vec<f32>; 2] {
    [0xBEE5, 0xFACE].map(|seed| {
        let mut dice = Dice(seed);
        let mut dull = 0.0;
        let mut out: Vec<f64> = (0..(3.4 * rate) as usize)
            .map(|i| {
                let t = i as f64 / rate;
                // Stone keeps the low notes and swallows the high ones.
                let bright = (0.34 * (-t / 0.7).exp() + 0.035) * RATE_F / rate;
                dull += (dice.noise() - dull) * bright;
                let start = ((t - 0.018) / 0.03).clamp(0.0, 1.0);
                dull * start * (-t / 0.62).exp() / bright.sqrt()
            })
            .collect();
        let n = out.len();
        for (i, x) in out[n - 4000..].iter_mut().enumerate() {
            *x *= 1.0 - i as f64 / 4000.0;
        }
        // As loud as what comes in.
        let energy = out.iter().map(|x| x * x).sum::<f64>().sqrt();
        out.iter().map(|x| (x / energy) as f32).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Voice; 7] = [
        Voice::Harp,
        Voice::Glass,
        Voice::Choir,
        Voice::Bell,
        Voice::Strings,
        Voice::Toll,
        Voice::Tick,
    ];

    /// How much of `f` is in the sound.
    fn power(x: &[f32], f: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, x) in x.iter().enumerate() {
            let (s, c) = (TAU * f * i as f64 / RATE_F).sin_cos();
            re += f64::from(*x) * c;
            im += f64::from(*x) * s;
        }
        re.hypot(im)
    }

    #[test]
    fn nobody_shouts_or_clicks() {
        for voice in ALL {
            for pitch in [26, 38, 50, 62, 74, 86, 96] {
                let x = voice.play(pitch);
                assert!(
                    x.iter().all(|x| x.is_finite() && x.abs() <= 0.91),
                    "{voice:?} {pitch}"
                );
                assert!(
                    x[0].abs() < 0.01 && x[x.len() - 1].abs() < 0.01,
                    "{voice:?}"
                );
            }
        }
    }

    #[test]
    fn the_hall_is_as_long_and_as_loud_for_every_sound_card() {
        for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for ear in hall(rate) {
                assert_eq!(ear.len(), (3.4 * rate) as usize);
                let energy: f32 = ear.iter().map(|x| x * x).sum();
                assert!((energy - 1.0).abs() < 0.01, "{rate}: {energy}");
            }
        }
    }

    #[test]
    fn everybody_is_in_tune() {
        for voice in [Voice::Harp, Voice::Glass, Voice::Choir, Voice::Bell] {
            for pitch in [38, 45, 50, 57, 62, 69, 74, 81] {
                let x = voice.play(pitch);
                let f = 440.0 * 2f64.powf(f64::from(pitch - 69) / 12.0);
                // The strongest place near the note is the note, within 8 cents.
                let cents = (-30..=30)
                    .map(|c| c * 2)
                    .max_by(|a, b| {
                        let at = |c: i32| power(&x, f * 2f64.powf(f64::from(c) / 1200.0));
                        at(*a).total_cmp(&at(*b))
                    })
                    .unwrap();
                assert!(cents.abs() <= 8, "{voice:?} {pitch}: {cents} cents");
            }
        }
    }
}
