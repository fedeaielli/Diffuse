"""Synthetic corpus for the throughput benchmark (not part of the golden set)."""
from pathlib import Path
import sys

out = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/cairn-bench-corpus")
count = int(sys.argv[2]) if len(sys.argv) > 2 else 200
out.mkdir(parents=True, exist_ok=True)
for i in range(count):
    words = " ".join(f"argomento{i} parola{j}" for j in range(120))
    (out / f"nota-{i:03}.md").write_text(f"# Nota {i}\n\n{words}\n", encoding="utf-8")
print(f"{count} files in {out}")
