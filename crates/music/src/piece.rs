//! The composer.
//!
//! Music for a room in which nothing is about to happen. There is no beat that
//! one could count: a harp lets a few notes fall, slower and slower, and waits. A
//! tune of a dozen notes comes back every other time, and leaves whole bars empty.
//! Nothing here ever gets faster, louder or denser, however deep the visitor
//! falls. Only the voice of the tune changes, from glass to people.
//!
//! Each round starts a major third higher than the one before, and the third step
//! leads to the first key again.

use crate::{Dice, Voice};

/// Everything is written in half steps above this D.
const HOME: i32 = 50;
/// Three thirds make an octave, so the way up leads back to the start.
const KEYS: [i32; 3] = [0, 4, -4];
const BEATS: f64 = 4.0;
/// Beats per minute, slower than a heart at rest.
pub const TEMPO: f64 = 50.0;

/// When, in beats, and which note. None of them is on a grid.
const TUNE: [&[(f64, i32)]; 8] = [
    &[(0.3, 7), (1.6, 11), (2.5, 14)],
    &[(0.2, 12), (2.2, 9)],
    &[],
    &[(0.4, 14), (1.3, 12), (2.9, 9)],
    &[(0.2, 15), (2.4, 12)],
    &[(0.5, 14), (1.7, 9)],
    &[(0.2, 11), (2.1, 7)],
    &[],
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

    /// Writes the next bar. `depth`, from 0 to 1, says how far the visitor has
    /// fallen.
    pub fn bar(&mut self, depth: f64) -> Bar {
        let (round, bar) = (self.round, self.bar);
        let key = KEYS[round % KEYS.len()];
        let chord = CHORDS[bar];
        let mut page = Page {
            notes: Vec::new(),
            dice: self.dice.clone(),
            key,
        };
        // The first round is only the room, so that the tune is a surprise.
        let sung = round % 2 == 1;
        page.air(&chord);
        page.harp(bar, &chord, sung);
        if sung {
            let voice = if depth > 0.5 {
                Voice::Choir
            } else {
                Voice::Glass
            };
            page.tune(bar, voice);
        }
        let Page { notes, dice, .. } = page;
        self.dice = dice;

        self.bar = (bar + 1) % CHORDS.len();
        self.round += usize::from(self.bar == 0);
        Bar {
            beats: BEATS,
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
        // Nobody plays the same twice.
        let late = self.dice.roll() * 0.12;
        let loud = loud * (0.9 + 0.2 * self.dice.roll());
        self.notes.push(Note {
            at: at + late,
            voice,
            pitch: HOME + self.key + step,
            loud,
            side,
        });
    }

    /// The room itself: held notes, and a drop now and then.
    fn air(&mut self, chord: &[i8; 4]) {
        for (i, step) in chord[..3].iter().enumerate() {
            let side = i as f64 * 0.6 - 0.6;
            // One after another, or the chords would come like a tide table.
            let at = self.dice.roll() * 0.9;
            self.put(at, Voice::Strings, i32::from(*step), 0.4, side);
        }
        if self.dice.roll() < 0.3 {
            let step = chord[(self.dice.roll() * 3.99) as usize];
            let at = 0.5 + self.dice.roll() * 3.0;
            let side = self.dice.noise() * 0.9;
            self.put(at, Voice::Bell, i32::from(step) + 24, 0.18, side);
        }
    }

    /// Four notes upwards, each later and softer than one expects.
    fn harp(&mut self, bar: usize, chord: &[i8; 4], sung: bool) {
        // Under the tune it only fills the gaps.
        let plays = if sung {
            bar == 2 || bar == 7
        } else {
            [0, 1, 3, 4, 6].contains(&bar)
        };
        if !plays {
            return;
        }
        let tones = scale(chord);
        let first = (self.dice.roll() * 2.99) as usize;
        let start = 0.2 + self.dice.roll() * 0.7;
        let slow = 0.8 + self.dice.roll() * 0.6;
        for (i, at) in [0.0, 0.42, 0.98, 1.75].into_iter().enumerate() {
            let loud = 0.36 - 0.05 * i as f64;
            let side = i as f64 * 0.25 - 0.4;
            self.put(start + at * slow, Voice::Harp, tones[first + i], loud, side);
        }
    }

    fn tune(&mut self, bar: usize, voice: Voice) {
        // People sing where people can.
        let up = if voice == Voice::Choir { 0 } else { 12 };
        for (at, step) in TUNE[bar] {
            self.put(*at, voice, step + up, 0.5, -0.15);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_keys_lead_home() {
        for i in 0..KEYS.len() {
            let up = KEYS[(i + 1) % KEYS.len()] - KEYS[i];
            assert_eq!(up.rem_euclid(12), 4);
        }
    }

    /// It once did, and it felt like a countdown.
    #[test]
    fn it_never_gets_denser_or_louder() {
        let weigh = |depth| {
            let mut piece = Piece::new();
            let round = |piece: &mut Piece| {
                let notes: Vec<Note> = (0..16).flat_map(|_| piece.bar(depth).notes).collect();
                (notes.len(), notes.iter().map(|n| n.loud).sum::<f64>())
            };
            (0..12).map(|_| round(&mut piece)).collect::<Vec<_>>()
        };
        let (top, bottom) = (weigh(0.0), weigh(1.0));
        assert_eq!(top, bottom);
        for (count, loud) in top {
            assert!((70..125).contains(&count), "{count}");
            assert!((25.0..46.0).contains(&loud), "{loud}");
        }
    }

    #[test]
    fn notes_stay_in_their_bar_and_in_reach() {
        let mut piece = Piece::new();
        for n in 0..200 {
            let bar = piece.bar(f64::from(n % 11) / 10.0);
            for note in bar.notes {
                assert!(note.at >= 0.0 && note.at < bar.beats, "{note:?}");
                assert!((26..=96).contains(&note.pitch), "{note:?}");
                assert!(note.loud > 0.0 && note.loud < 0.6, "{note:?}");
                assert!(note.side.abs() <= 1.0, "{note:?}");
            }
            assert!(bar.scale.is_sorted());
        }
    }
}
