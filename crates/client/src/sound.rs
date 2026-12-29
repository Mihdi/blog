//! The band. It plays what crates/music writes, one bar ahead, and lets the
//! creatures join in on notes that fit. Silent until somebody asks for it.

use crate::dom::{document, find, on, sleep};
use music::{Bar, Piece, RATE, Voice, tempo};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};
use wasm_bindgen::JsValue;
use web_sys::{AudioBuffer, AudioContext, AudioNode, BiquadFilterType, Event, GainNode};

/// How many different notes a creature can have.
pub const NOTES: usize = 10;
/// Seconds without moving until the music forgets the danger.
const CALM: f64 = 45.0;

struct Band {
    context: AudioContext,
    master: GainNode,
    dry: GainNode,
    hall: GainNode,
    /// Notes that were computed before.
    ready: HashMap<(Voice, i32), AudioBuffer>,
    piece: Piece,
    /// The next bar, and when it starts.
    next: Option<Bar>,
    at: f64,
    /// Bars that are being heard: their start, their beat and their scale.
    heard: VecDeque<(f64, f64, [i32; NOTES])>,
    danger: f64,
    moved: f64,
    room: i64,
    on: bool,
    /// Counts the switch, so an old loop knows that it is over.
    turn: u32,
}

thread_local! {
    static BAND: RefCell<Option<Band>> = const { RefCell::new(None) };
}

/// Shows the switch. Only the home page has something to fall through.
pub fn start() {
    let Some(switch) = find("button.sound") else {
        return;
    };
    switch.set_hidden(false);
    let button = switch.clone();
    on(&switch, "click", move |_: Event| {
        let playing = BAND.with_borrow_mut(|band| {
            if band.is_none() {
                *band = Band::new()
                    .inspect_err(|e| web_sys::console::error_2(&"No music:".into(), e))
                    .ok();
            }
            band.as_mut().is_some_and(Band::switch)
        });
        let _ = button.set_attribute("aria-pressed", if playing { "true" } else { "false" });
    });
    // Nobody wants to search for the tab that plays music.
    on(&document(), "visibilitychange", |_: Event| {
        BAND.with_borrow(|band| {
            if let Some(b) = band.as_ref().filter(|b| b.on) {
                let _ = if document().hidden() {
                    b.context.suspend()
                } else {
                    b.context.resume()
                };
            }
        });
    });
}

fn with(f: impl FnOnce(&mut Band) -> Result<(), JsValue>) {
    BAND.with_borrow_mut(|band| {
        if let Some(band) = band.as_mut().filter(|b| b.on) {
            // A note that cannot be played is not played.
            let _ = f(band);
        }
    });
}

/// Tells the band how deep the visitor is, from 0 to 1, and in which room.
pub fn fall(danger: f64, room: i64, moving: bool) {
    with(|b| {
        b.danger = danger;
        let now = b.context.current_time();
        if moving {
            b.moved = now;
        }
        if room != b.room {
            // Four small bells, down a room or up again.
            let down = room > b.room;
            b.room = room;
            let (_, scale) = b.now();
            for i in 0..4 {
                let k = if down { 8 - 2 * i } else { 2 + 2 * i };
                b.play(
                    Voice::Bell,
                    scale[k] + 12,
                    now + 0.075 * i as f64,
                    0.26,
                    0.4 - 0.25 * i as f64,
                )?;
            }
        }
        Ok(())
    });
}

/// A step or a link. It waits for the beat, so it belongs to the music.
pub fn note(k: usize, loud: f64) {
    with(|b| {
        let (at, scale) = b.now();
        let (voice, up) = if k < 4 {
            (Voice::Pluck, 0)
        } else {
            (Voice::Bell, 12)
        };
        b.play(voice, scale[k % NOTES] + up, at, loud, k as f64 / 9.0 - 0.5)
    });
}

