"""The game's recorded sounds, cut and mixed from two of Kenney's packs (CC0).

    python files-src/sfx/make.py <folder with both packs unpacked>
    python files-src/sfx/make.py own     only those made here, from noise
    python files-src/sfx/make.py <folder> carve saw     only these

Needs numpy and soundfile. Each sound of SOUNDS is a mix of parts: a file of a
pack, how loud, how fast (0.9 is a little lower) and when it starts. All come
out mono, trimmed, faded and as loud as each other, in crates/game/files/sfx:
by their plain level, or for those of HEARD, whose takes differ in brightness,
by how loud an ear finds them.
The water, the bellows, the file, the hiss and the cloth are made here, from
noise. No part may ring
with a note of its own but metal's: a note under a blow sounds like a horn.
"""
import glob
import os
import sys

import numpy as np
import soundfile as sf

SR = 44100
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "game", "files", "sfx")
FILES = {}
# Sounds whose takes are set to one loudness as heard, and that loudness in dB.
HEARD, LOUD = ("carve", "saw", "pan", "knock"), -19
# Sounds that start softly: cut mid-wave, a soft one begins with a tick.
SOFT = ("dough", "rustle")


def load(name):
    a, sr = sf.read(FILES[name])
    a = a.mean(1) if a.ndim > 1 else a
    if sr != SR:
        a = np.interp(np.arange(0, len(a), sr / SR), np.arange(len(a)), a)
    loud = np.nonzero(np.abs(a) > np.abs(a).max() * 0.05)[0]
    a = a[max(0, loud[0] - 60):]
    return a / np.abs(a).max()


def at_speed(a, speed):
    return np.interp(np.arange(0, len(a) - 1, speed), np.arange(len(a)), a)


def band(a, low, high):
    """`a` between two pitches, softly cut."""
    w, f = np.fft.rfft(a), np.fft.rfftfreq(len(a), 1 / SR)
    w *= 1 / (1 + (low / np.maximum(f, 1)) ** 4) / (1 + (f / high) ** 4)
    return np.fft.irfft(w, len(a))


def heard(a):
    """`a` as an ear weighs its pitches (the K-weighting of ITU-R BS.1770)."""
    f = np.fft.rfftfreq(len(a) + SR, 1 / SR)
    z = np.exp(-2j * np.pi * f / 48000)
    shelf = (1.53512485958697 - 2.69169618940638 * z + 1.19839281085285 * z ** 2) / (1 - 1.69065929318241 * z + 0.73248077421585 * z ** 2)
    low = (1 - z) ** 2 / (1 - 1.99004745483398 * z + 0.99007225036621 * z ** 2)
    return np.fft.irfft(np.fft.rfft(a, len(a) + SR) * shelf * low, len(a) + SR)


def loudest(a):
    """The level of the loudest tenth of a second of `a`."""
    k = SR // 10
    return np.sqrt(np.convolve(a * a, np.ones(k) / k, "valid").max())


def as_loud(a, db):
    """`a` at `db` as heard, its peaks bent softly where they would pass 0.89."""
    want = 10 ** ((db + 0.691) / 20)
    for _ in range(40):
        a = a * want / loudest(heard(a))
        if np.abs(a).max() <= 0.89:
            break
        a = 0.85 * np.tanh(a / 0.85)
    return a


def water(seed, plop):
    """A splash: a burst of noise that falls, and drops after it."""
    r, n = np.random.default_rng(seed), int(SR * 0.6)
    t = np.arange(n) / SR
    out = band(r.normal(size=n), 500, 3800) * np.exp(-t * 11) * np.minimum(t / 0.012, 1)
    out = out / np.abs(out).max() * 0.8
    out += band(r.normal(size=n), 120, 420) * np.exp(-t * 18) * plop
    for _ in range(7):
        s, k = int(r.uniform(0.12, 0.42) * SR), int(0.03 * SR)
        u = np.arange(k) / SR
        drop = np.sin(2 * np.pi * (r.uniform(700, 1500) * u + 9000 * u * u)) * np.exp(-u * 160)
        out[s:s + k] += drop * r.uniform(0.06, 0.16)
    return out / np.abs(out).max()


def breath(seed):
    """Bellows: air that swells and falls, and the fire answering it."""
    r, n = np.random.default_rng(seed), int(SR * 0.62)
    t = np.arange(n) / SR
    out = band(r.normal(size=n), 180, 900) * np.sin(np.minimum(t / 0.46, 1) * np.pi) ** 1.5
    out = out / np.abs(out).max()
    for _ in range(9):
        s, k = int(r.uniform(0.12, 0.5) * SR), int(0.012 * SR)
        out[s:s + k] += band(r.normal(size=k), 900, 5000) * np.exp(-np.arange(k) / k * 6) * r.uniform(0.1, 0.3)
    return out / np.abs(out).max()


def rasp(seed):
    """A stroke of a file: its teeth pass one after another, slower at the end."""
    r, n = np.random.default_rng(seed), int(SR * 0.24)
    t = np.arange(n) / SR
    teeth = 0.45 + 0.55 * np.abs(np.sin(np.pi * (r.uniform(105, 125) * t - 70 * t * t)))
    out = band(r.normal(size=n), 1400, 4600) * teeth * np.sin(np.minimum(t / 0.22, 1) * np.pi) ** 0.7
    return out / np.abs(out).max()


def hiss(seed):
    """Something hot in water: a burst of steam that dies away, bubbling."""
    r, n = np.random.default_rng(seed), int(SR * 0.95)
    t = np.arange(n) / SR
    bubbles = 0.65 + 0.35 * band(r.normal(size=n), 8, 26) / 0.03
    out = band(r.normal(size=n), 1800, 6500) * np.exp(-t * 4.2) * np.minimum(t / 0.02, 1)
    out *= np.clip(bubbles, 0.2, 1.4)
    return out / np.abs(out).max()


