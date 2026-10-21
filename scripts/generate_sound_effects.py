#!/usr/bin/env python3
"""Regenerate Momo's original, offline WAV sound effects using Python stdlib."""

from __future__ import annotations

import math
import random
import struct
import wave
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "assets" / "sounds"
RATE = 24_000
RNG = random.Random(231021)


def bell(frequency: float, start: float, duration: float, amplitude: float = 0.3,
         decay: float = 5.5, bend: float = 0.0) -> tuple[float, callable]:
    def sample(t: float) -> float:
        elapsed = t - start
        if elapsed < 0 or elapsed >= duration:
            return 0.0
        envelope = min(1.0, elapsed / 0.012) * math.exp(-decay * elapsed)
        phase = 2 * math.pi * frequency * (elapsed + bend * elapsed * elapsed / 2)
        tone = math.sin(phase) + 0.28 * math.sin(phase * 2.01 + 0.2)
        tone += 0.09 * math.sin(phase * 3.97 + 0.6)
        return amplitude * envelope * tone / 1.37
    return start + duration, sample


def soft_pop(start: float, upward: bool = False) -> tuple[float, callable]:
    duration = 0.18 if not upward else 0.27
    base = 520 if not upward else 420
    def sample(t: float) -> float:
        elapsed = t - start
        if elapsed < 0 or elapsed >= duration:
            return 0.0
        fraction = elapsed / duration
        envelope = (1 - fraction) ** 2 * min(1.0, elapsed / 0.004)
        frequency = base * (1.18 - 0.55 * fraction)
        tone = math.sin(2 * math.pi * frequency * elapsed)
        noise = (RNG.random() * 2 - 1) * math.exp(-elapsed * 55) * 0.07
        return 0.31 * envelope * tone + noise * envelope
    return start + duration, sample


def render(name: str, duration: float, voices: list[tuple[float, callable]]) -> None:
    frames = round(duration * RATE)
    samples = []
    for frame in range(frames):
        t = frame / RATE
        value = sum(voice(t) for _, voice in voices)
        # Soft safety limiter and a quiet 4 ms tail avoid clicks at the file edge.
        tail = min(1.0, max(0.0, (duration - t) / 0.004))
        value = math.tanh(value * 1.25) * tail * 0.78
        samples.append(struct.pack("<h", max(-32767, min(32767, round(value * 32767)))))

    OUTPUT.mkdir(parents=True, exist_ok=True)
    with wave.open(str(OUTPUT / name), "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(RATE)
        wav.writeframes(b"".join(samples))


def cue(notes: list[tuple[float, float, float, float]], duration: float,
        name: str, decay: float = 5.5) -> None:
    voices = [bell(freq, start, length, amp, decay) for freq, start, length, amp in notes]
    render(name, duration, voices)


def main() -> None:
    cue([(1047, 0.00, .25, .25), (1319, .075, .28, .22),
         (1760, .16, .40, .19)], .62, "headpat.wav", 6.2)

    render("pop.wav", .20, [soft_pop(0.0)])

    cue([(523, 0.00, .30, .17), (659, .10, .32, .16),
         (784, .20, .38, .15), (1047, .31, .48, .13)], .86,
        "happy.wav", 4.5)

    cue([(440, 0.00, .26, .21), (349, .055, .30, .19),
         (294, .12, .31, .16)], .54, "pout.wav", 6.3)

    cue([(587, 0.00, .34, .16), (740, .14, .38, .15),
         (880, .29, .45, .14), (1175, .43, .55, .12)], 1.04,
        "welcome.wav", 4.0)

    cue([(784, 0.00, .30, .15), (659, .18, .34, .14),
         (523, .37, .38, .13), (392, .56, .48, .11)], 1.02,
        "goodbye.wav", 4.2)

    cue([(784, 0.00, .27, .19), (988, .10, .32, .18),
         (1175, .22, .48, .16)], .76, "task-complete.wav", 5.2)

    cue([(659, 0.00, .26, .16), (784, .12, .29, .16),
         (988, .24, .34, .16), (988, .56, .34, .17),
         (1319, .68, .55, .17)], 1.28, "timer-complete.wav", 4.4)


if __name__ == "__main__":
    main()