/// What a creature says when it is touched. Kinds are those of crates/art, and
/// everything else is a window.
pub fn say(kind: Option<usize>) {
    use Voice::{Bassoon, Bell, Clarinet, Coo, Knock, Pluck};
    // Who, which note of the scale, how many octaves up, when, how loud.
    let words: &[(Voice, usize, i32, f64, f64)] = match kind {
        Some(0) => &[
            (Coo, 4, 0, 0.0, 0.6),
            (Coo, 6, 0, 0.75, 0.35),
            (Coo, 5, 0, 1.3, 0.2),
        ],
        Some(1) => &[
            (Bassoon, 3, -1, 0.0, 0.8),
            (Pluck, 6, 0, 0.12, 0.5),
            (Pluck, 4, 0, 0.21, 0.45),
            (Pluck, 3, 0, 0.32, 0.4),
            (Pluck, 1, 0, 0.45, 0.4),
            (Bassoon, 2, -1, 1.9, 0.5),
            (Bassoon, 0, -1, 2.2, 0.7),
        ],
        Some(2) => &[
            (Bell, 7, 1, 0.0, 0.5),
            (Bell, 9, 1, 0.09, 0.4),
            (Bell, 8, 1, 0.18, 0.4),
            (Bell, 9, 1, 0.27, 0.35),
            (Bell, 7, 1, 0.5, 0.3),
            (Bell, 9, 1, 0.59, 0.25),
        ],
        Some(3) => &[
            (Pluck, 1, 0, 0.0, 0.6),
            (Knock, 1, 0, 0.14, 0.5),
            (Pluck, 3, 0, 0.3, 0.5),
            (Knock, 3, 0, 0.44, 0.4),
            (Pluck, 5, 0, 0.6, 0.5),
            (Knock, 0, 0, 0.9, 0.5),
        ],
        Some(_) => &[
            (Clarinet, 2, 0, 0.0, 0.5),
            (Clarinet, 4, 0, 0.09, 0.5),
            (Clarinet, 5, 0, 0.18, 0.5),
            (Clarinet, 7, 0, 0.27, 0.6),
            (Clarinet, 3, 0, 0.62, 0.4),
        ],
        None => &[
            (Knock, 0, 0, 0.0, 0.8),
            (Knock, 0, 0, 0.17, 0.7),
            (Coo, 3, 0, 0.8, 0.35),
        ],
    };
    with(|b| {
        let now = b.context.current_time() + 0.01;
        let (_, scale) = b.now();
        for (voice, k, up, at, loud) in words {
            b.play(*voice, scale[*k] + 12 * up, now + at, *loud, 0.1)?;
        }
        Ok(())
    });
}

impl Band {
    fn new() -> Result<Self, JsValue> {
        let context = AudioContext::new()?;
        let out = context.create_dynamics_compressor()?;
        out.threshold().set_value(-16.0);
        out.ratio().set_value(3.0);
        out.connect_with_audio_node(&context.destination())?;
        let master = context.create_gain()?;
        master.gain().set_value(0.0);
        // An old hall has no treble.
        let warm = context.create_biquad_filter()?;
        warm.set_type(BiquadFilterType::Lowpass);
        warm.frequency().set_value(5200.0);
        master.connect_with_audio_node(&warm)?;
        warm.connect_with_audio_node(&out)?;

        let dry = context.create_gain()?;
        dry.connect_with_audio_node(&master)?;
        let hall = context.create_gain()?;
        let echo = context.create_convolver()?;
        echo.set_normalize(false);
        // Notes may have any rate, but an echo must have the one of the sound
        // card, which is 48 kHz more often than not.
        let rate = context.sample_rate();
        let [left, right] = music::hall(f64::from(rate));
        let answer = context.create_buffer(2, left.len() as u32, rate)?;
        answer.copy_to_channel(&left, 0)?;
        answer.copy_to_channel(&right, 1)?;
        echo.set_buffer(Some(&answer));
        hall.connect_with_audio_node(&echo)?;
        echo.connect_with_audio_node(&master)?;
        Ok(Self {
            context,
            master,
            dry,
            hall,
            ready: HashMap::new(),
            piece: Piece::new(),
            next: None,
            at: 0.0,
            heard: VecDeque::new(),
            danger: 0.0,
            moved: 0.0,
            room: 0,
            on: false,
            turn: 0,
        })
    }

