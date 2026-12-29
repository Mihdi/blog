//! The geometry of the house.
//!
//! Every room is the size of the window. Every room has a door, and the door
//! *is* the next room, whole, only smaller and sometimes turned on its side.
//! "Smaller, turned and moved" is a similarity of the plane, which in complex
//! numbers is just `z -> a*z + b`. Walking halfway through a door is half of
//! that similarity: its power `t`, taken around the one point it leaves fixed.
//! The path the camera draws is a logarithmic spiral.

use std::f64::consts::{FRAC_PI_2, PI};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub const ONE: C = C { re: 1.0, im: 0.0 };
    pub const ZERO: C = C { re: 0.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }

    pub fn polar(r: f64, angle: f64) -> C {
        C::new(r * angle.cos(), r * angle.sin())
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    fn inv(self) -> C {
        let d = self.re * self.re + self.im * self.im;
        C::new(self.re / d, -self.im / d)
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

/// The map `z -> a*z + b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Similarity {
    pub a: C,
    pub b: C,
}

impl Similarity {
    pub const IDENTITY: Similarity = Similarity {
        a: C::ONE,
        b: C::ZERO,
    };

    pub fn apply(self, z: C) -> C {
        self.a * z + self.b
    }

    /// `self` after `inner`.
    pub fn then_inside(self, inner: Similarity) -> Similarity {
        Similarity {
            a: self.a * inner.a,
            b: self.a * inner.b + self.b,
        }
    }

    pub fn inverse(self) -> Similarity {
        let a = self.a.inv();
        Similarity {
            a,
            b: C::ZERO - a * self.b,
        }
    }

    /// The similarity taken `t` times, for any real `t`.
    pub fn pow(self, t: f64) -> Similarity {
        let denominator = C::ONE - self.a;
        if denominator.abs() < 1e-9 {
            return Similarity {
                a: C::ONE,
                b: C::new(self.b.re * t, self.b.im * t),
            };
        }
        let fixed = self.b * denominator.inv();
        let a = C::polar(self.a.abs().powf(t), self.a.arg() * t);
        Similarity {
            a,
            b: fixed - a * fixed,
        }
    }

    /// As the six numbers of a CSS `matrix()`.
    pub fn matrix(self) -> [f64; 6] {
        [
            self.a.re, self.a.im, -self.a.im, self.a.re, self.b.re, self.b.im,
        ]
    }
}

/// Where a room keeps its door: the centre and the largest size, as fractions
/// of the window, and the direction gravity takes on the other side.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub quarter_turns: i8,
}

/// How many different rooms the house is built from.
pub const LAYOUTS: usize = 4;

/// The door of layout `n`. These numbers mirror the murals in `rooms.css`.
pub fn door(n: usize, width: f64, height: f64) -> Door {
    let d = |x, y, w, h, quarter_turns| Door {
        x,
        y,
        w,
        h,
        quarter_turns,
    };
    if width >= height {
        match n % LAYOUTS {
            0 => d(0.72, 0.5, 0.33, 0.46, 0),
            1 => d(0.27, 0.5, 0.24, 0.66, 1),
            2 => d(0.66, 0.69, 0.4, 0.38, 0),
            _ => d(0.76, 0.5, 0.22, 0.66, -1),
        }
    } else {
        match n % LAYOUTS {
            0 => d(0.5, 0.735, 0.5, 0.33, 0),
            1 => d(0.5, 0.265, 0.72, 0.3, 1),
            2 => d(0.6, 0.735, 0.5, 0.33, 0),
            _ => d(0.5, 0.735, 0.74, 0.3, -1),
        }
    }
}

impl Door {
    /// The map from the next room to this one. Both have their origin in the
    /// middle of the window. `mirrored` flips the plan for right-to-left pages.
    pub fn map(self, width: f64, height: f64, mirrored: bool) -> Similarity {
        let (bw, bh) = if self.quarter_turns % 2 == 0 {
            (width, height)
        } else {
            (height, width)
        };
        let scale = (self.w * width / bw).min(self.h * height / bh);
        let side = if mirrored { -1.0 } else { 1.0 };
        Similarity {
            a: C::polar(scale, side * f64::from(self.quarter_turns) * FRAC_PI_2),
            b: C::new(side * (self.x - 0.5) * width, (self.y - 0.5) * height),
        }
    }
}

