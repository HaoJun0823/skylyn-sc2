#!/usr/bin/env python3
"""Audit SKYLYN_RUNTIME_TIMING records emitted by the native on_step guard.

This is descriptive wall-clock telemetry. It does not certify game pause,
SDK acceptance, causal effects, or strategy quality.
"""
import argparse
import json
import statistics
from pathlib import Path

PREFIX = "SKYLYN_RUNTIME_TIMING "
REQUIRED = {"schema", "iteration", "frame", "callback_elapsed_us",
            "callback_interval_us", "frame_delta"}


def percentile(values, q):
    if not values:
        return None
    ordered = sorted(values)
    index = max(0, min(len(ordered)-1, int((len(ordered)-1)*q + 0.5)))
    return ordered[index]


def audit(lines, *, min_samples=2):
    records = []
    try:
        for line_no, line in enumerate(lines, 1):
            if not line.startswith(PREFIX):
                continue
            row = json.loads(line[len(PREFIX):])
            if type(row) is not dict or set(row) != REQUIRED:
                raise ValueError(f"line {line_no}: unexpected timing fields")
            if type(row["schema"]) is not int or row["schema"] != 1:
                raise ValueError(f"line {line_no}: unsupported timing schema")
            for key in ("iteration", "frame", "callback_elapsed_us"):
                if type(row[key]) is not int or row[key] < 0:
                    raise ValueError(f"line {line_no}: invalid {key}")
            for key in ("callback_interval_us", "frame_delta"):
                if row[key] is not None and (type(row[key]) is not int or row[key] < 0):
                    raise ValueError(f"line {line_no}: invalid {key}")
            if records:
                prev = records[-1]
                if row["iteration"] != prev["iteration"] + 1:
                    raise ValueError(
                        f"line {line_no}: callback iteration gap "
                        f"{prev['iteration']} -> {row['iteration']}; timing stream is incomplete"
                    )
                if row["frame"] < prev["frame"]:
                    raise ValueError(f"line {line_no}: game frame regressed")
                if row["callback_interval_us"] is None or row["frame_delta"] is None:
                    raise ValueError(f"line {line_no}: missing interval after first sample")
            else:
                if row["callback_interval_us"] is not None or row["frame_delta"] is not None:
                    raise ValueError(f"line {line_no}: first sample must have null deltas")
            records.append(row)
        if len(records) < min_samples:
            return {"status": "BLOCKED", "reason": "insufficient runtime timing samples",
                    "samples": len(records), "scope": "wall-clock callback telemetry only"}
        elapsed = [r["callback_elapsed_us"] for r in records]
        intervals = [r["callback_interval_us"] for r in records[1:]]
        deltas = [r["frame_delta"] for r in records[1:]]
        return {
            "status": "PASS", "samples": len(records),
            "iteration_range": [records[0]["iteration"], records[-1]["iteration"]],
            "game_frame_range": [records[0]["frame"], records[-1]["frame"]],
            "callback_elapsed_us": {"median": int(statistics.median(elapsed)),
                                     "p95": percentile(elapsed, .95), "max": max(elapsed)},
            "callback_interval_us": {"median": int(statistics.median(intervals)),
                                      "p95": percentile(intervals, .95), "max": max(intervals)},
            "game_frame_delta": {"median": int(statistics.median(deltas)),
                                 "max": max(deltas), "zero_delta_samples": sum(v == 0 for v in deltas)},
            "scope": "wall-clock callback telemetry only; not game pause, SDK acceptance, causal effect, or strategy quality",
        }
    except (ValueError, TypeError, KeyError, json.JSONDecodeError) as exc:
        return {"status": "FAIL", "reason": str(exc), "samples": len(records),
                "scope": "wall-clock callback telemetry only"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--min-samples", type=int, default=2)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.min_samples < 2:
        parser.error("--min-samples must be at least 2")
    result = audit(args.log.read_text(encoding="utf-8", errors="replace").splitlines(),
                   min_samples=args.min_samples)
    rendered = json.dumps(result, indent=2, ensure_ascii=False) + "\n"
    if args.out:
        args.out.write_text(rendered, encoding="utf-8")
    print(rendered, end="")
    return {"PASS": 0, "FAIL": 1, "BLOCKED": 2}[result["status"]]


if __name__ == "__main__":
    raise SystemExit(main())
