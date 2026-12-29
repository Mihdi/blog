//! The composer.
//!
//! A wheel that turns. A bar has seven steps, and the harp walks through them
//! as one draws a star with seven points: always three ahead, until every point
//! was touched once. Above it goes a slow tune in a bright mode. Each round
//! starts a major third lower than the one before, and behind the third door is
//! the first key again. Every fourth round a bell plays the tune backwards
//! against itself, as a crab canon.
//!
//! `heat`, from 0 to 1, says how deep the visitor has fallen.

use crate::{Dice, Voice};

/// A rest.
const R: i8 = -99;
/// Everything is written in half steps above this D.
const HOME: i32 = 50;
/// Steps in a bar. Two of them are one beat.
const POINTS: usize = 7;
/// Three thirds make an octave, so the way down leads back to the start.
const KEYS: [i32; 3] = [0, -4, 4];

/// Two bars open, two bars look around.
const TUNE: [[i8; POINTS]; 4] = [
    [7, R, 11, R, 14, R, R],
    [12, R, 9, R, 6, R, R],
    [7, R, 9, R, 11, R, 16],
    [14, R, 12, R, 9, R, R],
];
/// The light changes, and the last two notes already belong to the next key.
const ANSWER: [[i8; POINTS]; 4] = [
    [15, R, 12, R, 7, R, R],
    [14, R, 9, R, 5, R, 9],
    [11, R, R, R, 7, R, 6],
    [8, R, 10, R, R, R, R],
];
/// The chord under each of the eight bars, the note of the bass first.
const CHORDS: [[i8; 4]; 8] = [
    [0, 4, 7, 14],
    [0, 2, 6, 9],
    [4, 7, 11, 14],
    [-3, 0, 4, 7],
    [-4, 0, 3, 7],
    [-2, 2, 5, 9],
    [0, 4, 7, 11],
    [3, 8, 10, 15],
];

#[derive(Clone, Copy, Debug)]
pub struct Note {
    /// In beats from the start of its bar.
    pub at: f64,
    pub voice: Voice,
    /// As in MIDI: 69 is the A of 440 Hz.
    pub pitch: i32,
    /// From 0 to 1.
    pub loud: f64,
    /// From -1, left, to 1, right.
    pub side: f64,
}

pub struct Bar {
    pub beats: f64,
    /// Notes that go with this bar, from low to high, for whoever joins in.
    pub scale: [i32; 10],
    pub notes: Vec<Note>,
}

/// Beats per minute.
pub fn tempo(heat: f64) -> f64 {
    66.0 + 36.0 * heat.clamp(0.0, 1.0)
}

pub struct Piece {
    round: usize,
    bar: usize,
    dice: Dice,
}

impl Default for Piece {
    fn default() -> Self {
        Self::new()
    }
}

impl Piece {
    pub fn new() -> Self {
        Self {
            round: 0,
            bar: 0,
            dice: Dice(0x02F6_E2B1),
        }
    }

    /// Writes the next bar.
    pub fn bar(&mut self, heat: f64) -> Bar {
        let heat = heat.clamp(0.0, 1.0);
        let bar = self.bar;
        // Between two rounds the wheel turns alone. The deeper, the shorter.
        let pause = if heat < 0.5 { 2 } else { 1 };
        // It already does so in the key of the round that comes next.
        let key = KEYS[(self.round + usize::from(bar >= 8)) % KEYS.len()];
        let chord = CHORDS[if bar < 8 { bar } else { 0 }];
        let mut page = Page {
            notes: Vec::new(),
            dice: self.dice.clone(),
            key,
        };

        page.air(bar, &chord, heat);
        page.star(bar, &chord, heat);
        if bar < 8 {
            page.tune(self.round, bar, heat);
        }
        let Page { notes, dice, .. } = page;
        self.dice = dice;

        self.bar += 1;
        if self.bar >= 8 + pause {
            self.bar = 0;
            self.round += 1;
        }
        Bar {
            beats: POINTS as f64 / 2.0,
            scale: scale(&chord).map(|step| HOME + key + 12 + step),
            notes,
        }
    }
}

/// The chord over and over, upwards.
fn scale(chord: &[i8; 4]) -> [i32; 10] {
    let mut tones: Vec<i32> = (0..5)
        .flat_map(|octave| {
            chord
                .iter()
                .map(move |c| i32::from(*c).rem_euclid(12) + 12 * octave)
        })
        .collect();
    tones.sort_unstable();
    tones.dedup();
    std::array::from_fn(|i| tones[i])
}

struct Page {
    notes: Vec<Note>,
    dice: Dice,
    key: i32,
}

impl Page {
    fn put(&mut self, at: f64, voice: Voice, step: i32, loud: f64, side: f64) {
        // Nobody plays exactly on the beat or twice the same.
        let late = self.dice.roll() * 0.02;
        let loud = loud * (0.85 + 0.3 * self.dice.roll());
        self.notes.push(Note {
            at: at + late,
            voice,
            pitch: HOME + self.key + step,
            loud: loud.min(1.0),
            side,
        });
    }

