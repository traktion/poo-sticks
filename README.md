# Poo Sticks

A stick man's race down a storm-swollen river, the Shimna in Tollymore Forest Park.
The river follows its real course for 1.9 km, from above the Spinkwee to just past the Ivy Bridge, and falls the real 41 m.

```sh
python3 tools/fetch_assets.py     # once, if assets/polyhaven is missing (about 55 MB, CC0)
python3 tools/build_course.py     # only to rebuild the river from survey data (about 5 MB)
cargo run
```

## Controls

| | In the water | On land |
| --- | --- | --- |
| Left / Right (or A / D) | Tap to paddle that side, hold to dig in and pivot | Turn; tap alternately to scramble |
| Up (or W) | | Run |
| Down (or S) | With a tap: paddle backwards | Back up |
| Space | | Jump |

Enter skips the intro. A gamepad works too, with the triggers as paddles. 

## Staying out of trouble

- **Dogs and beavers** swim faster than you. Stop paddling, let one get close, then tap once on its side to slap water in
  its face. Two slaps see it off. If you are grabbed, tap left, right, left, right.
- **Stone ramps** in the rapids and gorges pay 200 to 400 points each, more for speed, plus 100 for landing nose first.
- **Other sticks** share the river. Some you catch up, some come past you. They hit rocks and get chased as well.

## Useful options

`--skip-intro`, `--autoplay`, `--start 500`, `--size 1920x1080`, `--quality low`, `--no-reflections`, `--fps`, `--camera`. See `--help`.

Measured at 1280x720 on integrated Radeon graphics, laptop in performance mode: `medium` (the default) about 20 to 27 fps,
`--quality low` about 30, both with an IDE and other programs open. Power-saving mode is noticeably slower.
`high` is meant for a dedicated graphics card.

## Places to start from

`--start` takes metres downstream: Parnell's Bridge 10, footbridge 580, stepping stones 1090, Hermitage 1550,
Old Bridge 2010, Foley's Bridge 2310, Ivy Bridge 2770.

## Map data and licences

- The code is under the [MIT licence](LICENSE). The map data and art below keep their own terms.
- `crates/sim/data/course.txt`: contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright),
  available under the [Open Database License](https://opendatacommons.org/licenses/odbl/1-0/). If you publish the game,
  keep the credit and offer this file under the same licence.
- Heights in both files in `crates/sim/data`: contains public sector information licensed under the
  [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/)
  (Land & Property Services, OSNI 10 m DTM).
- Everything in `assets/polyhaven` is CC0 (public domain), from [Poly Haven](https://polyhaven.com). See `SOURCES.md` there.

## Tests

`cargo test -p sticks-sim` plays the whole course with several computer players and with no player at all.
`cargo test -p poo-sticks` rides the camera down the river, checking it never loses the stick man, and checks the voices.
