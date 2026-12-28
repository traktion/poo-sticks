# Design notes

## Engine decision (2026-12-27)

The brief asked for Unreal Engine with Rust, "if a better language is preferable, tell me".

- **Unreal's native language is C++.** It has no official Rust support.
- **The development laptop has an integrated Radeon GPU.** Epic strongly recommends a dedicated, high-VRAM
  card for Unreal on Linux.
- **Decision (agreed):** prototype in Rust on the [Bevy](https://bevy.org) engine.

The rules of the game live in `crates/sim`, which knows nothing about Bevy. If the project moves to Unreal, that
crate can be built as a static library with a C interface, and Unreal would replace only `crates/game`.

## Layout

| Path | What it is |
| --- | --- |
| `crates/sim/src/river.rs` | The course: loads the surveyed line, adds sections, falls, flow field, rocks, ramps, whirlpools |
| `crates/sim/src/stick.rs` | One stick: buoyancy, drag, paddling, collisions, ramps, running on land, robin rescue |
| `crates/sim/src/game.rs` | Everyone on the river: the player, 16 fellow sticks, greetings, cries, scoring |
| `crates/sim/src/creatures.rs` | Crow, trout, beaver, dog and otter behaviour |
| `crates/sim/src/bot.rs` | An average computer player, for tests, `--autoplay` and the fellow sticks |
| `crates/game/src/world.rs` | Terrain, water, trees, rocks, bridges, undergrowth |
| `crates/game/src/craft.rs` | Rough stones and round timbers, which the next two are built from |
| `crates/game/src/bridges.rs` | The four stone bridges, the footbridge and the stepping stones |
| `crates/game/src/hermitage.rs` | The Hermitage, stone by stone, with its cliff, ivy and walkway |
| `crates/game/src/director.rs` | Intro, outro, weather, reflections |
| `crates/game/src/chase.rs` | The chase camera: a slack spring in rapids, dunkings, water on the lens |
| `crates/game/src/coats.rs` | Painted fur, feathers and scales |
| `crates/game/src/hero.rs`, `beasts.rs`, `fx.rs` | Characters, spray, rain, wet lens |
| `crates/game/src/speech.rs` | Chooses each line, for both the caption and the voice |
| `crates/game/src/audio.rs` | Synthesised music, sounds and stick voices |
| `assets/voices` | Spoken lines, made with the Flite speech engine by `tools/make_voices.py` |
| `assets/polyhaven` | CC0 scans, listed in `SOURCES.md`, fetched by `tools/fetch_assets.py` |

## How the physics works

- The stick is sampled at five points along its length. Each point feels drag from the water moving past it. Water
  slides along a stick easily and pushes hard across it, so a stick caught between fast and slow water turns by itself.
- The flow speeds up mid-stream, bends around rocks and leaves slack water behind them.
- A **tap** is a paddle stroke: forward, and it turns the nose away from that side. Alternating taps build power.
- A **hold** digs the paddle in: it brakes, and swings the nose towards that side.

## Setting: what is real and what is designed

`tools/build_course.py` turns survey data into `crates/sim/data`.

| Real | Source |
| --- | --- |
| The river's line and bends (smoothed by up to 4 m) | OpenStreetMap |
| Overall fall and where it is steep | OSNI 10 m terrain model |
| Shape of the valley | OSNI 10 m terrain model |
| Positions of Parnell's Bridge, the footbridge, the Spinkwee, stepping stones, Hermitage, Old Bridge, Foley's Bridge, Ivy Bridge | OpenStreetMap |
| Form of Foley's Bridge, Parnell's Bridge, the footbridge and the stepping stones | Photographs |
| Form of the Old Bridge and Ivy Bridge | Descriptions in their listed-building records |
| Conifers on the right bank, broadleaves on the left | Aerial film |
| Bedrock shelves, cobble bars and leaf litter along the banks | Drone film of the river |
| Form of the Hermitage, its cave, pier and walkway | A photograph taken from across the river |

| Designed | Why |
| --- | --- |
| Widths, depths, rocks, individual waterfalls, rock walls | No open source records them. Falls are placed where the surveyed slope is too steep for a run |
| Sizes of the bridges and Hermitage | The records give no dimensions |
| Section names other than the landmarks, beaver dam, gravel shallows, whirlpools, creatures | Play |
| Tree positions | Scattered; the mix is not surveyed |

The 10 m terrain cannot show the ravine walls, so `wall_of` in `river.rs` adds them. The map and terrain can disagree
by about 10 m sideways, so the river takes its height from the lowest ground within 16 m of the mapped line.

The 1 m LiDAR of the area starts at about the Ivy Bridge and does not cover this stretch.
TripAdvisor photos are copyrighted, so none are used.
