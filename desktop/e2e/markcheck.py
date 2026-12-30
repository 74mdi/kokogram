"""Whether the marker landed: the composer field must differ between the two frames.

Two ways a marker frame has been passed off without a marker in it - typing with no chat open, and a click that dismissed
an open card and left the typing with nowhere to go. A whole-screen comparison saw a change in both cases. The marker is
typed into the composer, so that is the only band that counts.
"""
import sys

from PIL import Image

BAND = (240, 655, 1100, 720)
# A marker is a whole string of words; a text cursor blinking in an empty field is a handful of pixels. Counting the
# pixels that changed is what separates the two, and the threshold sits far below a typed line and far above a cursor.
MIN_CHANGED_PIXELS = 200


def main() -> int:
    before, after = (Image.open(p).convert("RGB").crop(BAND) for p in sys.argv[1:3])
    if before.size != after.size:
        print("MARK FAILED: the two frames are not the same size", file=sys.stderr)
        return 1
    changed = sum(1 for a, b in zip(before.tobytes(), after.tobytes()) if a != b)
    if changed < MIN_CHANGED_PIXELS:
        print(f"MARK FAILED: only {changed} pixels changed in the composer field - the marker never landed", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
