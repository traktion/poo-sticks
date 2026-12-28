//! What the sticks say. Each line is chosen once, here, so that the words over a stick's head are the
//! words you hear. Exclamations are sung by `audio.rs`; the rest were recorded by tools/make_voices.py.
use crate::{Happenings, Sim};
use bevy::prelude::*;
use sticks_sim::{CreatureKind, CreatureState, Cry, Event, Game};

#[derive(Clone, PartialEq, Debug)]
pub enum Sound {
    /// Which version of a sung cry; the audio wraps it to however many there are.
    Sung(Cry, usize),
    /// A recording in assets/voices, without its extension.
    Spoken(String),
}

pub struct Line {
    pub who: usize,
    /// Empty for the player's own yelps, which need no caption.
    pub text: String,
    pub sound: Sound,
}

/// Lines begun this frame.
#[derive(Resource, Default)]
pub struct Speech(pub Vec<Line>);

const VOICES: [&str; 3] = ["awb", "slt", "rms"];
const HELLOS: [&str; 10] = [
    "Hiya!", "Grand day for it!", "Mind the dogs!", "Lovely bark!", "See you at the oak!", "Keep your leaves on!", "Watch for beavers!", "Bit wet, isn't it?",
    "After you!", "Nice twigs!",
];

fn slug(text: &str) -> String {
    let words: String = text.to_lowercase().chars().filter(|c| *c != '\'').map(|c| if c.is_ascii_lowercase() { c } else { ' ' }).collect();
    words.split_whitespace().collect::<Vec<_>>().join("_")
}

/// Every line for a cry. `Some` is the sung version that goes with it; `None` has a recording.
fn lines(cry: Cry, hunter: Option<CreatureKind>) -> Vec<(&'static str, Option<usize>)> {
    match cry {
        Cry::Hello => HELLOS.map(|h| (h, None)).into(),
        Cry::Whoop => vec![("Whoop!", Some(0)), ("Whoop whoop!", Some(1)), ("Woohoo!", Some(2))],
        Cry::Whee => vec![("Wheeee!", Some(0)), ("Faster!", None), ("Wheeee!", Some(1))],
        Cry::Woah => vec![("Woooah!", Some(0)), ("Woooah!", Some(1))],
        Cry::Worry => match hunter {
            Some(CreatureKind::Dog) => vec![("Nice doggy...", None), ("Uh-oh...", Some(0)), ("Oh no, oh no!", None)],
            Some(CreatureKind::Beaver) => vec![("Not the dam!", None), ("Uh-oh...", Some(0)), ("Oh no, oh no!", None)],
            _ => vec![("Uh-oh...", Some(0)), ("Oh no, oh no!", None)],
        },
        Cry::Eek => vec![("Eek!", Some(0)), ("Eek! Eek!", Some(1))],
        Cry::Help => vec![("Help!", None), ("Get off!", None), ("Put me down!", None)],
        Cry::Ow => vec![("Ow!", Some(0)), ("Oof!", Some(1))],
        Cry::Phew => vec![("Phew!", Some(0))],
        Cry::Giggle => vec![("Hee hee!", Some(0))],
        Cry::Yay => vec![("Made it!", None)],
    }
}

fn hunter(g: &Game, who: usize) -> Option<CreatureKind> {
    let at = g.sticks[who].pos;
    g.creatures
        .iter()
        .filter(|c| c.prey == who && c.state == CreatureState::Active)
        .min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at)))
        .map(|c| c.kind)
}

fn nearest(g: &Game) -> Option<usize> {
    let far = |i: usize| g.sticks[i].pos.distance_squared(g.pos);
    (1..g.sticks.len()).filter(|&i| g.afloat(i) && g.met & (1 << i) != 0).min_by(|&i, &j| far(i).total_cmp(&far(j)))
}

fn choose(g: &Game, who: usize, cry: Cry, turn: usize) -> Line {
    if who == 0 {
        return match nearest(g).filter(|_| cry == Cry::Hello) {
            Some(i) => {
                let text = format!("Hello, {}!", g.fellows[i - 1].name);
                Line { who, sound: Sound::Spoken(slug(&text)), text }
            }
            None => Line { who, text: String::new(), sound: Sound::Sung(cry, turn) },
        };
    }
    let all = lines(cry, hunter(g, who));
    let (text, sung) = all[turn % all.len()];
    let sound = match sung {
        Some(k) => Sound::Sung(cry, k),
        None => Sound::Spoken(format!("{}_{}", slug(text), VOICES[who % 3])),
    };
    Line { who, text: text.into(), sound }
}

pub fn compose(events: Res<Happenings>, sim: Res<Sim>, mut speech: ResMut<Speech>, mut turn: Local<usize>) {
    speech.0.clear();
    for (who, e) in &events.0 {
        if let Event::Cry(cry) = *e {
            *turn += 1;
            speech.0.push(choose(&sim.0, *who, cry, *turn));
        }
    }
}

/// Every recording the game can ask for.
pub fn recordings(g: &Game) -> Vec<String> {
    use Cry::*;
    let mut all: Vec<String> = g.fellows.iter().map(|f| slug(&format!("Hello, {}!", f.name))).collect();
    for cry in [Whoop, Whee, Woah, Worry, Eek, Help, Ow, Phew, Hello, Giggle, Yay] {
        for hunter in [None, Some(CreatureKind::Dog), Some(CreatureKind::Beaver)] {
            for (text, _) in lines(cry, hunter).into_iter().filter(|l| l.1.is_none()) {
                all.extend(VOICES.map(|v| format!("{}_{v}", slug(text))));
            }
        }
    }
    all.sort();
    all.dedup();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_its_recording_and_no_recording_is_spare() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/voices");
        let mut there: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(|f| f.unwrap().file_name().to_str()?.strip_suffix(".wav").map(String::from)).collect();
        there.sort();
        assert_eq!(recordings(&Game::new()), there);
    }
}
