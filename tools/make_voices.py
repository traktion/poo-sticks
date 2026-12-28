#!/usr/bin/env python3
"""Records everything the sticks say in words, into assets/voices.

Needs ffmpeg built with the Flite speech engine (Ubuntu's is). Downloads nothing. The lines live here
and in crates/game/src/speech.rs, whose tests check that every line there has its recordings.
"""
import array, math, pathlib, re, subprocess, wave

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/voices"
# Flite's voices, and how much smaller than a person each stick is.
VOICES = {"awb": 1.42, "slt": 1.22, "rms": 1.5}
PLAYER = ("awb", 1.3)
# Lilt: playback speed at the start, middle and end, relative to the voice's own.
CHEERY, URGENT, WORRIED = (0.96, 1.12, 1.0), (1.02, 1.2, 1.12), (1.06, 0.98, 0.9)
LINES = {
    "Hiya!": ("Hi yah!", CHEERY), "Grand day for it!": (None, CHEERY), "Mind the dogs!": (None, URGENT), "Lovely bark!": (None, CHEERY),
    "See you at the oak!": (None, CHEERY), "Keep your leaves on!": (None, CHEERY), "Watch for beavers!": (None, URGENT),
    "Bit wet, isn't it?": (None, (0.96, 1.0, 1.2)), "After you!": (None, CHEERY), "Nice twigs!": (None, CHEERY), "Faster!": (None, URGENT),
    "Nice doggy...": (None, WORRIED), "Not the dam!": (None, URGENT), "Oh no, oh no!": (None, WORRIED), "Help!": (None, URGENT),
    "Get off!": (None, URGENT), "Put me down!": (None, URGENT), "Made it!": (None, CHEERY),
}
NAMES = ["Rowan", "Hazel", "Twiggy", "Alder", "Sprig", "Bramble", "Woody", "Willow", "Spindle", "Ash", "Splinter", "Birch", "Knot", "Holly", "Barky", "Sorrel",
         "Clover", "Fern", "Mossy", "Acorn", "Nettle", "Reed", "Thorn", "Maple"]
RATE = 22050


def slug(text):
    return re.sub(r"[^a-z]+", "_", text.lower().replace("'", "")).strip("_")


def say(text, voice, small, lilt, path):
    # Slow the speech first, because making the voice smaller also speeds it up.
    # Text goes in by file, so that no punctuation can be taken for filter syntax.
    note = OUT / "line.txt"
    note.write_text(text)
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"flite=textfile={note}:voice={voice}", "-af", f"rubberband=tempo={0.94 / small:.3f}:formant=preserved",
         "-ar", str(RATE), "-ac", "1", "-f", "s16le", "-"], check=True, capture_output=True).stdout
    note.unlink()
    s = array.array("h", raw)
    loud = max(map(abs, s))
    keep = [i for i, x in enumerate(s) if abs(x) > loud * 0.02]
    s = s[max(keep[0] - 200, 0):keep[-1] + 900]
    out, at = [], 0.0
    while at < len(s) - 1:
        u = at / len(s)
        k = lilt[0] + (lilt[1] - lilt[0]) * math.sin(min(u * 2, 1) * math.pi / 2) if u < 0.5 else lilt[1] + (lilt[2] - lilt[1]) * (1 - math.cos((u - 0.5) * math.pi))
        i = int(at)
        out.append(s[i] + (s[i + 1] - s[i]) * (at - i))
        at += small * k
    n = len(out)
    peak = max(map(abs, out))
    ends = [min(1, i / 120, (n - 1 - i) / 500) for i in range(n)]
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(RATE)
        w.writeframes(array.array("h", [int(x / peak * 26000 * e) for x, e in zip(out, ends)]).tobytes())
    return n / RATE


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    total = []
    for line, (spoken, lilt) in LINES.items():
        for v, small in VOICES.items():
            total.append((say(spoken or line, v, small, lilt, OUT / f"{slug(line)}_{v}.wav"), line, v))
    for name in NAMES:
        total.append((say(f"Hello, {name}!", *PLAYER, CHEERY, OUT / f"hello_{slug(name)}.wav"), name, "player"))
    print(f"{len(total)} recordings, {min(total)} to {max(total)}")


if __name__ == "__main__":
    main()
