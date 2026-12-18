"""Makes the Outage Guard chime (chime.wav). Needs:  pip install numpy

Examples (run from the project folder):
  python tools/make_chime.py                       # default sound, saved as chime.wav
  python tools/make_chime.py --note G5 --play      # higher note, then play it (Windows)
  python tools/make_chime.py --decay 0.2 --out try.wav --play

Options
  --note    pitch: a name like E5 or F#4, or a number in Hz      (default E5)
  --length  total seconds                                       (default 0.6)
  --attack  seconds to swell in; larger = softer start          (default 0.06)
  --decay   seconds to fade; larger = rings longer              (default 0.11)
  --bright  0 = warm and round, 1 = bright and glassy           (default 0.45)
  --level   loudness from 0 to 1                                (default 0.5)
To use a new sound in the app, save it as chime.wav next to Cargo.toml and rebuild.
"""
import argparse, os, wave
import numpy as np

SR = 44100
SEMITONE = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def hz(text):
    try:
        return float(text)
    except ValueError:
        n, rest = SEMITONE[text[0].upper()], text[1:]
        if rest[:1] == "#":
            n, rest = n + 1, rest[1:]
        elif rest[:1] == "b":
            n, rest = n - 1, rest[1:]
        return 440.0 * 2 ** ((n - 9 + 12 * (int(rest) - 4)) / 12)


def make(f, length, attack, decay, bright, level):
    t = np.arange(int(SR * length)) / SR
    swell = np.where(t < attack, np.sin(np.pi / 2 * np.minimum(t / attack, 1)) ** 2, 1.0)
    tone = np.sin(2 * np.pi * f * t) + 0.5 * np.sin(2 * np.pi * f * 1.0023 * t)   # slight detune: warmth
    tone += bright * np.sin(2 * np.pi * 2 * f * t) * np.exp(-t / (decay * 0.5))   # fast-fading overtone: sparkle
    out = swell * np.exp(-t / decay) * tone
    out *= level / np.abs(out).max()
    fade = int(SR * 0.04)
    out[-fade:] *= np.linspace(1, 0, fade)
    return out


def main():
    p = argparse.ArgumentParser(description="Make the Outage Guard chime")
    p.add_argument("--note", default="E5"); p.add_argument("--length", type=float, default=0.6)
    p.add_argument("--attack", type=float, default=0.06); p.add_argument("--decay", type=float, default=0.11)
    p.add_argument("--bright", type=float, default=0.45); p.add_argument("--level", type=float, default=0.5)
    p.add_argument("--out", default="chime.wav"); p.add_argument("--play", action="store_true")
    a = p.parse_args()
    out = make(hz(a.note), a.length, a.attack, a.decay, a.bright, a.level)
    with wave.open(a.out, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes((out * 32767).astype("<i2").tobytes())
    print(f"Saved {os.path.abspath(a.out)}  ({len(out) / SR:.2f} s, {hz(a.note):.0f} Hz)")
    if a.play:
        try:
            import winsound
            winsound.PlaySound(a.out, winsound.SND_FILENAME)
        except ImportError:
            print("Playing needs Windows. Open the file to listen.")


if __name__ == "__main__":
    main()
