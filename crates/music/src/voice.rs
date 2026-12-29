//! The orchestra. Each instrument is a few lines of arithmetic.

use crate::Dice;
use std::f64::consts::TAU;

/// Samples per second.
pub const RATE: u32 = 44_100;
const RATE_F: f64 = RATE as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    /// A plucked cello or viola.
    Pluck,
    /// Short and a little pompous.
    Bassoon,
    Clarinet,
    /// Between a celesta and a music box.
    Bell,
    /// Hollow, and ends as a question.
    Coo,
    /// Many bows, far away, for a bar or two.
    Strings,
    /// A knuckle on wood.
    Knock,
    /// A soft, low drum.
    Drum,
}

impl Voice {
    /// One note. `pitch` is as in MIDI, and no sample is beyond -1 and 1.
    pub fn play(self, pitch: i32) -> Vec<f32> {
        let f = 440.0 * 2f64.powf(f64::from(pitch - 69) / 12.0);
        let mut out = match self {
            Self::Pluck => pluck(f, pitch),
            Self::Bassoon => reed(f, 0.34, |h| {
                formant(f * h, 480.0, 220.0) + 0.35 * formant(f * h, 1150.0, 300.0) + 0.12 / h
            }),
            Self::Clarinet => reed(f, 0.42, |h| {
                let odd = if h as i32 % 2 == 1 { 1.0 } else { 0.12 };
                odd / h.powf(1.25)
            }),
            Self::Bell => bell(f),
            Self::Coo => coo(f),
            Self::Strings => strings(f, pitch),
            Self::Knock => knock(f),
            Self::Drum => drum(f),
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
fn pluck(f: f64, pitch: i32) -> Vec<f64> {
    let mut out = vec![0.0; samples((1.9 - f / 900.0).max(0.7))];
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
    // Plucked at a fifth of its length.
    let bridge = len / 5;
    let line_was = line.clone();
    for i in 0..len {
        line[i] -= 0.8 * line_was[(i + len - bridge) % len];
    }

    // Down to a thousandth after this long.
    let ring = (1.7 - f / 700.0).max(0.5);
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
    for (middle, sharpness, share) in [(110.0, 5.0, 0.5), (230.0, 6.0, 0.4), (460.0, 5.0, 0.3)] {
        resonate(&dry, &mut out, middle, sharpness, share);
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

/// A short breath through a reed. The higher parts speak later and stop first.
fn reed(f: f64, seconds: f64, colour: impl Fn(f64) -> f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(seconds + 0.12)];
    for h in 1..=16 {
        let h = f64::from(h);
        if f * h > 3800.0 {
            break;
        }
        let late = 0.012 + 0.0025 * h;
        sine(&mut out, f * h, h, |t| {
            let start = 1.0 - (-t / late).exp();
            let body = 0.55 + 0.45 * (-t / 0.09).exp();
            let stop = 1.0 / (1.0 + ((t - seconds) * (70.0 + 6.0 * h)).exp());
            colour(h) * start * body * stop
        });
    }
    out
}

fn bell(f: f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(2.2)];
    // A bar on a wooden box. It has no use for whole numbers.
    for (ratio, share, ring) in [
        (1.0, 1.0, 0.62),
        (2.003, 0.12, 0.40),
        (3.93, 0.13, 0.13),
        (6.7, 0.03, 0.05),
    ] {
        let ring = ring * (700.0 / f).powf(0.35);
        sine(&mut out, f * ratio, 0.0, |t| {
            share * (1.0 - (-t / 0.002).exp()) * (-t / ring).exp()
        });
    }
    out
}

fn coo(f: f64) -> Vec<f64> {
    let seconds = 0.62;
    let mut dice = Dice(0xC00);
    let (mut phase, mut breath) = (0.0, 0.0);
    (0..samples(seconds))
        .map(|i| {
            let t = i as f64 / RATE_F / seconds;
            // It sinks a little, then it asks.
            let bend = -0.7 * (t * 5.0).min(1.0) * (1.0 - t) + 4.0 * (t - 0.45).max(0.0);
            phase += TAU * f * 2f64.powf(bend / 12.0) / RATE_F;
            breath += (dice.noise() - breath) * 0.08;
            let shape = (t * 14.0).min(1.0) * (1.0 - t).powf(0.7);
            (phase.sin() + 0.09 * (2.0 * phase).sin() + 0.25 * breath) * shape
        })
        .collect()
}

fn strings(f: f64, pitch: i32) -> Vec<f64> {
    let seconds = 6.5;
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
                let rise = (t / 1.8).min(1.0);
                let sink = ((seconds - t) / 3.0).min(1.0);
                // A triangle wave is enough of a swell.
                let turn = ((t * slow + start) % 1.0 - 0.5).abs() * 2.0;
                share * rise * rise * sink * sink * (0.6 + 0.4 * turn)
            });
        }
    }
    out
}

fn knock(f: f64) -> Vec<f64> {
    let mut out = vec![0.0; samples(0.22)];
    for (ratio, share, ring) in [(1.0, 1.0, 0.028), (2.41, 0.5, 0.014), (4.2, 0.2, 0.006)] {
        sine(&mut out, f * 2.0 * ratio, 0.0, |t| {
            share * (1.0 - (-t / 0.0008).exp()) * (-t / ring).exp()
        });
    }
    out
}

fn drum(f: f64) -> Vec<f64> {
    let mut phase = 0.0;
    (0..samples(0.9))
        .map(|i| {
            let t = i as f64 / RATE_F;
            phase += TAU * f * (1.0 + 0.5 * (-t / 0.03).exp()) / RATE_F;
            phase.sin() * (1.0 - (-t / 0.004).exp()) * (-t / 0.2).exp()
        })
        .collect()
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

    const ALL: [Voice; 8] = [
        Voice::Pluck,
        Voice::Bassoon,
        Voice::Clarinet,
        Voice::Bell,
        Voice::Coo,
        Voice::Strings,
        Voice::Knock,
        Voice::Drum,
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
        for voice in [Voice::Pluck, Voice::Bassoon, Voice::Clarinet, Voice::Bell] {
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
