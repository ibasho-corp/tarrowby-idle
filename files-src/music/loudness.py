"""Prints how loud the music is as each tune gives way to every other of its
mood, from the tracks alone: nothing is played.

    python files-src/music/loudness.py          (needs numpy and soundfile)

For each pair: the quietest second from six seconds before the change to eight
after it, in dB under the mood's own loudness, and when it is, in seconds from
the change. Then the quiet ending of every tune: how long before its end it was
last within 12 dB of its loudness. `crates/game/files/tunes.ron` holds what the
game does with it.
"""

import re
import sys
from pathlib import Path

try:
    import typing_extensions  # noqa: F401
except ImportError:  # soundfile only wants its `Self`, which Python has.
    import typing

    sys.modules["typing_extensions"] = typing
import numpy as np
import soundfile

ROOT = Path(__file__).resolve().parents[2]
FILES = ROOT / "crates/game/files"
BEFORE, AFTER = 6, 8


def number(text, name):
    return int(re.search(rf"\b{name}: (\d+)", text)[1])


def db(power):
    return 10 * np.log10(max(float(power), 1e-12))


def quietest(old, new, rate, lead, out, come):
    """The quietest second round the change, and when."""
    start = len(old) - lead * rate // 1000
    first, count = start - BEFORE * rate, AFTER * rate
    # The old tune goes round while it goes out.
    mix = np.concatenate([old, old[:count]])[first : start + count].copy()
    at = np.arange(count) * 1000 / rate
    mix[BEFORE * rate :] *= np.clip(1 - at / out, 0, 1)[:, None]
    mix[BEFORE * rate :] += new[:count] * np.clip(at / come, 0, 1)[:, None]
    power = np.concatenate([[0], np.cumsum((mix**2).mean(axis=1))])
    begins = np.arange(0, len(mix) - rate, rate // 10)
    seconds = (power[begins + rate] - power[begins]) / rate
    least = int(np.argmin(seconds))
    return db(seconds[least]), begins[least] / rate - BEFORE


def main():
    tunes = (FILES / "tunes.ron").read_text(encoding="utf-8")
    audio = (FILES / "audio.ron").read_text(encoding="utf-8")
    out, come, spare = (number(tunes, n) for n in ("out_ms", "in_ms", "spare_ms"))
    quiet = {k: int(v) for k, v in re.findall(r'"(\w+)": (\d+)', tunes)}
    pools = re.findall(r'\(id: "(\w+)", music: \[(.*?)\]\)', audio)
    ends = []
    for mood, names in pools:
        names = re.findall(r'"(\w+)"', names)
        read = {n: soundfile.read(ROOT / f"private/music/{n}.ogg") for n in names}
        own = {n: db((sound**2).mean()) for n, (sound, _) in read.items()}
        mean = sum(own.values()) / len(own)
        print(f"{mood}, {mean:.1f} dB")
        for a in names:
            sound, rate = read[a]
            lead = max(out, quiet[a] + come + spare) if a in quiet else out
            for b in names:
                if a != b:
                    low, at = quietest(sound, read[b][0], rate, lead, out, come)
                    print(f"  {a} > {b}: {low - mean:.0f} dB at {at:.1f} s")
            step = rate // 4
            parts = [sound[i : i + step] for i in range(0, len(sound) - step, step)]
            loud = [db((p**2).mean()) > own[a] - 12 for p in parts]
            ends.append((a, (len(loud) - 1 - max(np.flatnonzero(loud))) / 4))
    print("quiet endings, in seconds")
    for name, seconds in ends:
        print(f"  {name}: {seconds}")


main()
