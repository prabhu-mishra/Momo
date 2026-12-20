# Chibi art, blink and talk frames

Optional pictures that make Momo cuter and more alive. Add any of them and
run `scripts/install.sh`; Momo uses each one as soon as it's installed. A
picture that isn't there falls back to the regular art.

The regular blink and talk frames are already made: `scripts/paint_face_frames.py`
paints them onto `idle.png` (it needs only numpy and ffmpeg). Run it again
on a chibi `idle.png` with your own eye and mouth positions to make chibi
ones.

## What goes where

| File | What it does |
|---|---|
| `assets/expressions/blink-half.png` | Idle face, eyes half closed. Blinks become half → closed → half. |
| `assets/expressions/blink-closed.png` | Idle face, eyes gently closed (a real blink, not the `^^` smile). Used instead of `idle-blink.png`. |
| `assets/expressions/talk-1.png` | Idle face, mouth a little open. |
| `assets/expressions/talk-2.png` | Idle face, mouth open. Momo moves her mouth while a new bubble shows. |
| `assets/chibi/expressions/*.png` | A chibi version of any expression (`idle`, `idle-blink`, `happy`, `pout`, `sleepy`, `curious`, `affectionate`, and the blink and talk frames above). |
| `assets/chibi/walk/frames/frame_00…07.png` | Chibi walk frames. |
| `assets/chibi/poses/*.png` | Chibi versions of the [extra poses](../poses/README.md). |

A chibi picture wins over the regular one with the same name. Once
`assets/chibi/expressions/idle.png` exists, Momo stops drawing her head
bigger when she's small, because the chibi art already has the big head.

## Picture rules

- PNG with a transparent background, **1024 × 1536** (walk frames:
  384 × 512), the same as the files they replace.
- **Blink and talk frames must line up exactly with `idle.png`:** same pose,
  same position, same size. Only the eyes or the mouth change. The easiest
  way: open `idle.png` in an editor (Krita, GIMP) and repaint just the
  eyes or mouth; or use an image tool's inpainting on the eye or mouth area
  only. A full new picture from a prompt will not line up and will jitter.
- Chibi pictures: feet near the bottom edge, the hood's ears near the top,
  centred, same as the regular art.

## Prompts

### Chibi set (`assets/chibi/expressions/`)

Give the image tool the matching file from `assets/expressions/` as a
reference, then:

> Chibi anime girl mascot, same character and outfit as the reference, redrawn
> in a super-deformed chibi style: **2.5 heads tall, the head as wide as the
> body is tall**, round soft cheeks, very big shiny brown eyes, tiny body,
> short stubby arms and legs, small paw-print slippers. Short wavy brown hair
> with one curl on top, oversized cream hoodie with cat-ear hood (pink inner
> ears), peach-pink front pocket and cuffs, hood strings with pink paw prints,
> dark shorts, cream leg warmers with peach stripes. Full body, front view,
> centred, soft cel shading, clean line art, pastel palette, transparent
> background, 1024×1536 portrait, no text.

Then add the expression:

- **idle:** "Calm gentle smile, hands relaxed at her sides."
- **idle-blink / blink-closed:** "Same as idle, eyes softly closed as in a
  blink (curved lash lines, no smile change)."
- **happy:** "Big open happy smile, both fists raised near her chin."
- **pout:** "Pouting, cheeks puffed, arms crossed, looking to the side."
- **sleepy:** "Drowsy half-closed eyes, small yawn, rubbing one eye with a
  sleeve."
- **curious:** "Head tilted, eyes wide, small 'o' mouth, one hand near her
  chin."
- **affectionate:** "Eyes closed in a happy smile, blushing, both hands
  clasped near her cheek."

### Blink and talk frames (inpainting on `idle.png`)

Mask only the eyes (blink) or only the mouth (talk), keep everything else:

- **blink-half:** "eyes half closed, upper lids lowered halfway, same eye
  colour and lashes"
- **blink-closed:** "eyes fully closed, soft curved lash lines, relaxed, not
  smiling"
- **talk-1:** "mouth slightly open as if saying 'eh', small pink tongue
  barely visible"
- **talk-2:** "mouth open as if saying 'ah', small and cute, same smile shape"

Do the same on the chibi `idle.png` for the chibi blink and talk frames.
