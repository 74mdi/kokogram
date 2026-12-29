#!/usr/bin/env python3
"""What the desktop's sign-in screen looks like, read off a screenshot.

The form is laid out from the window's size, so its rows move when the window does. On v0.12.21 the sign-in button sat at
y=466 on a 900x700 screen; on v0.12.22 the window fits the display, which moved the button to y=436, and a click at the old
coordinate landed below it. The app then stayed on the login screen, and the run failed two steps later as if the switch or
the notification rule were broken. Coordinates typed into a drive are a guess about a layout; these are read from the
picture that layout produced.

  signin.py targets SHOT.png    four lines, "x y": the three fields top to bottom, then the button
  signin.py present SHOT.png    exit 0 if the login screen is up, 1 if it is not

A row counts as part of a band when at least `mincount` of its pixels are the colour, which is what keeps a row through the
middle of a field a field row: its text takes pixels out of the run without taking the field away.
"""
import sys
from PIL import Image

FIELD = (36, 36, 35)        # the field and list-row fill, on the machine this was written on
FIELD_TOL = 6


def near(p, c, tol=FIELD_TOL):
    return all(abs(p[i] - c[i]) <= tol for i in range(3))


def field_like(p):
    # A dark, almost neutral fill: 30..50 on every channel and no more than 4 apart. The exact value was right on one
    # machine and found nothing on a CI runner, where the same window drew the fields a shade differently. What makes a
    # field a field is that it is a wide, dark, neutral band, not one particular value of dark.
    r, g, b = p
    return 30 <= r <= 50 and abs(r - g) <= 4 and abs(r - b) <= 4 and abs(g - b) <= 4


def accent_like(p):
    # The button's fill moves with its state: (143,180,232) at rest, (153,186,233) under the pointer. An exact colour
    # matched one of those and missed the other, so the test is the light blue itself, not a value of it.
    r, g, b = p
    return 120 <= r <= 200 and 150 <= g <= 215 and b >= 200


def bands(im, same, mincount):
    rows = []
    for y in range(im.height):
        xs = [x for x in range(im.width) if same(im.getpixel((x, y)))]
        if len(xs) >= mincount:
            rows.append((y, min(xs), max(xs)))
    out = []
    for y, a, b in rows:
        if out and y - out[-1][-1][0] <= 2:
            out[-1].append((y, a, b))
        else:
            out.append([(y, a, b)])
    return [(min(r[0] for r in g), max(r[0] for r in g), min(r[1] for r in g), max(r[2] for r in g)) for g in out]


def read(path):
    im = Image.open(path).convert('RGB')
    fields = bands(im, field_like, 200)
    button = bands(im, accent_like, 250)
    return fields, button


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ('targets', 'present'):
        print(__doc__.strip().splitlines()[0], file=sys.stderr)
        return 2
    mode, path = sys.argv[1], sys.argv[2]
    fields, button = read(path)
    present = len(fields) >= 3 and len(button) >= 1
    if mode == 'present':
        return 0 if present else 1
    if not present:
        return 1
    for top, bottom, left, right in fields[:3]:
        print((left + right) // 2, (top + bottom) // 2)
    top, bottom, left, right = button[0]
    print((left + right) // 2, (top + bottom) // 2)
    return 0


if __name__ == '__main__':
    sys.exit(main())
