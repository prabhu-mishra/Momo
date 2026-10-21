# Runtime assets

## Sound effects

`sounds/` contains the original short WAV cues used by `services/SoundEffects.qml`:

```text
headpat.wav         soft, rising sparkle chime for headpats
pop.wav             tiny rounded pop for deliberate context/menu interaction
happy.wav           light major-key chime for happy reactions
pout.wav            gentle descending boop for playful/pout reactions
welcome.wav         warm rising greeting chime
goodbye.wav         soft descending farewell chime
task-complete.wav   short, bright task confirmation
timer-complete.wav  distinct two-part timer/focus completion cue
```

These are generated specifically for Momo by `scripts/generate_sound_effects.py`,
which uses only the Python standard library (`math`, `random`, `struct`, `wave`,
and `pathlib`). The fixed random seed makes the synthesized pop repeatable. No
third-party recording, sample, sound pack, or voice is included; the generator
and WAV files are original project material under the repository's code
license (`GPL-3.0-only`). No third-party audio attribution is required.

Regenerate the files from the repository root with:

```sh
python3 scripts/generate_sound_effects.py
```

The runtime uses Qt Multimedia `SoundEffect` and local WAV paths. The effect
players are created on first use; if Qt reports an unavailable audio output or
an asset error, playback is skipped without interrupting Momo.

## Character artwork

`expressions/` contains the canonical PNGs used by
`components/MomoCharacter.qml`:

```text
idle.png          <- source/Pastel Cat-Eared Hoodie Chibi Girl.png
happy.png         <- source/Cheerful Cat-Eared Chibi Girl.png
pout.png          <- source/Pouty Cat-Eared Hoodie Girl.png
sleepy.png         <- source/Sleepy Cat Hoodie Chibi Girl.png
curious.png        <- source/Chibi Cat-Eared Hoodie Girl.png
affectionate.png   <- source/Blushing Cat-Ear Hoodie Chibi.png
idle-blink.png     <- source/closed eyesHappy Cat-Eared Hoodie Chibi Girl.png
```

The source expression images are kept unchanged under `source/`. They are
separate single-character images with transparent backgrounds; their runtime
copies were verified byte-for-byte. `headpat` uses `affectionate.png`, while `blink`
uses `idle-blink.png`, a complete closed-eye Idle pose. The automatic blink
controller swaps that image in for 130 ms and then restores `idle.png`.

`source/momo-walk-sheet.png` is the unchanged 1536×1024 source sheet.
`walk/frames/frame_00.png` through `frame_07.png` are 384×512 cell crops with
the source alpha preserved. Each frame receives a small integer-pixel shift
inside its transparent canvas to align the feet and horizontal center. This
does not resample or clip the artwork. `walk/preview.png` composites the frames
over a checkerboard only for inspection; the frame PNGs do not contain that
preview background.

The source PNG contains colored RGB values under transparent pixels. The PNG
alpha channel makes those pixels invisible; no color-based deletion was needed.

Regenerate crops and the preview with:

```sh
python3 scripts/prepare_walk_sprites.py
```

The script needs the installed ImageMagick `magick` command. It does not remove
background colors or modify the source. It checks both the inspected source
hash and the 1536×1024 dimensions, and stops if either differs. If you replace
the sheet, inspect its grid and alpha first, then update the documented hash
and alignment offsets in the script.

The six current expressions are complete PNG sprites in `expressions/`.
States without a matching sprite use the Canvas fallback.
Future expression PNGs belong in `expressions/`; keep their canvas dimensions,
horizontal center, and foot anchor consistent. The walk PNGs are a separate
test animation, not a layered character rig.
