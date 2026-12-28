#!/usr/bin/env python3
"""Null test: bounce the full demo session in Blood and in the Rust soundcraft-cli, then compare.

The demo session is saved by the Rust CLI as-is (audio tracks, insert effects, the
subtractive_synth instrument tracks, sends, the reverb bus, master maximizer and all).
Both renderers bounce it to 24-bit WAV and the samples are compared in 24-bit LSBs.

Tolerances: max difference <= 64 LSB (well below -100 dBFS) and RMS <= 16 LSB.
The residual comes from the plate reverb feedback loop: Blood's std sin/cos/exp are
correctly rounded while glibc's sinf/cosf differ by 1 ulp on about 1% of inputs, and the
reverb loop accumulates that. Every other demo plugin matches within a few LSB.

Usage: python3 blood/tests/null_test.py [path-to-soundcraft-cli] [path-to-soundcraft_blood]
"""

import json
import math
import os
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RUST = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/.local/bin/soundcraft-cli")
BLOOD = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "blood", "soundcraft_blood")

MAX_LSB = 64
RMS_LSB = 16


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
        # Keep the demo exactly as saved by the Rust CLI: full session, all plugins.
        with open(demo) as f:
            s = json.load(f)
        sess = os.path.join(tmp, "full.scraft")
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
        worst = 0
        worst_i = 0
        sq = 0
        for i, (x, y) in enumerate(zip(a, b)):
            d = abs(x - y)
            sq += d * d
            if d > worst:
                worst = d
                worst_i = i
        rms = math.sqrt(sq / len(a))
        peak_a = max(abs(x) for x in a) / 8388608.0
        peak_b = max(abs(x) for x in b) / 8388608.0
        print(f"session: full demo ({len(s['tracks'])} tracks, {sum(1 for t in s['tracks'] for i in (t.get('mixer') or {}).get('inserts') or [] if i)} inserts, {sum(1 for t in s['tracks'] if (t.get('instrument') or {}).get('plugin'))} instrument tracks)")
        print(f"samples: {len(a)} (frames {len(a) // 2}), peak rust {peak_a:.6f}, blood {peak_b:.6f}")
        print(f"max sample difference: {worst} LSB (24-bit) at frame {worst_i // 2}, RMS {rms:.2f} LSB")
        if worst > MAX_LSB or rms > RMS_LSB:
            raise SystemExit(f"null test failed: max {worst} LSB (limit {MAX_LSB}), RMS {rms:.2f} LSB (limit {RMS_LSB})")
        print("null test passed")


if __name__ == "__main__":
    main()
