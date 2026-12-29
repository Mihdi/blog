//! The composer.
//!
//! The means are those of Grieg's mountain king and of toy shops at night: low
//! plucked strings on tiptoe, a tune that is handed from one instrument to the
//! next, half steps that lead astray, a pace that grows with the danger, and
//! silences. The tune is our own. Every third time around, the bell plays it
//! backwards against itself, as a crab canon.
//!
//! `heat`, from 0 to 1, says how deep the visitor has fallen.

use crate::{Dice, Voice};

/// A rest.
const R: i8 = -99;
/// Everything is written in half steps above this D.
const HOME: i32 = 50;

/// Two bars creep up, two bars run and trip.
const TUNE: [[i8; 8]; 4] = [
    [0, R, 7, 6, R, 3, 0, R],
    [1, R, 8, 7, R, 4, 1, R],
    [0, 3, 6, 7, 11, R, 7, R],
    [8, 7, 6, R, -5, R, R, R],
];
/// Somebody answers from above. The last bar is one beat short.
const ANSWER: [[i8; 8]; 4] = [
    [R, R, 12, R, 11, 12, R, R],
    [R, R, 6, R, 5, 6, R, R],
    [15, 14, 13, 12, R, 11, R, R],
    [7, R, 8, R, R, R, R, R],
];
/// The chord under each of the eight bars, its lowest note first.
const CHORDS: [[i8; 4]; 8] = [
    [0, 3, 7, 14],
    [1, 4, 8, 13],
    [3, 7, 12, 14],
    [-5, 1, 5, 8],
    [5, 8, 12, 14],
    [6, 10, 13, 17],
    [-4, 3, 7, 12],
    [-5, 1, 5, 8],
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
    84.0 + 66.0 * heat.clamp(0.0, 1.0)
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
        // Between two rounds the house listens. The deeper, the shorter.
        let pause = if heat < 0.5 { 2 } else { 1 };
        let chord = CHORDS[if bar < 8 { bar } else { 0 }];
        let mut page = Page {
            notes: Vec::new(),
            dice: self.dice.clone(),
        };

        page.air(bar, &chord, heat);
        if bar < 8 {
            page.tune(self.round, bar, heat);
            page.steps(bar, &chord, heat);
        }
        let Page { notes, dice } = page;
        self.dice = dice;

        self.bar += 1;
        if self.bar >= 8 + pause {
            self.bar = 0;
            self.round += 1;
        }
        Bar {
            beats: if bar == 7 { 3.0 } else { 4.0 },
            scale: scale(&chord),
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
                .map(move |c| (i32::from(*c) + 12).rem_euclid(12) + 12 * octave)
        })
        .collect();
    tones.sort_unstable();
    tones.dedup();
    std::array::from_fn(|i| HOME + 12 + tones[i])
}

struct Page {
    notes: Vec<Note>,
    dice: Dice,
}

impl Page {
    fn put(&mut self, at: f64, voice: Voice, step: i32, loud: f64, side: f64) {
        // Nobody plays exactly on the beat or twice the same.
        let late = self.dice.roll() * 0.025;
        let loud = loud * (0.85 + 0.3 * self.dice.roll());
        self.notes.push(Note {
            at: at + late,
            voice,
            pitch: HOME + step,
            loud: loud.min(1.0),
            side,
        });
    }

    /// The room itself: strings that hardly move, and a drop now and then.
    fn air(&mut self, bar: usize, chord: &[i8; 4], heat: f64) {
        if bar.is_multiple_of(2) || bar == 7 {
            for (i, step) in [chord[0], chord[1], chord[2]].into_iter().enumerate() {
                let side = i as f64 * 0.6 - 0.6;
                self.put(
                    0.0,
                    Voice::Strings,
                    i32::from(step),
                    0.30 + 0.15 * heat,
                    side,
                );
            }
        }
        if bar >= 8 || self.dice.roll() < 0.2 {
            let step = chord[(self.dice.roll() * 3.99) as usize];
            let at = (self.dice.roll() * 7.0).floor() / 2.0;
            let side = self.dice.noise() * 0.9;
            self.put(at, Voice::Bell, i32::from(step) + 24, 0.2, side);
        }
        if bar == 8 {
            // Somebody up there has noticed.
            self.put(1.5, Voice::Coo, 19, 0.32, 0.7);
        }
        if bar == 9 {
            self.put(2.0, Voice::Coo, 12, 0.26, -0.7);
        }
    }