/// Where to draw room `index` for a camera at `depth`, given each room's door.
pub fn place(index: i64, depth: f64, door_of: impl Fn(i64) -> Similarity) -> Similarity {
    let here = depth.floor();
    let room = here as i64;
    let camera = door_of(room).pow(depth - here).inverse();
    let mut chain = Similarity::IDENTITY;
    if index >= room {
        for i in room..index {
            chain = chain.then_inside(door_of(i));
        }
    } else {
        for i in (index..room).rev() {
            chain = chain.then_inside(door_of(i).inverse());
        }
    }
    camera.then_inside(chain)
}

/// Turns the scroll position into depth. Each room holds still for a while so
/// it can be read, then lets go.
pub fn ease_depth(raw: f64) -> f64 {
    const REST: f64 = 0.16;
    let whole = raw.floor();
    let t = ((raw - whole - REST) / (1.0 - 2.0 * REST)).clamp(0.0, 1.0);
    whole + t * t * (3.0 - 2.0 * t)
}

/// One voice of an endlessly falling chord (Shepard's illusion, or Bach's canon
/// *per tonos*): its frequency and loudness at `depth`. When a voice reaches the
/// bottom it returns to the top, but silently, so the loop cannot be heard.
pub fn falling_voice(voice: usize, voices: usize, depth: f64) -> (f64, f64) {
    const LOWEST: f64 = 55.0;
    let position = (voice as f64 - depth / 4.0).rem_euclid(voices as f64);
    let frequency = LOWEST * 2f64.powf(position);
    let gain = (1.0 - (2.0 * PI * position / voices as f64).cos()) / 2.0;
    (frequency, gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: C, b: C) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn half_a_door_twice_is_a_door() {
        for n in 0..LAYOUTS {
            for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
                let m = door(n, w, h).map(w, h, false);
                let half = m.pow(0.5);
                let twice = half.then_inside(half);
                assert!(close(twice.a, m.a) && close(twice.b, m.b), "layout {n}");
            }
        }
    }

    #[test]
    fn inverse_undoes() {
        let m = door(1, 1440.0, 900.0).map(1440.0, 900.0, true);
        let z = C::new(12.0, -7.0);
        assert!(close(m.inverse().apply(m.apply(z)), z));
    }

    #[test]
    fn the_room_you_are_in_fills_the_window_and_there_is_no_jump() {
        let doors = |i: i64| {
            door(i.rem_euclid(LAYOUTS as i64) as usize, 1440.0, 900.0).map(1440.0, 900.0, false)
        };
        for room in 0..6 {
            let here = place(room, room as f64, doors);
            assert!(close(here.a, C::ONE) && close(here.b, C::ZERO));
            for other in room - 1..room + 4 {
                let before = place(other, room as f64 - 1e-9, doors);
                let after = place(other, room as f64, doors);
                assert!((before.a - after.a).abs() < 1e-4 && (before.b - after.b).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn doors_stay_inside_the_window() {
        for (w, h) in [
            (1440.0, 900.0),
            (390.0, 844.0),
            (1000.0, 1000.0),
            (2560.0, 1080.0),
        ] {
            for n in 0..LAYOUTS {
                let m = door(n, w, h).map(w, h, false);
                for corner in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let z = m.apply(C::new(corner.0 * w / 2.0, corner.1 * h / 2.0));
                    assert!(
                        z.re.abs() <= w / 2.0 && z.im.abs() <= h / 2.0,
                        "{n} {w}x{h}"
                    );
                }
            }
        }
    }

    #[test]
    fn easing_rests_at_rooms_and_never_goes_back() {
        assert_eq!(ease_depth(3.1), 3.0);
        assert_eq!(ease_depth(3.95), 4.0);
        let mut last = 0.0;
        for i in 0..400 {
            let d = ease_depth(f64::from(i) / 100.0);
            assert!(d >= last);
            last = d;
        }
    }

    #[test]
    fn voices_are_silent_where_they_wrap() {
        let (_, gain) = falling_voice(0, 6, 0.0);
        assert!(gain < 1e-9);
        let (f, _) = falling_voice(3, 6, 0.0);
        let (g, _) = falling_voice(3, 6, 1.0);
        assert!(g < f);
    }
}
