#!/usr/bin/env python3
"""Null test: bounce the audio path in Blood and in the Rust soundcraft-cli, then compare.

The demo session is saved by the Rust CLI, then reduced to the slice the Blood renderer
covers: audio tracks only (instrument tracks removed), inserts removed, sends, bus, aux
return, volume automation, pan and master kept. Both renderers bounce the result and the
samples are compared in 24-bit LSBs.

Usage: python3 blood/tests/null_test.py [path-to-soundcraft-cli] [path-to-soundcraft_blood]
"""

import copy
import json
import os
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RUST = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/.local/bin/soundcraft-cli")
BLOOD = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "blood", "soundcraft_blood")


def read_24bit(path):
    with open(path, "rb") as f:
        d = f.read()
    pos = 12
    data = None
    while pos + 8 <= len(d):
        cid = d[pos:pos + 4]
        size = struct.unpack("<I", d[pos + 4:pos + 8])[0]
        if cid == b"data":
            data = d[pos + 8:pos + 8 + size]
        pos += 8 + size + (size & 1)
    if data is None:
        raise SystemExit(f"no data chunk in {path}")
    out = []
    for i in range(0, len(data) - 2, 3):
        v = data[i] | (data[i + 1] << 8) | (data[i + 2] << 16)
        if v >= 0x800000:
            v -= 0x1000000
        out.append(v)
    return out


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"command failed ({r.returncode}): {' '.join(cmd)}\n{r.stderr}")
    return r.stdout


def main():
    with tempfile.TemporaryDirectory(prefix="sc-null-") as tmp:
        demo = os.path.join(tmp, "demo.scraft")
        run([RUST, "run", "--demo", "--save", demo])
        s = json.load(open(demo))
        s["tracks"] = [t for t in s["tracks"] if t.get("kind") not in ("Instrument", "Midi")]
        for t in s["tracks"]:
            m = t.get("mixer") or {}
            if m.get("inserts"):
                m["inserts"] = [None] * len(m["inserts"])
        sess = os.path.join(tmp, "audio.scraft")
        with open(sess, "w") as f:
            json.dump(s, f)

        rust_wav = os.path.join(tmp, "rust.wav")
        blood_wav = os.path.join(tmp, "blood.wav")
        run([RUST, "run", "--in", sess, "--bounce", rust_wav])
        run([BLOOD, "run", "--in", sess, "--bounce", blood_wav])

        a = read_24bit(rust_wav)
        b = read_24bit(blood_wav)
        if len(a) != len(b):
            raise SystemExit(f"length mismatch: rust {len(a)} samples, blood {len(b)}")
        worst = max(abs(x - y) for x, y in zip(a, b))
        peak_a = max(abs(x) for x in a) / 8388608.0
        peak_b = max(abs(x) for x in b) / 8388608.0
        print(f"samples: {len(a)} (frames {len(a) // 2}), peak rust {peak_a:.6f}, blood {peak_b:.6f}")
        print(f"max sample difference: {worst} LSB (24-bit)")
        if worst > 4:
            raise SystemExit(f"null test failed: difference {worst} LSB is more than 4 LSB")
        print("null test passed")


if __name__ == "__main__":
    main()