    fn tune(&mut self, round: usize, bar: usize, heat: f64) {
        let (lead, up, side) = match round % 4 {
            0 => (Voice::Pluck, 0, -0.25),
            1 => (Voice::Bassoon, 0, 0.3),
            2 => (Voice::Pluck, 0, -0.25),
            _ => (Voice::Clarinet, 12, 0.2),
        };
        let line = if bar < 4 { TUNE[bar] } else { ANSWER[bar - 4] };
        for (i, step) in line.into_iter().enumerate().filter(|(_, s)| *s != R) {
            let (at, step) = (i as f64 / 2.0, i32::from(step));
            // The first and the last note of a gesture lean.
            let loud = if i == 0 { 0.75 } else { 0.58 };
            if bar < 4 {
                self.put(at, lead, step + up, loud, side);
                if heat > 0.7 {
                    self.put(at, Voice::Pluck, step + 12, 0.4, 0.5);
                }
            } else {
                self.put(at, Voice::Bell, step + 12, 0.42, 0.45);
                if round % 4 == 3 || heat > 0.55 {
                    self.put(at, Voice::Clarinet, step, 0.34, -0.4);
                }
            }
        }
        // One bar later, somebody else has the same idea.
        if round % 4 == 1 && (1..5).contains(&bar) {
            for (i, step) in TUNE[bar - 1].into_iter().enumerate() {
                if step != R && i % 2 == 0 {
                    // Bent to the chord, or the two would quarrel.
                    let step = nearest(&CHORDS[bar], i32::from(step));
                    self.put(i as f64 / 2.0 + 0.25, Voice::Pluck, step + 12, 0.34, 0.6);
                }
            }
        }
        // The crab: from the last note to the first.
        if round % 4 == 2 && bar < 4 {
            for (i, step) in TUNE[3 - bar].into_iter().rev().enumerate() {
                if step != R {
                    let step = nearest(&CHORDS[bar], i32::from(step));
                    self.put(i as f64 / 2.0, Voice::Bell, step + 24, 0.26, 0.6);
                }
            }
        }
    }

    /// Feet, and whatever follows them.
    fn steps(&mut self, bar: usize, chord: &[i8; 4], heat: f64) {
        let low = i32::from(chord[0]) - if chord[0] > 4 { 24 } else { 12 };
        self.put(0.0, Voice::Pluck, low, 0.6, -0.1);
        if bar == 7 {
            // It trips, and holds its breath.
            self.put(1.5, Voice::Knock, 14, 0.3, 0.3);
            if heat > 0.5 {
                self.put(2.5, Voice::Drum, -12, 0.5, 0.0);
            }
            return;
        }
        if heat > 0.12 {
            self.put(2.0, Voice::Pluck, low + 7, 0.42, -0.1);
        }
        if heat > 0.3 {
            for at in [1.0, 3.0] {
                for step in &chord[1..3] {
                    self.put(at, Voice::Pluck, i32::from(*step), 0.24, 0.35);
                }
            }
        }
        if heat > 0.5 {
            for i in 0..4 {
                let loud = if i % 2 == 0 { 0.1 } else { 0.2 };
                self.put(f64::from(i) + 0.5, Voice::Knock, 14 + i % 2 * 5, loud, -0.6);
            }
        }
        if heat > 0.65 {
            self.put(0.0, Voice::Drum, -12, 0.5, 0.0);
            self.put(0.0, Voice::Bassoon, low + 12, 0.36, 0.3);
            self.put(2.0, Voice::Bassoon, low + 19, 0.3, 0.3);
        }
        if heat > 0.85 {
            for i in 0..8 {
                let step = chord[[0, 2, 1, 2][i % 4]];
                self.put(
                    i as f64 / 2.0 + 0.25,
                    Voice::Pluck,
                    i32::from(step) + 12,
                    0.2,
                    0.7,
                );
            }
            self.put(3.5, Voice::Drum, -5, 0.4, 0.0);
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
