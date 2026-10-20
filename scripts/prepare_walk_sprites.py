#!/usr/bin/env python3
"""Crop the supplied 4x2 walk sheet without altering its pixels or alpha.

Requires the system ImageMagick `magick` command. The source is never changed;
the resulting PNGs keep the source alpha channel and are cropped on fixed cell
boundaries. No color-key or background-removal operation is performed.
"""

from pathlib import Path
import hashlib
import shutil
import subprocess
import sys
import tempfile


PROJECT = Path(__file__).resolve().parents[1]
SOURCE = PROJECT / "assets/source/momo-walk-sheet.png"
OUTPUT = PROJECT / "assets/walk/frames"
PREVIEW = PROJECT / "assets/walk/preview.png"

# The 1536x1024 source is a regular 4-column x 2-row grid.
CELL_WIDTH = 384
CELL_HEIGHT = 512
COLUMNS = 4
ROWS = 2
FRAME_COUNT = COLUMNS * ROWS
SOURCE_SHA256 = "6178afc0330f1dc32e9722174879d55b4d35aa3e9220efdfa3ebeeddb9fc793b"

# Lossless integer translations from visual alpha-bound inspection. They line
# up all soles at y=504 and center the silhouettes near x=196 without scaling.
# If replacing the source, inspect it and update this table and SOURCE_SHA256.
ALIGNMENT_OFFSETS = (
    (-2, 0), (1, 0), (4, 0), (6, 0),
    (-6, 8), (2, 8), (2, 8), (0, 8),
)


def run(*args: str) -> str:
    result = subprocess.run(
        ["magick", *args], check=True, text=True, capture_output=True
    )
    return result.stdout.strip()


def identify(path: Path, format_string: str) -> str:
    return run("identify", "-format", format_string, str(path))


def make_checkerboard(path: Path) -> None:
    """Create a lightly tinted 32px checker so transparency is easy to see."""
    tile_svg = path.with_suffix(".svg")
    tile_svg.write_text(
        """<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">
<rect width="64" height="64" fill="#f1ece8"/>
<path fill="#d9dfe2" d="M0 0h32v32H0zM32 32h32v32H32z"/>
</svg>""",
        encoding="utf-8",
    )
    tile = path.with_name("checker-tile.png")
    run(str(tile_svg), str(tile))
    run("-size", f"{CELL_WIDTH}x{CELL_HEIGHT}", f"tile:{tile}", str(path))


def main() -> int:
    if shutil.which("magick") is None:
        print("ERROR: ImageMagick `magick` is required; no files were produced.")
        return 2
    if not SOURCE.is_file():
        print(f"ERROR: source sheet not found: {SOURCE}")
        return 2

    source_hash = hashlib.sha256(SOURCE.read_bytes()).hexdigest()
    if source_hash != SOURCE_SHA256:
        print("ERROR: source hash differs from the sheet used to define the "
              "cell and alignment offsets. Inspect it and update the script.")
        print(f"Current SHA-256: {source_hash}")
        return 2

    geometry = identify(SOURCE, "%wx%h")
    channels = identify(SOURCE, "%[channels]")
    alpha_stats = run(
        str(SOURCE), "-alpha", "extract", "-format",
        "min=%[min] max=%[max] mean=%[mean]", "info:"
    )
    print(f"Source: {SOURCE}")
    print(f"Dimensions: {geometry}; channels: {channels}; alpha: {alpha_stats}")

    expected = f"{CELL_WIDTH * COLUMNS}x{CELL_HEIGHT * ROWS}"
    if geometry != expected:
        print(
            f"ERROR: expected {expected} for the documented cell boundaries; "
            "inspect the sheet and update the constants before cropping."
        )
        return 2
    if "a" not in channels.lower():
        print("WARNING: the source has no alpha channel; crops will remain opaque.")
    else:
        # These are transparent gutter samples, not a color-key guess. The
        # original alpha is preserved; this script never edits it.
        samples = []
        for x, y in ((0, 0), (CELL_WIDTH, CELL_HEIGHT // 2),
                     (CELL_WIDTH * 2, CELL_HEIGHT // 2),
                     (CELL_WIDTH * 3, CELL_HEIGHT // 2)):
            samples.append(identify(SOURCE, f"%[pixel:p{{{x},{y}}}]") )
        print("Grid/gutter alpha samples:", "; ".join(samples))

    OUTPUT.mkdir(parents=True, exist_ok=True)
    PREVIEW.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="momo-walk-preview-") as temporary:
        temp = Path(temporary)
        checker = temp / "checker.png"
        make_checkerboard(checker)
        flattened = []

        for index in range(FRAME_COUNT):
            row, column = divmod(index, COLUMNS)
            x = column * CELL_WIDTH
            y = row * CELL_HEIGHT
            crop = f"{CELL_WIDTH}x{CELL_HEIGHT}+{x}+{y}"
            frame = OUTPUT / f"frame_{index:02d}.png"
            cropped = temp / f"crop_{index:02d}.png"
            run(str(SOURCE), "-crop", crop, "+repage", str(cropped))

            # The integer translation adds only transparent padding and never
            # resamples or clips character pixels.
            dx, dy = ALIGNMENT_OFFSETS[index]
            offset = f"{dx:+d}{dy:+d}"
            run("-size", f"{CELL_WIDTH}x{CELL_HEIGHT}", "xc:none",
                str(cropped), "-geometry", offset, "-compose", "over",
                "-composite", str(frame))
            print(f"frame_{index:02d}: crop={crop}, offset={offset}, "
                  f"{identify(frame, '%wx%h')}, "
                  f"{identify(frame, '%[channels]')}")

            display_frame = temp / f"preview_{index:02d}.png"
            # Flatten only the preview. The saved frame above retains source
            # alpha exactly and is never color-keyed or otherwise cleaned.
            run(str(checker), str(frame), "-compose", "over", "-composite",
                str(display_frame))
            flattened.append(str(display_frame))

        run("montage", *flattened, "-tile", "4x2", "-geometry",
            f"{CELL_WIDTH}x{CELL_HEIGHT}+8+8", "-background", "#f1ece8",
            str(PREVIEW))

    print(f"Cropped source-alpha frames: {OUTPUT}")
    print(f"Checkerboard contact sheet: {PREVIEW}")
    print("No background pixels were removed; alignment uses integer shifts only.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        print(error.stderr or error, file=sys.stderr)
        sys.exit(error.returncode or 1)
