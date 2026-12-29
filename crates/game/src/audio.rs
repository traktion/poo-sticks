//! All sound is synthesised at start-up: two music loops in the same key and tempo that cross-fade
//! with the pace of the river, plus water, weather and creature noises.
use crate::{Config, Happenings, Phase, Sim, director::{Storm, intensity}, speech::{self, Sound, Speech}};
use bevy::{audio::Volume, prelude::*};
use std::f32::consts::TAU;
use std::collections::HashMap;
use sticks_sim::{CreatureKind, Cry, Event, Mode, rng::Rng};

const RATE: usize = 32000;

#[derive(Resource)]
pub struct Sounds {
    splash: Handle<AudioSource>,
    dip: Handle<AudioSource>,
    knock: Handle<AudioSource>,
    snap: Handle<AudioSource>,
    caw: Handle<AudioSource>,
    bark: Handle<AudioSource>,
    chirp: Handle<AudioSource>,
    thunder: Handle<AudioSource>,
    fanfare: Handle<AudioSource>,
    voices: HashMap<Cry, Vec<Handle<AudioSource>>>,
    spoken: HashMap<String, Handle<AudioSource>>,
}

#[derive(Component, Clone, Copy)]
pub enum Bed {
    Calm,
    Fast,
    Water,
    Rapids,
    Storm,
}