    fn switch(&mut self) -> bool {
        self.on = !self.on;
        self.turn += 1;
        let (turn, on) = (self.turn, self.on);
        let now = self.context.current_time();
        let _ = self.master.gain().cancel_scheduled_values(now);
        let _ = self
            .master
            .gain()
            .set_target_at_time(if on { 0.8 } else { 0.0 }, now, 0.35);
        if on {
            let _ = self.context.resume();
            self.piece = Piece::new();
            self.next = None;
            self.heard.clear();
            self.at = now + 0.4;
            self.moved = now;
        }
        wasm_bindgen_futures::spawn_local(async move {
            if !on {
                sleep(2500).await;
                BAND.with_borrow(|band| {
                    if let Some(b) = band.as_ref().filter(|b| b.turn == turn) {
                        let _ = b.context.suspend();
                    }
                });
                return;
            }
            let goes_on = || {
                BAND.with_borrow_mut(|band| {
                    band.as_mut().filter(|b| b.turn == turn).is_some_and(|b| {
                        let _ = b.conduct();
                        true
                    })
                })
            };
            while goes_on() {
                sleep(40).await;
            }
        });
        on
    }

    /// Computes at most one note at a time, so that nothing on the page stops,
    /// and hands a bar over shortly before it starts.
    fn conduct(&mut self) -> Result<(), JsValue> {
        let now = self.context.current_time();
        let calm = ((now - self.moved - CALM) / 20.0).clamp(0.0, 1.0);
        let heat = self.danger * (1.0 - calm);
        let bar = match self.next.take() {
            Some(bar) => bar,
            None => self.piece.bar(heat),
        };
        let missing = bar
            .notes
            .iter()
            .map(|n| (n.voice, n.pitch))
            .find(|key| !self.ready.contains_key(key));
        if let Some((voice, pitch)) = missing {
            self.next = Some(bar);
            self.buffer(voice, pitch)?;
            return Ok(());
        }
        if now < self.at - 0.25 {
            self.next = Some(bar);
            return Ok(());
        }
        let start = self.at.max(now + 0.03);
        let beat = 60.0 / tempo(heat);
        for note in &bar.notes {
            let at = start + note.at * beat;
            self.play(note.voice, note.pitch, at, note.loud, note.side)?;
        }
        self.at = start + bar.beats * beat;
        self.heard.push_back((start, beat, bar.scale));
        while self.heard.len() > 2 {
            self.heard.pop_front();
        }
        Ok(())
    }

    /// The next half beat, and the notes that fit there.
    fn now(&self) -> (f64, [i32; NOTES]) {
        let now = self.context.current_time() + 0.01;
        let bar = self.heard.iter().rev().find(|(start, ..)| *start <= now);
        match bar.or(self.heard.front()) {
            Some((start, beat, scale)) => {
                let half = beat / 2.0;
                let at = start + ((now - start) / half).ceil() * half;
                (at.max(now), *scale)
            }
            None => (now, [62, 65, 69, 74, 77, 81, 86, 89, 93, 98]),
        }
    }

    fn buffer(&mut self, voice: Voice, pitch: i32) -> Result<AudioBuffer, JsValue> {
        if let Some(buffer) = self.ready.get(&(voice, pitch)) {
            return Ok(buffer.clone());
        }
        let samples = voice.play(pitch);
        let buffer = self
            .context
            .create_buffer(1, samples.len() as u32, RATE as f32)?;
        buffer.copy_to_channel(&samples, 0)?;
        self.ready.insert((voice, pitch), buffer.clone());
        Ok(buffer)
    }

    fn play(
        &mut self,
        voice: Voice,
        pitch: i32,
        at: f64,
        loud: f64,
        side: f64,
    ) -> Result<(), JsValue> {
        // How loud an instrument is, and how far away it sits.
        let (level, far) = match voice {
            Voice::Pluck => (0.66, 0.32),
            Voice::Bassoon => (0.24, 0.45),
            Voice::Clarinet => (0.20, 0.60),
            Voice::Bell => (0.20, 0.60),
            Voice::Coo => (0.10, 0.90),
            Voice::Strings => (0.09, 0.40),
            Voice::Knock => (0.26, 0.60),
            Voice::Drum => (0.28, 0.35),
        };
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(&self.buffer(voice, pitch)?));
        let gain = self.context.create_gain()?;
        gain.gain().set_value((level * loud.powf(1.3)) as f32);
        let place = self.context.create_stereo_panner()?;
        place.pan().set_value((side * 0.8) as f32);
        let send = self.context.create_gain()?;
        send.gain().set_value(far as f32);
        let chain: [&AudioNode; 4] = [&source, &gain, &place, &self.dry];
        for pair in chain.windows(2) {
            pair[0].connect_with_audio_node(pair[1])?;
        }
        place.connect_with_audio_node(&send)?;
        send.connect_with_audio_node(&self.hall)?;
        source.start_with_when(at.max(self.context.current_time()))
    }
}
