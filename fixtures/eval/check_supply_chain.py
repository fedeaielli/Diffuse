#!/usr/bin/env python3
"""Verify pinned native and model artifacts used by CI and the app."""
import glob
import hashlib
import json
import os
import re
import sys

root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
pin = json.load(open(os.path.join(root, "fixtures/supply-chain.json")))
errors = []


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


model_dir = os.path.join(root, "models", "intfloat--multilingual-e5-small")
for name, expected in pin["model"]["files"].items():
    if name == "onnx/model.onnx":
        snaps = glob.glob(os.path.join(root, "models/fastembed/models--intfloat--multilingual-e5-small/snapshots/*/onnx/model.onnx"))
        path = snaps[0] if snaps else None
    else:
        path = os.path.join(model_dir, name)
    if path is None or not os.path.exists(path):
        errors.append(f"missing pinned file: {name}")
    elif sha256(path) != expected:
        errors.append(f"{name} hash changed")

# ort-sys verifies downloads against dist.tsv; pin the row so an `ort` bump
# cannot silently change the native library without review.
rows = []
for path in glob.glob(os.path.expanduser("~/.cargo/registry/src/*/ort-sys-*/build/download/dist.tsv")):
    for line in open(path):
        cols = line.strip().split("\t")
        if len(cols) == 4 and cols[0] == "x86_64-unknown-linux-gnu" and cols[1] == "none":
            rows.append(cols)
if not rows:
    errors.append("ort-sys dist.tsv row not found")
elif not any(r[2] == pin["ort"]["source"] and r[3] == pin["ort"]["sha256"] for r in rows):
    errors.append(f"ORT artifact changed: {rows}")

# Holdout fixtures must stay exactly as sealed.
sealed = os.path.join(root, "fixtures/holdout/SEALED.md")
if os.path.exists(sealed):
    for line in open(sealed):
        m = re.match(r"^([0-9a-f]{64})  (\S+)", line.strip())
        if not m:
            continue
        path = os.path.join(root, "fixtures/holdout", m.group(2))
        if not os.path.exists(path) or sha256(path) != m.group(1):
            errors.append(f"holdout fixture changed: {m.group(2)}")

if errors:
    print("supply chain check FAILED:")
    for e in errors:
        print("  -", e)
    sys.exit(1)
print(f"supply chain OK: model {pin['model']['revision'][:12]}, ORT {pin['ort']['runtime']}")