def cloth(seed):
    """A stroke of a cloth over something hard."""
    r, n = np.random.default_rng(seed), int(SR * 0.26)
    t = np.arange(n) / SR
    out = band(r.normal(size=n), 500, 2300) * np.sin(np.minimum(t / 0.25, 1) * np.pi) ** 1.2
    return out / np.abs(out).max()


# name: seconds, parts of (file, loudness, speed, start in seconds).
S = {}
for i, (a, b, v) in enumerate(((0, 0, 1.0), (1, 2, 0.94), (3, 4, 1.05)), 1):
    S[f"chop_{i}"] = 0.34, [("chop", 1, v, 0), (f"impactWood_heavy_00{a}", 0.7, 1, 0.004), (f"impactWood_medium_00{b}", 0.35, 1, 0.004)]
for i, (a, c) in enumerate(((3, 1), (2, 2), (4, 3)), 1):
    # Low rubble under a dry crack: the snow's crunch has no note at all.
    S[f"pick_{i}"] = 0.5, [(f"impactMining_00{a}", 0.9, 1.25, 0), (f"footstep_snow_00{c}", 0.9, 1.9, 0), ("chop", 0.3, 1.5, 0)]
for i, v in enumerate((1.0, 0.92, 1.08), 1):
    S[f"saw_{i}"] = 0.3, [("clothBelt" if i != 2 else "clothBelt2", 1, v * 1.5, 0)]
S["carve_1"] = 0.3, [("knifeSlice", 1, 1.15, 0)]
S["carve_2"] = 0.3, [("knifeSlice2", 1, 1.1, 0)]
S["carve_3"] = 0.3, [("drawKnife3", 1, 1.2, 0)]
for i in (1, 2, 3):
    S[f"anvil_{i}"] = 0.42, [(f"impactMetal_heavy_00{i}", 1, 0.95, 0), (f"impactPlate_light_00{i}", 0.35, 1.2, 0), (f"impactPlank_medium_00{i}", 0.3, 1, 0)]
for i, v in enumerate((1.0, 1.1, 1.2), 1):
    S[f"knock_{i}"] = 0.24, [("impactPlank_medium_001", 1, 1.1 * v, 0), ("impactWood_medium_001", 0.8, v, 0)]
for i, g in enumerate((1, 2, 4), 1):
    S[f"dig_{i}"] = 0.42, [(f"footstep_snow_00{i}", 1, 0.85, 0), (f"impactSoft_medium_00{i}", 0.5, 1, 0.01), (f"footstep_grass_00{g}", 0.5, 0.8, 0.13)]
    S[f"rustle_{i}"] = 0.34, [(f"footstep_grass_00{g}", 1, 1.25, 0), (f"footstep_grass_00{(g + 2) % 5}", 0.6, 1.5, 0.09)]
    S[f"pan_{i}"] = 0.5, [(f"metalPot{i}", 1, 1.15, 0), ("impactSoft_medium_001", 0.3, 1, 0)]
    S[f"dough_{i}"] = 0.3, [(f"impactSoft_medium_00{i}", 1, 1, 0), (f"cloth{i}", 0.7, 1.2, 0)]
    S[f"grind_{i}"] = 0.5, [(f"footstep_snow_00{i}", 1, 0.55, 0), (f"footstep_concrete_00{i}", 0.4, 0.6, 0.12)]
S["botched"] = 0.24, [("dropLeather", 1, 0.9, 0)]
S["block"] = 0.3, [("impactWood_heavy_002", 1, 1, 0), ("impactPlate_light_003", 0.4, 1.1, 0)]
for i in (1, 2, 3):
    S[f"hit_{i}"] = 0.3, [(f"impactPunch_medium_00{i}", 1, 1.05, 0)]


def main():
    own, only = sys.argv[1] == "own", tuple(sys.argv[2:])
    for f in glob.glob(os.path.join(sys.argv[1], "**", "*.ogg"), recursive=True):
        FILES[os.path.basename(f)[:-4]] = f
    made = {}
    for name, (length, parts) in ({} if own else S).items():
        out = np.zeros(int(SR * length))
        for file, loud, speed, start in parts:
            a = at_speed(load(file), speed) * loud
            s = int(start * SR)
            a = a[: len(out) - s]
            out[s:s + len(a)] += a
        made[name] = out
    for i, plop in enumerate((0.5, 0.8, 0.3), 1):
        if not own:
            made[f"splash_{i}"] = water(i, plop)
        made[f"bellows_{i}"], made[f"file_{i}"], made[f"rub_{i}"] = breath(i), rasp(i), cloth(i)
    made["hiss_1"], made["hiss_2"] = hiss(1), hiss(2)
    if only:
        made = {name: a for name, a in made.items() if name.startswith(only)}
    for name, a in made.items():
        fade = np.ones(len(a))
        k = int(len(a) * 0.35)
        fade[-k:] = np.cos(np.linspace(0, np.pi / 2, k)) ** 2
        if name.startswith(SOFT):
            fade[:132] = np.linspace(0, 1, 132)
        a = band(a, 120 if name.startswith("pick") else 70, 9000) * fade
        # As loud as each other over their loudest tenth of a second.
        if name.startswith(HEARD):
            a = as_loud(a, LOUD)
        else:
            a = a * min(0.13 / loudest(a), 0.89 / np.abs(a).max())
        sf.write(os.path.join(OUT, name + ".ogg"), a, SR, format="OGG", subtype="VORBIS")
    print(len(made), "sounds")


main()