fn wav(mut s: Vec<f32>, peak: f32) -> AudioSource {
    let m = s.iter().fold(1e-6f32, |a, b| a.max(b.abs()));
    s.iter_mut().for_each(|x| *x *= peak / m);
    let bytes = (s.len() * 2) as u32;
    let mut o = Vec::with_capacity(44 + s.len() * 2);
    o.extend(b"RIFF");
    o.extend((36 + bytes).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend((RATE as u32).to_le_bytes());
    o.extend((RATE as u32 * 2).to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(bytes.to_le_bytes());
    for x in s {
        o.extend(((x * 32767.0) as i16).to_le_bytes());
    }
    AudioSource { bytes: o.into() }
}

fn midi(n: i32) -> f32 {
    440.0 * 2f32.powf((n - 69) as f32 / 12.0)
}

/// Plucked string, mixed in with wrap-around so loops are seamless.
fn pluck(out: &mut [f32], at: f32, note: i32, secs: f32, gain: f32, bright: f32, rng: &mut Rng) {
    let period = (RATE as f32 / midi(note)).round().max(2.0) as usize;
    let mut line: Vec<f32> = (0..period).map(|_| rng.range(-1.0, 1.0)).collect();
    let mut low = 0.0;
    for x in &mut line {
        low += (*x - low) * bright;
        *x = low;
    }
    let start = (at * RATE as f32) as usize;
    let n = (secs * RATE as f32) as usize;
    let len = out.len();
    for i in 0..n {
        let k = i % period;
        let v = line[k];
        line[k] = 0.996 * (0.5 * v + 0.5 * line[(k + 1) % period]);
        let tail = 1.0 - i as f32 / n as f32;
        out[(start + i) % len] += v * gain * tail;
    }
}

/// Breathy low whistle.
fn whistle(out: &mut [f32], at: f32, note: i32, secs: f32, gain: f32, rng: &mut Rng) {
    let f = midi(note);
    let start = (at * RATE as f32) as usize;
    let n = (secs * RATE as f32) as usize;
    let len = out.len();
    let (mut ph, mut air) = (0.0f32, 0.0f32);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let env = (t / 0.09).min(1.0) * ((secs - t) / 0.18).clamp(0.0, 1.0);
        ph += TAU * f * (1.0 + 0.005 * (t * 32.0).sin() * (t * 2.0).min(1.0)) / RATE as f32;
        air += (rng.range(-1.0, 1.0) - air) * 0.25;
        out[(start + i) % len] += (ph.sin() + 0.22 * (2.0 * ph).sin() + 0.06 * (3.0 * ph).sin() + 0.12 * air) * env * gain;
    }
}

fn drum(out: &mut [f32], at: f32, hz: f32, gain: f32, rng: &mut Rng) {
    let start = (at * RATE as f32) as usize;
    let len = out.len();
    let (mut ph, mut skin) = (0.0f32, 0.0f32);
    for i in 0..RATE / 4 {
        let t = i as f32 / RATE as f32;
        ph += TAU * hz * (1.0 + 0.7 * (-t * 40.0).exp()) / RATE as f32;
        skin += (rng.range(-1.0, 1.0) - skin) * 0.2;
        out[(start + i) % len] += (ph.sin() * (-t * 16.0).exp() + skin * 0.7 * (-t * 60.0).exp()) * gain;
    }
}

const BEAT: f32 = 0.6;
const BARS: usize = 16;
/// Root notes and triads, one per bar, in D mixolydian.
const CHORDS: [[i32; 3]; 8] = [
    [50, 54, 57], [48, 52, 55], [55, 59, 62], [50, 57, 62], [47, 54, 59], [55, 59, 62], [48, 55, 60], [50, 57, 62],
];

fn calm() -> Vec<f32> {
    let mut rng = Rng::new(1);
    let mut o = vec![0.0; (BARS as f32 * 4.0 * BEAT * RATE as f32) as usize];
    let tune: [(f32, i32, f32); 20] = [
        (0., 74, 3.), (3., 76, 1.), (4., 72, 3.5), (8., 71, 2.), (10., 74, 2.), (12., 69, 4.), (16., 66, 2.), (18., 71, 2.),
        (20., 74, 3.), (23., 72, 1.), (24., 71, 2.), (26., 67, 2.), (28., 69, 4.), (40., 79, 2.), (42., 78, 1.), (43., 76, 1.),
        (44., 74, 3.), (52., 71, 3.), (56., 72, 2.), (58., 69, 5.),
    ];
    for bar in 0..BARS {
        let c = CHORDS[bar % 8];
        let t0 = bar as f32 * 4.0 * BEAT;
        pluck(&mut o, t0, c[0] - 12, 4.0, 0.5, 0.25, &mut rng);
        for (k, n) in [c[0], c[1], c[2], c[0] + 12, c[2], c[1] + 12, c[2], c[1]].iter().enumerate() {
            pluck(&mut o, t0 + k as f32 * BEAT * 0.5, *n + 12, 2.6, 0.24 + 0.06 * rng.f(), 0.4, &mut rng);
        }
    }
    for (b, n, l) in tune {
        whistle(&mut o, b * BEAT, n, l * BEAT + 0.15, 0.085, &mut rng);
    }
    o
}

fn fast() -> Vec<f32> {
    let mut rng = Rng::new(2);
    let mut o = vec![0.0; (BARS as f32 * 4.0 * BEAT * RATE as f32) as usize];
    let e = BEAT / 3.0;
    // Two four-bar jig phrases, twelve quavers to the bar.
    let a: [[i32; 12]; 4] = [
        [74, 69, 66, 69, 74, 76, 78, 76, 74, 76, 74, 69], [72, 67, 64, 67, 72, 74, 76, 74, 72, 74, 72, 67],
        [71, 74, 79, 78, 76, 74, 71, 74, 71, 67, 69, 71], [69, 74, 73, 74, 69, 66, 69, 74, 76, 74, 0, 0],
    ];
    let b: [[i32; 12]; 4] = [
        [78, 74, 71, 74, 78, 81, 78, 76, 74, 76, 74, 71], [79, 74, 71, 74, 79, 81, 83, 81, 79, 78, 76, 74],
        [76, 72, 67, 72, 76, 79, 76, 74, 72, 74, 72, 67], [69, 71, 73, 74, 76, 78, 74, 69, 66, 62, 0, 0],
    ];
    for bar in 0..BARS {
        let phrase = if (bar / 4) % 2 == 0 { &a } else { &b };
        let t0 = bar as f32 * 4.0 * BEAT;
        for (k, n) in phrase[bar % 4].iter().enumerate() {
            if *n > 0 {
                let g = if k % 3 == 0 { 0.42 } else { 0.28 };
                pluck(&mut o, t0 + k as f32 * e, *n, 0.6, g, 0.75, &mut rng);
                if bar >= 8 {
                    whistle(&mut o, t0 + k as f32 * e, *n, e * 0.95, 0.075, &mut rng);
                }
            }
        }
        let c = CHORDS[if (bar / 4) % 2 == 0 { bar % 4 } else { 4 + bar % 4 }];
        for beat in 0..4 {
            let t = t0 + beat as f32 * BEAT;
            pluck(&mut o, t, c[0] - 12, 0.55, 0.6, 0.35, &mut rng);
            for n in c {
                pluck(&mut o, t + 2.0 * e, n + 12, 0.3, 0.14, 0.6, &mut rng);
            }
            drum(&mut o, t, 68.0, 0.75, &mut rng);
            drum(&mut o, t + e, 125.0, 0.16, &mut rng);
            drum(&mut o, t + 2.0 * e, 105.0, 0.34, &mut rng);
        }
    }
    o
}

/// Looping filtered noise with slow movement and optional bubbles.
fn noise_bed(secs: f32, lo: f32, hi: f32, wobble: f32, bubbles: i32, seed: u64) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let fade = RATE;
    let mut rng = Rng::new(seed);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let mut raw: Vec<f32> = (0..n + fade)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let w = 1.0 + wobble * ((t * TAU * 0.11).sin() * 0.6 + (t * TAU * 0.27).sin() * 0.4);
            let x = rng.range(-1.0, 1.0);
            a += (x - a) * (hi * w).min(0.95);
            b += (a - b) * lo;
            (a - b) * w
        })
        .collect();
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        raw[i] = raw[i] * k.sqrt() + raw[n + i] * (1.0 - k).sqrt();
    }
    raw.truncate(n);
    for _ in 0..bubbles {
        let at = rng.index(n);
        let f = rng.range(350.0, 1300.0);
        let g = rng.range(0.02, 0.16);
        let mut ph = 0.0f32;
        for i in 0..RATE / 14 {
            let t = i as f32 / RATE as f32;
            ph += TAU * f * (1.0 + t * 9.0) / RATE as f32;
            raw[(at + i) % n] += ph.sin() * (-t * 55.0).exp() * g;
        }
    }
    raw
}

