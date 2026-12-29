//! A chord that falls forever and never gets lower: Shepard's illusion, or a
//! canon *per tonos* the other way round. Silent until somebody asks for it.

use crate::dom::{find, on};
use spiral::falling_voice;
use std::cell::RefCell;
use web_sys::{AudioContext, Event, GainNode, OscillatorNode, OscillatorType};

const VOICES: usize = 7;
/// Five notes that sound well in any order, from low to high over two octaves.
const SCALE: [f64; 10] = [
    220.0, 247.5, 277.2, 330.0, 370.0, 440.0, 495.0, 554.4, 660.0, 740.0,
];
pub const NOTES: usize = SCALE.len();
/// An open fifth and a ninth, so the chord is neither glad nor sad.
const CHORD: [f64; 3] = [1.0, 1.5, 2.25];

struct Organ {
    context: AudioContext,
    master: GainNode,
    voices: Vec<(OscillatorNode, GainNode)>,
    on: bool,
}

thread_local! {
    static ORGAN: RefCell<Option<Organ>> = const { RefCell::new(None) };
}

/// Shows the switch. Only the home page has something to fall through.
pub fn start() {
    let Some(switch) = find("button.sound") else {
        return;
    };
    switch.set_hidden(false);
    let button = switch.clone();
    on(&switch, "click", move |_: Event| {
        let playing = ORGAN.with_borrow_mut(|organ| {
            if organ.is_none() {
                *organ = build();
            }
            organ.as_mut().is_some_and(|o| {
                o.on = !o.on;
                let _ = o.context.resume();
                let now = o.context.current_time();
                let _ = o
                    .master
                    .gain()
                    .set_target_at_time(if o.on { 0.05 } else { 0.0 }, now, 0.4);
                o.on
            })
        });
        let _ = button.set_attribute("aria-pressed", if playing { "true" } else { "false" });
        fall(0.0, 0.0);
    });
}

fn build() -> Option<Organ> {
    let context = AudioContext::new().ok()?;
    let master = context.create_gain().ok()?;
    master.gain().set_value(0.0);
    master
        .connect_with_audio_node(&context.destination())
        .ok()?;
    let mut voices = Vec::new();
    for _ in 0..VOICES * CHORD.len() {
        let oscillator = context.create_oscillator().ok()?;
        let gain = context.create_gain().ok()?;
        oscillator.set_type(OscillatorType::Sine);
        gain.gain().set_value(0.0);
        oscillator.connect_with_audio_node(&gain).ok()?;
        gain.connect_with_audio_node(&master).ok()?;
        oscillator.start().ok()?;
        voices.push((oscillator, gain));
    }
    Some(Organ {
        context,
        master,
        voices,
        on: false,
    })
}

/// Tunes the chord to a depth. It swells while the visitor is moving.
pub fn fall(depth: f64, speed: f64) {
    ORGAN.with_borrow(|organ| {
        let Some(o) = organ.as_ref().filter(|o| o.on) else {
            return;
        };
        let now = o.context.current_time();
        let swell = 0.05 + speed.abs().min(1.0) * 0.12;
        let _ = o.master.gain().set_target_at_time(swell as f32, now, 0.25);
        for (i, (oscillator, gain)) in o.voices.iter().enumerate() {
            let ratio = CHORD[i % CHORD.len()];
            let (frequency, loudness) = falling_voice(i / CHORD.len(), VOICES, depth);
            let _ =
                oscillator
                    .frequency()
                    .set_target_at_time((frequency * ratio) as f32, now, 0.05);
            let _ = gain
                .gain()
                .set_target_at_time((loudness / 3.0) as f32, now, 0.05);
        }
    });
}

/// One short, square note, if the sound is on.
pub fn note(k: usize) {
    ORGAN.with_borrow(|organ| {
        let Some(o) = organ.as_ref().filter(|o| o.on) else {
            return;
        };
        let (Ok(voice), Ok(gain)) = (o.context.create_oscillator(), o.context.create_gain()) else {
            return;
        };
        let now = o.context.current_time();
        voice.set_type(OscillatorType::Square);
        voice.frequency().set_value(SCALE[k % NOTES] as f32);
        gain.gain().set_value(0.022);
        let _ = gain.gain().set_target_at_time(0.0, now + 0.03, 0.06);
        let _ = voice.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&o.context.destination());
        let _ = voice.start();
        let _ = voice.stop_with_when(now + 0.5);
    });
}
