#!/usr/bin/env python3
"""Compare a fake-embedder eval report against the committed baseline."""
import json
import sys

report_path, baseline_path = sys.argv[1:3]
current = json.load(open(report_path))
baseline = json.load(open(baseline_path))
tol = baseline["tolerance"]
errors = []

for key in ("recall_at_5", "mrr"):
    drop = baseline[key] - current[key]
    if drop > tol["global_drop"]:
        errors.append(f"{key} dropped {drop:.3f} (limit {tol['global_drop']:.3f})")
if current.get("correct_abstentions", 0) < baseline.get("correct_abstentions", 0):
    errors.append(
        f"abstentions {current.get('correct_abstentions')} < {baseline.get('correct_abstentions')}"
    )

base = {q["id"]: q for q in baseline["per_question"]}
now = {q["id"]: q for q in current["per_question"]}
if set(base) != set(now):
    errors.append(f"question ids changed: missing={set(base)-set(now)}, new={set(now)-set(base)}")
for qid, expected in base.items():
    got = now.get(qid)
    if not got:
        continue
    if got["found"] < expected["found"]:
        errors.append(f"{qid}: found {got['found']} < {expected['found']}")
    if expected["rank"] is not None:
        rank = got["rank"]
        if rank is None or rank > expected["rank"] + tol["rank_slack"]:
            errors.append(f"{qid}: rank {rank} > {expected['rank']}+{tol['rank_slack']}")

if errors:
    print("eval regression gate FAILED:")
    print("\n".join(f"  - {e}" for e in errors))
    sys.exit(1)
print(f"eval gate OK: recall {current['recall_at_5']:.3f}, MRR {current['mrr']:.3f}, {len(now)} questions")