fn shot(secs: f32, seed: u64, mut f: impl FnMut(f32, &mut Rng) -> f32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..(secs * RATE as f32) as usize).map(|i| f(i as f32 / RATE as f32, &mut rng)).collect()
}

// ---------------------------------------------------------------- voices

/// Mouth shapes: the first two resonances of a very small throat.
const OO: (f32, f32) = (420.0, 950.0);
const OH: (f32, f32) = (600.0, 1100.0);
const AH: (f32, f32) = (950.0, 1550.0);
const UH: (f32, f32) = (760.0, 1450.0);
const EH: (f32, f32) = (700.0, 2350.0);
const EE: (f32, f32) = (400.0, 3000.0);

/// (seconds, pitch, loudness, mouth), gliding from each to the next.
type Note = (f32, f32, f32, (f32, f32));

/// Sing through `notes`: harmonics of a gliding pitch, shaped by a gliding mouth, with a little breath.
fn voice(notes: &[Note], vibrato: f32, breath: f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let end = notes[notes.len() - 1].0;
    let (mut ph, mut air, mut k) = (0.0f32, 0.0f32, 0);
    (0..(end * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            while k + 2 < notes.len() && t >= notes[k + 1].0 {
                k += 1;
            }
            let (a, b) = (notes[k], notes[k + 1]);
            let u = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            let mix = |x: f32, y: f32| x + (y - x) * u;
            let (hz, loud, f1, f2) = (mix(a.1, b.1), mix(a.2, b.2), mix(a.3.0, b.3.0), mix(a.3.1, b.3.1));
            let hz = hz * (1.0 + vibrato * (t * TAU * 6.5).sin());
            ph = (ph + hz / RATE as f32).fract();
            let ring = |f: f32, at: f32, wide: f32| 1.0 / (1.0 + ((f - at) / wide).powi(2));
            let mut s = 0.0;
            for h in 1..=(6500.0 / hz) as i32 {
                let f = hz * h as f32;
                let gain = ring(f, f1, 230.0) + 0.55 * ring(f, f2, 300.0) + 0.18 * ring(f, 3900.0, 500.0) + if h == 1 { 0.25 } else { 0.0 };
                s += (TAU * ph * h as f32).sin() * gain / (h as f32).powf(0.6);
            }
            air += (rng.range(-1.0, 1.0) - air) * 0.45;
            (s + air * breath) * loud
        })
        .collect()
}

