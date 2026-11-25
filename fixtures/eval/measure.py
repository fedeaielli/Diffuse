"""Run cairn-cli and report wall time plus peak RSS of the child process."""
import subprocess
import sys
import time
from pathlib import Path


def rss_kb(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except (OSError, ValueError):
        pass
    return 0


cmd = sys.argv[1:]
started = time.monotonic()
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
peak = 0
while proc.poll() is None:
    peak = max(peak, rss_kb(proc.pid))
    time.sleep(0.2)
out = proc.stdout.read() if proc.stdout else ""
print(out, end="")
print(f"\nwall_s={time.monotonic() - started:.1f} peak_rss_mb={peak / 1024:.1f}")
sys.exit(proc.returncode)
