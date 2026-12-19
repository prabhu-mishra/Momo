# Momo's extra poses

Momo shows these poses on her own when a picture is here. Missing ones are
fine: she keeps her usual expression art instead. Run `scripts/install.sh`
after adding pictures.

| File | When Momo shows it |
|---|---|
| `wave.png` | Saying hello (daily greeting, welcome back) and goodbye |
| `wink.png` | Now and then instead of the happy smile |
| `sit.png` | Sitting with you while a Brake Time focus session runs |
| `fan.png` | Fanning the PC when it runs hot |
| `alarm.png` | Holding a ringing alarm clock |
| `deep-sleep.png` | Curled up asleep while you're away from the PC |
| `think.png` | Thinking while the Quick Add box is open |

## Picture rules

Match `assets/expressions/*.png` so the poses sit in the same spot:

- PNG with a transparent background, **1024 × 1536** (2:3 portrait).
- The same character, outfit and colours, and the same size on the canvas:
  feet near the bottom edge, about 4% margin at the bottom, the hood's ears
  near the top. A sitting or lying pose is simply lower and wider.
- Soft cel shading and clean outlines like the existing art, no background,
  no text, no shadow on the ground.

Give the image tool one or two of `assets/expressions/*.png` as reference
images, then use a prompt below.

## Prompts

Start every prompt with this description:

> Chibi anime girl mascot, same character as the reference: short wavy brown
> hair with one curl on top, big warm brown eyes, rosy cheeks, an oversized
> cream hoodie with cat-ear hood (pink inner ears), a peach-pink front pocket
> and peach cuffs, two hood strings ending in small pink paw prints, dark
> shorts, cream leg warmers with peach stripes, peach paw-print slippers.
> Full body, front view, centred, soft cel shading, clean line art, pastel
> palette, transparent background, 1024×1536 portrait, no text.

Then add the pose:

- **wave.png:** "Waving hello with her right hand raised high, left hand on
  her hoodie pocket, big open smile, eyes curved happily, slight head tilt."
- **wink.png:** "Playful wink: left eye closed, tongue just peeking out, one
  hand making a small peace sign near her cheek, the other hand behind her
  back."
- **sit.png:** "Sitting on the floor with legs crossed, a small pastel laptop
  on her lap, typing with a calm focused smile, hood up."
- **fan.png:** "Holding a round paper hand fan with both hands and fanning
  hard to her side, worried face with a small sweat drop, cheeks puffed."
- **alarm.png:** "Holding a round red twin-bell alarm clock up in both hands
  towards the viewer, eyes wide, mouth open as if shouting 'wake up!', small
  motion lines around the clock."
- **deep-sleep.png:** "Curled up asleep lying on her side on a small round
  cushion, hood up, hugging her knees, peaceful closed eyes, tiny drool
  bubble, no Zzz letters (Momo draws those herself)."
- **think.png:** "Thinking pose: one finger on her chin, eyes looking up and
  to the side, small curious smile, other hand holding a tiny notepad."