/// Every cry, in a couple of versions.
fn cries() -> Vec<(Cry, Vec<f32>)> {
    let whoop = |t: f32| -> Vec<Note> { vec![(t, 380., 0., OO), (t + 0.05, 420., 0.8, OO), (t + 0.27, 900., 1., OH), (t + 0.34, 960., 0.7, OO), (t + 0.38, 900., 0., OO)] };
    let mut twice = whoop(0.0);
    twice.extend(whoop(0.42).into_iter().map(|n| (n.0, n.1 * 1.15, n.2, n.3)));
    let heh = |n: usize| -> Vec<Note> {
        (0..n).flat_map(|i| {
            let (t, f) = (i as f32 * 0.13, 760. - 45. * i as f32);
            [(t, f, 0., EH), (t + 0.03, f * 1.08, 1., EH), (t + 0.08, f * 0.9, 0.3, EH), (t + 0.12, f * 0.88, 0., EH)]
        }).collect()
    };
    let wail: Vec<Note> = (0..7).map(|i| (i as f32 * 0.09, if i % 2 == 0 { 720. } else { 860. }, if i == 0 || i == 6 { 0. } else { 1. }, AH)).collect();
    vec![
        (Cry::Whoop, voice(&whoop(0.0), 0.0, 0.10, 21)),
        (Cry::Whoop, voice(&twice, 0.0, 0.10, 22)),
        // Woo-hoo!
        (Cry::Whoop, voice(&[(0., 520., 0., OO), (0.05, 560., 0.9, OO), (0.24, 600., 0.9, OO), (0.29, 620., 0.15, OO), (0.34, 820., 1., OO), (0.62, 860., 0.9, OO), (0.85, 560., 0., OO)], 0.012, 0.14, 23)),
        (Cry::Whee, voice(&[(0., 520., 0., OO), (0.07, 680., 0.9, EE), (0.45, 1020., 1., EE), (0.95, 860., 0.8, EE), (1.25, 560., 0., EE)], 0.02, 0.08, 24)),
        (Cry::Whee, voice(&[(0., 480., 0., OO), (0.08, 760., 0.9, EE), (0.6, 1180., 1., EE), (0.8, 1120., 0.8, EE), (0.95, 980., 0., EE)], 0.035, 0.08, 25)),
        (Cry::Woah, voice(&[(0., 400., 0., OO), (0.08, 460., 0.8, OO), (0.3, 720., 1., OH), (0.65, 560., 0.9, AH), (1.0, 330., 0., OH)], 0.02, 0.1, 26)),
        (Cry::Woah, voice(&[(0., 420., 0., OO), (0.07, 520., 0.8, OH), (0.35, 820., 1., OH), (0.55, 690., 0.8, OH), (0.85, 420., 0., OO)], 0.04, 0.1, 27)),
        // Uh-oh.
        (Cry::Worry, voice(&[(0., 560., 0., UH), (0.03, 590., 0.9, UH), (0.13, 570., 0.8, UH), (0.17, 540., 0., UH), (0.29, 430., 0., OH), (0.33, 440., 0.9, OH), (0.52, 390., 0.7, OH), (0.68, 350., 0., OO)], 0.0, 0.08, 28)),
        // Ooh, ooh, ooh, rising.
        (Cry::Worry, voice(&(0..4).flat_map(|i| { let (t, f) = (i as f32 * 0.2, 480. + 55. * i as f32); [(t, f, 0., OO), (t + 0.04, f * 1.05, 0.8, OO), (t + 0.12, f * 1.1, 0.6, OO), (t + 0.17, f, 0., OO)] }).collect::<Vec<_>>(), 0.03, 0.15, 29)),
        (Cry::Eek, voice(&[(0., 900., 0., EE), (0.03, 1150., 1., EE), (0.2, 1380., 0.9, EE), (0.28, 1250., 0., EE)], 0.03, 0.05, 30)),
        (Cry::Eek, voice(&[(0., 950., 0., EE), (0.03, 1200., 1., EE), (0.1, 1250., 0.8, EE), (0.14, 1200., 0., EE), (0.2, 1150., 0., EE), (0.23, 1350., 1., EE), (0.36, 1450., 0.8, EE), (0.43, 1300., 0., EE)], 0.03, 0.05, 31)),
        (Cry::Help, voice(&[(0., 620., 0., EH), (0.04, 720., 0.9, EH), (0.22, 960., 1., EH), (0.32, 840., 0.4, UH), (0.36, 800., 0., OO), (0.5, 680., 0., EH), (0.54, 780., 0.9, EH), (0.74, 1020., 1., EH), (0.85, 860., 0.4, UH), (0.9, 800., 0., OO)], 0.015, 0.1, 32)),
        (Cry::Help, voice(&wail, 0.0, 0.1, 33)),
        (Cry::Ow, voice(&[(0., 700., 0., AH), (0.025, 860., 1., AH), (0.14, 700., 0.9, AH), (0.3, 430., 0., OO)], 0.0, 0.08, 34)),
        (Cry::Ow, voice(&[(0., 420., 0., OO), (0.02, 460., 1., OO), (0.1, 380., 0.8, OO), (0.19, 300., 0., OO)], 0.0, 0.5, 35)),
        (Cry::Phew, voice(&[(0., 620., 0., EH), (0.12, 600., 0.3, EH), (0.25, 580., 0.8, OO), (0.6, 400., 0.5, OO), (0.85, 320., 0., OO)], 0.0, 0.9, 36)),
        // Hell-o!
        (Cry::Hello, voice(&[(0., 480., 0., EH), (0.04, 510., 0.8, EH), (0.13, 500., 0.8, EH), (0.18, 520., 0.3, OO), (0.24, 720., 1., OH), (0.42, 640., 0.8, OH), (0.58, 470., 0., OO)], 0.01, 0.08, 37)),
        // Hi-ya!
        (Cry::Hello, voice(&[(0., 520., 0., AH), (0.04, 560., 0.9, AH), (0.16, 760., 0.9, EE), (0.21, 740., 0.5, EE), (0.28, 680., 1., AH), (0.42, 600., 0.7, AH), (0.52, 520., 0., AH)], 0.0, 0.08, 38)),
        (Cry::Giggle, voice(&heh(5), 0.0, 0.3, 39)),
        (Cry::Yay, voice(&[(0., 520., 0., EE), (0.06, 640., 0.8, EE), (0.2, 900., 1., EH), (0.6, 980., 0.9, EH), (0.8, 900., 0.7, EE), (1.0, 700., 0., EE)], 0.02, 0.08, 40)),
    ]
}

