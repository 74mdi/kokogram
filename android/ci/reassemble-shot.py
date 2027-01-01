#!/usr/bin/env python3
"""Put back together a picture a device test wrote into logcat.

The test writes pin-sheet.png into the app's files directory, which adb cannot read on Android 11+ and the workflow cannot
pull - so the picture exists and looks missing. Logcat travels with the results, so the test emits the file as bounded
base64 lines and this reassembles them. It fails loudly rather than writing a truncated picture: a missing chunk, a
duplicate index, or a byte count that disagrees with the header is an error, not a smaller picture.

Usage: reassemble-shot.py <logcat-file> <out.png>
"""
import base64
import re
import sys

# Tolerant of the logcat format, because the same lines look different in brief ("I/kokogram-shot( 1234): b64 ..."),
# threadtime ("... I kokogram-shot: b64 ...") and raw. A regex tied to one of them reads every line as absent and
# reports "the test never emitted a picture" for a picture that is right there in the file.
BEGIN = re.compile(r"kokogram-shot.*?b64 begin (\d+) (\d+)")
CHUNK = re.compile(r"kokogram-shot.*?b64 (\d+)/(\d+) ([A-Za-z0-9+/=]+)")
END = re.compile(r"kokogram-shot.*?b64 end")


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: reassemble-shot.py <logcat-file> <out.png>", file=sys.stderr)
        return 2
    src, out = sys.argv[1], sys.argv[2]
    parts: dict[int, str] = {}
    total = size = None
    ended = False
    with open(src, "r", errors="replace") as f:
        for line in f:
            m = BEGIN.search(line)
            if m:
                total, size = int(m.group(1)), int(m.group(2))
                continue
            if END.search(line):
                ended = True
                continue
            m = CHUNK.search(line)
            if m:
                idx, of, chunk = int(m.group(1)), int(m.group(2)), m.group(3)
                if total is not None and of != total:
                    print(f"chunk {idx} says {of} parts, the header said {total}", file=sys.stderr)
                    return 1
                if idx in parts:
                    print(f"chunk {idx} appears twice", file=sys.stderr)
                    return 1
                parts[idx] = chunk
    if total is None:
        print("no b64 begin line: the test never emitted a picture", file=sys.stderr)
        return 1
    if not ended:
        arrived = len(parts)
        print(f"frame truncated, {arrived} of {total} chunks arrived and the end line never came: the emission was cut off",
              file=sys.stderr)
        return 1
    missing = [i for i in range(total) if i not in parts]
    if missing:
        # The sentence says which of the two things went wrong without anyone having to know this script: the picture was
        # cut off in transit, and how much of it arrived. "missing chunks: [49, 50]" left the reader to work out that the
        # transport was at fault and the app was not.
        print(f"frame truncated, {total - len(missing)} of {total} chunks arrived (missing {missing[:10]}"
              f"{' ...' if len(missing) > 10 else ''})", file=sys.stderr)
        return 1
    data = base64.b64decode("".join(parts[i] for i in range(total)))
    if size is not None and len(data) != size:
        print(f"reassembled {len(data)} bytes, the header said {size}", file=sys.stderr)
        return 1
    if not data.startswith(b"\x89PNG\r\n\x1a\n"):
        print("the bytes are not a PNG", file=sys.stderr)
        return 1
    with open(out, "wb") as f:
        f.write(data)
    print(f"wrote {out}: {len(data)} bytes from {total} chunks")
    return 0


if __name__ == "__main__":
    sys.exit(main())
