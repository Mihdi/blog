//! What the house plays: a small piece that turns like a wheel, and the
//! instruments that play it. Everything is computed here, there are no recordings.
//!
//! * [`Piece`] is the composer. It writes one bar after another and never ends.
//! * [`Voice::play`] is the orchestra. It turns one note into samples.

mod piece;
mod voice;

pub use piece::{Bar, Note, Piece, tempo};
pub use voice::{RATE, Voice, hall};

/// Always the same numbers in the same order, so a mistake can be found again.
#[derive(Clone)]
struct Dice(u32);

impl Dice {
    /// From 0 to 1.
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX)
    }

    /// From -1 to 1.
    fn noise(&mut self) -> f64 {
        self.roll() * 2.0 - 1.0
    }
}