pub fn setup(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>, config: Res<Config>, server: Res<AssetServer>, sim: Res<Sim>) {
    if config.headless {
        return;
    }
    // Each bed is independent, so render them side by side.
    let beds = std::thread::scope(|s| {
        let jobs = [
            (Bed::Calm, s.spawn(|| wav(calm(), 0.8))),
            (Bed::Fast, s.spawn(|| wav(fast(), 0.8))),
            (Bed::Water, s.spawn(|| wav(noise_bed(11.0, 0.03, 0.22, 0.25, 420, 5), 0.6))),
            (Bed::Rapids, s.spawn(|| wav(noise_bed(13.0, 0.01, 0.42, 0.15, 60, 6), 0.7))),
            (Bed::Storm, s.spawn(|| wav(noise_bed(17.0, 0.006, 0.09, 0.85, 0, 7), 0.8))),
        ];
        jobs.map(|(b, j)| (b, j.join().expect("audio synthesis")))
    });
    for (bed, src) in beds {
        commands.spawn((bed, AudioPlayer::new(sources.add(src)), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
    }
    let mut lp = 0.0f32;
    let splash = shot(0.9, 11, |t, r| {
        lp += (r.range(-1.0, 1.0) - lp) * (0.5 * (-t * 5.0).exp() + 0.04);
        lp * (t * 60.0).min(1.0) * (-t * 5.0).exp()
    });
    let mut lp = 0.0f32;
    let dip = shot(0.3, 12, |t, r| {
        lp += (r.range(-1.0, 1.0) - lp) * 0.2;
        (lp + 0.5 * (TAU * (420.0 + 900.0 * t) * t).sin()) * (t * 50.0).min(1.0) * (-t * 17.0).exp()
    });
    let knock = shot(0.25, 13, |t, r| ((TAU * 310.0 * t).sin() + 0.6 * (TAU * 790.0 * t).sin() + 0.4 * r.range(-1.0, 1.0) * (-t * 90.0).exp()) * (-t * 34.0).exp());
    let snap = shot(0.4, 14, |t, r| r.range(-1.0, 1.0) * ((-t * 70.0).exp() + 0.5 * (-(t - 0.05).abs() * 120.0).exp() + 0.3 * (-(t - 0.11).abs() * 90.0).exp()));
    let mut lp = 0.0f32;
    let caw = shot(1.0, 15, |t, r| {
        let u = t % 0.5;
        lp += (r.range(-1.0, 1.0) - lp) * 0.5;
        let f = 620.0 - 420.0 * u;
        let buzz = (0..7).map(|k| (TAU * f * (k + 1) as f32 * u).sin() / (1.0 + (k as f32 - 2.0).abs())).sum::<f32>();
        (buzz * 0.6 + lp) * (u * 40.0).min(1.0) * (1.0 - u / 0.34).max(0.0)
    });
    let bark = shot(0.75, 16, |t, r| {
        let u = t % 0.36;
        let f = 260.0 + 260.0 * (-u * 14.0).exp();
        let v: f32 = (1..6).map(|k| (TAU * f * k as f32 * u).sin() / k as f32).sum();
        (v + 0.5 * r.range(-1.0, 1.0)) * (u * 90.0).min(1.0) * (-u * 17.0).exp()
    });
    let chirp = shot(1.5, 17, |t, _| {
        let u = t % 0.19;
        let k = (t / 0.19) as i32;
        let f = 3100.0 + 520.0 * (k * 5 % 7) as f32 / 3.0 + 1600.0 * (u * 44.0).sin() * 0.25;
        (TAU * f * u).sin() * (u * 120.0).min(1.0) * (1.0 - u / 0.15).max(0.0) * (1.0 - t / 1.5)
    });
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let thunder = shot(5.5, 18, |t, r| {
        a += (r.range(-1.0, 1.0) - a) * (0.35 * (-t * 7.0).exp() + 0.018);
        b += (a - b) * 0.25;
        let roll = 0.6 + 0.4 * (t * 7.3).sin() * (t * 3.1).cos();
        b * roll * (t * 30.0).min(1.0) * (-t * 0.85).exp()
    });
    // Four rising notes on a small harp: you have won something.
    let mut fanfare = vec![0.0; RATE * 2];
    let mut rng = Rng::new(19);
    for (i, n) in [74, 78, 81, 86].into_iter().enumerate() {
        pluck(&mut fanfare, i as f32 * 0.085, n, 1.5, 0.8, 0.8, &mut rng);
        pluck(&mut fanfare, i as f32 * 0.085, n + 12, 1.0, 0.35, 0.9, &mut rng);
    }
    let mut add = |s, p| sources.add(wav(s, p));
    let mut voices: HashMap<Cry, Vec<_>> = HashMap::new();
    for (cry, s) in cries() {
        voices.entry(cry).or_default().push(add(s, 0.6));
    }
    commands.insert_resource(Sounds {
        splash: add(splash, 0.7), dip: add(dip, 0.5), knock: add(knock, 0.7), snap: add(snap, 0.8), caw: add(caw, 0.4), bark: add(bark, 0.55),
        chirp: add(chirp, 0.3), thunder: add(thunder, 0.9), fanfare: add(fanfare, 0.6), voices,
        spoken: speech::recordings(&sim.0).into_iter().map(|n| (n.clone(), server.load(format!("voices/{n}.wav")))).collect(),
    });
}

pub fn mix(time: Res<Time>, sim: Res<Sim>, phase: Res<State<Phase>>, storm: Res<Storm>, mut beds: Query<(&Bed, &mut AudioSink)>, mut level: Local<[f32; 5]>) {
    let g = &sim.0;
    let foam = g.river.sample(g.loc.s).foam;
    let pace = match phase.get() {
        Phase::Play => ((intensity(&sim) - 0.3) * 2.2).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let music = if *phase.get() == Phase::Loading { 0.0 } else { 0.42 };
    for (b, mut sink) in &mut beds {
        let (i, want) = match b {
            Bed::Calm => (0, music * (1.0 - pace)),
            Bed::Fast => (1, music * pace * 0.9),
            Bed::Water => (2, 0.32),
            Bed::Rapids => (3, 0.05 + 0.5 * foam),
            Bed::Storm => (4, 0.75 * storm.wind),
        };
        level[i] += (want - level[i]) * (1.0 - (-time.delta_secs() * 0.9).exp());
        sink.set_volume(Volume::Linear(level[i]));
    }
}

pub fn play(mut commands: Commands, events: Res<Happenings>, storm: Res<Storm>, sounds: Option<Res<Sounds>>, sim: Res<Sim>, speech: Res<Speech>) {
    let Some(s) = sounds else { return };
    let mut go = |h: &Handle<AudioSource>, v: f32, speed: f32| {
        commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(v)).with_speed(speed)));
    };
    // Others are heard from where they are.
    let loudness = |who: usize| {
        let far = sim.0.sticks[who].pos.distance(sim.0.pos);
        (1.0 / (1.0 + far * 0.22)) * (1.0 - far / 45.0).clamp(0.0, 1.0)
    };
    let vary = 0.9 + 0.2 * (sim.0.time * 7.7).fract();
    if storm.thunder {
        go(&s.thunder, 0.8, vary);
    }
    for (who, e) in &events.0 {
        let near = loudness(*who);
        if near < 0.03 {
            continue;
        }
        let mut go = |h: &Handle<AudioSource>, v: f32, speed: f32| go(h, v * near, speed);
        match *e {
            Event::Splash(p) => go(&s.splash, 0.3 + 0.7 * p, 1.25 - 0.4 * p),
            Event::Leap(_) => go(&s.splash, 0.45, 1.5),
            Event::Slapped => go(&s.splash, 0.9, 1.4),
            Event::Stroke(_) => go(&s.dip, 0.35, vary),
            Event::Knock(p) => go(&s.knock, 0.25 + 0.6 * p, vary),
            Event::LeafLost(_) => go(&s.snap, 0.25, 1.7),
            Event::TwigLost(_) => go(&s.snap, 0.7, vary),
            Event::Caw => go(&s.caw, 0.6, vary),
            Event::Bark => go(&s.bark, 0.6, vary),
            Event::Grabbed if matches!(sim.0.sticks[*who].mode, Mode::Held(c) if sim.0.creatures[c].kind == CreatureKind::Dog) => go(&s.bark, 0.6, vary),
            Event::Friend | Event::RobinLift | Event::Finish => go(&s.chirp, 0.7, 1.0),
            Event::Escaped => go(&s.splash, 0.6, 1.2),
            Event::Ramp(_) if *who == 0 => go(&s.fanfare, 0.75, 1.0),
            Event::Landed(_) if *who == 0 => go(&s.fanfare, 0.5, 1.5),
            _ => {}
        }
    }
    for line in &speech.0 {
        let near = loudness(line.who);
        if near < 0.03 {
            continue;
        }
        let wobble = 0.985 + 0.15 * (vary - 0.9);
        match &line.sound {
            Sound::Sung(cry, k) => {
                // Everybody has a pitch of their own.
                let own = if line.who == 0 { 1.0 } else { [0.78, 1.22, 0.9, 1.32, 0.84, 1.12, 0.72][line.who % 7] };
                if let Some(v) = s.voices.get(cry) {
                    go(&v[*k % v.len()], 0.75 * near, own * wobble);
                }
            }
            Sound::Spoken(name) => {
                // Gentler here, or the words would be lost.
                let own = if line.who == 0 { 1.0 } else { [0.93, 1.07, 1.0, 1.12, 0.96][line.who % 5] };
                if let Some(h) = s.spoken.get(name) {
                    go(h, 0.95 * near.sqrt(), own * wobble);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They cannot be judged by ear here, but they can be checked for clicks, silence and pitch.
    #[test]
    fn voices_are_clean_and_in_range() {
        for (cry, s) in cries() {
            let peak = s.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak.is_finite() && peak > 0.2, "{cry:?} is silent");
            assert!(s[0].abs() < peak * 0.05 && s[s.len() - 1].abs() < peak * 0.05, "{cry:?} clicks");
            let secs = s.len() as f32 / RATE as f32;
            assert!((0.15..1.5).contains(&secs), "{cry:?} lasts {secs} s");
            let crossings = s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 / secs;
            println!("{cry:?}: {secs:.2} s, peak {peak:.2}, {crossings:.0} upward crossings a second");
            assert!((250.0..3500.0).contains(&crossings), "{cry:?} is off pitch: {crossings}");
        }
    }
}