    /// The room itself: held notes, and a spark now and then.
    fn air(&mut self, bar: usize, chord: &[i8; 4], heat: f64) {
        for (i, step) in chord[..3].iter().enumerate() {
            let side = i as f64 * 0.6 - 0.6;
            let step = i32::from(*step);
            self.put(0.0, Voice::Strings, step, 0.34 + 0.16 * heat, side);
        }
        if bar >= 8 || self.dice.roll() < 0.25 {
            let step = chord[(self.dice.roll() * 3.99) as usize];
            let at = (self.dice.roll() * 6.99).floor() / 2.0;
            let side = self.dice.noise() * 0.9;
            self.put(at, Voice::Bell, i32::from(step) + 24, 0.2, side);
        }
        // Something large has gone round once.
        if bar == 0 || (bar == 4 && heat > 0.5) {
            let low = i32::from(chord[0]) - 12;
            self.put(0.0, Voice::Toll, low, 0.45 + 0.3 * heat, 0.0);
        }
        if bar == 8 {
            self.put(1.0, Voice::Choir, 7, 0.4, 0.5);
            self.put(1.0, Voice::Choir, 14, 0.3, -0.5);
        }
    }

    /// The harp, and the wheel work behind it.
    fn star(&mut self, bar: usize, chord: &[i8; 4], heat: f64) {
        let ring = scale(chord);
        let low = i32::from(chord[0]);
        self.put(0.0, Voice::Harp, low - 12, 0.55, -0.1);
        if heat > 0.2 && bar < 8 {
            self.put(2.0, Voice::Harp, low, 0.36, -0.1);
        }
        for i in 0..POINTS {
            let point = i * 3 % POINTS;
            let at = i as f64 / 2.0;
            // The first point rests on the bass. A calm wheel skips two more.
            let skipped = i == 0 || (heat < 0.15 && (i == 3 || i == 6));
            if !skipped {
                let loud = if i % 2 == 0 { 0.32 } else { 0.25 };
                let side = point as f64 / 6.0 - 0.5;
                self.put(at, Voice::Harp, ring[point], loud + 0.08 * heat, side);
            }
            // Deeper down a second star turns against the first.
            if heat > 0.6 && bar < 8 {
                let back = ring[(POINTS - point) % POINTS];
                self.put(at + 0.25, Voice::Harp, back + 12, 0.2, 0.6);
            }
            if heat > 0.4 {
                let loud = if [0, 2, 4].contains(&i) { 0.2 } else { 0.1 };
                self.put(at, Voice::Tick, 36 + (i as i32 % 2) * 5, loud, -0.6);
            }
        }
    }

    fn tune(&mut self, round: usize, bar: usize, heat: f64) {
        let (lead, side) = match round % 4 {
            0 | 3 => (Voice::Glass, -0.2),
            1 => (Voice::Choir, 0.2),
            _ => (Voice::Bell, -0.2),
        };
        let line = if bar < 4 { TUNE[bar] } else { ANSWER[bar - 4] };
        for (i, step) in line.into_iter().enumerate().filter(|(_, s)| *s != R) {
            let (at, step) = (i as f64 / 2.0, i32::from(step));
            // The first note of a gesture leans.
            let loud = if i == 0 { 0.72 } else { 0.58 };
            // Voices sing where voices can.
            let up = if lead == Voice::Choir { 0 } else { 12 };
            self.put(at, lead, step + up, loud, side);
            if bar >= 4 && lead != Voice::Bell {
                self.put(at, Voice::Bell, step + 12, 0.3, 0.45);
            }
            if heat > 0.7 && lead != Voice::Choir && i % 4 == 0 {
                self.put(at, Voice::Choir, step, 0.42, 0.4);
            }
        }
        // The crab: from the last note to the first.
        if round % 4 == 3 && bar < 4 {
            for (i, step) in TUNE[3 - bar].into_iter().rev().enumerate() {
                if step != R {
                    // Bent to the chord, or the two would quarrel.
                    let step = nearest(&CHORDS[bar], i32::from(step));
                    self.put(i as f64 / 2.0, Voice::Bell, step + 24, 0.3, 0.6);
                }
            }
        }
    }
}

/// The note of the chord, in any octave, that is closest to `step`.
fn nearest(chord: &[i8; 4], step: i32) -> i32 {
    (step - 6..=step + 6)
        .filter(|s| chord.iter().any(|c| (s - i32::from(*c)) % 12 == 0))
        .min_by_key(|s| (s - step).abs())
        .unwrap_or(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_grows_with_the_depth_and_never_ends() {
        let count = |heat| {
            let mut piece = Piece::new();
            (0..200).map(|_| piece.bar(heat).notes.len()).sum::<usize>()
        };
        assert!(count(0.0) * 2 < count(1.0));
        assert!(tempo(0.0) < tempo(1.0));
    }

    #[test]
    fn the_harp_touches_every_point_and_three_keys_lead_home() {
        let mut points: Vec<_> = (0..POINTS).map(|i| i * 3 % POINTS).collect();
        points.sort_unstable();
        assert!(points.into_iter().eq(0..POINTS));
        for i in 0..KEYS.len() {
            let down = KEYS[i] - KEYS[(i + 1) % KEYS.len()];
            assert_eq!(down.rem_euclid(12), 4);
        }
    }

    #[test]
    fn notes_stay_in_their_bar_and_in_reach() {
        let mut piece = Piece::new();
        for n in 0..200 {
            let bar = piece.bar(f64::from(n % 11) / 10.0);
            for note in bar.notes {
                assert!(note.at >= 0.0 && note.at < bar.beats + 0.05, "{note:?}");
                assert!((26..=96).contains(&note.pitch), "{note:?}");
                assert!(note.loud > 0.0 && note.side.abs() <= 1.0, "{note:?}");
            }
            assert!(bar.scale.is_sorted());
        }
    }
}
