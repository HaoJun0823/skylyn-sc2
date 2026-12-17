#!/usr/bin/env python3
"""Explicit local SC2 experiment: preflight -> locked run -> trace audit.

Requires Python 3.11+, Rust/Cargo, SC2 and an installed map. Does not
install or configure any of them. No network/account actions except
Cargo's normal dependency resolution in the preflight.
"""
import argparse
import datetime as dt
import json
import math
from pathlib import Path
import shutil
import sys
import trace_audit
import validate

ROOT = Path(__file__).resolve().parents[1]

def run_experiment(root, out, map_name, mode, timeout=1800, wine=False, objective=None):
    root, out = Path(root).resolve(), Path(out).resolve()
    if mode not in trace_audit.MODES or not map_name.strip() or timeout <= 0:
        raise ValueError("invalid experiment arguments")
    if (mode in ("military-raid","military-raid-recovery","military-raid-coordination")) != (objective is not None) or (
            objective is not None and (len(objective) != 2 or
            not all(type(v) in (int, float) and math.isfinite(v) and 1 <= v <= 3.4028235e38
                    for v in objective))):
        raise ValueError("raid modes require --objective X Y (finite positive coordinates)")
    out.mkdir(parents=True, exist_ok=False)
    report = {
        "schema": "skylyn-sc2-experiment/1",
        "created_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "map": map_name, "mode": mode, "wine_sc2": wine, "objective": objective,
        "preflight": "validation/report.json", "runtime": {"status": "NOT_RUN"},
        "audit": None, "conformance": "NOT_EVALUATED",
    }
    def finish(status, reason):
        report.update(overall=status, reason=reason,
                      exit_code={"PASS": 0, "FAIL": 1, "BLOCKED": 2}[status])
        (out / "experiment.json").write_text(
            json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        return report

    pre = validate.run_validation(root, out / "validation", "all", min(timeout, 600))
    report["preflight_status"] = pre["overall"]
    if pre["overall"] != "PASS":
        return finish(pre["overall"], "preflight did not pass; SC2 not launched")
    manifest = pre["source_sha256"]
    lock = root / "host-probe" / "Cargo.lock"
    lock_info = pre["locks"]["native"]
    if (manifest != validate.source_manifest(root) or not lock.is_file()
            or not lock_info.get("present") or "parse_error" in lock_info
            or validate.digest(lock) != lock_info.get("sha256")):
        return finish("BLOCKED", "source or native lock missing/changed after preflight")
    cargo = shutil.which("cargo")
    military_mode = mode in trace_audit.MILITARY_MODES
    binary = "protoss-military" if military_mode else "protoss-defense"
    argv = [cargo, "run", "--locked", "--manifest-path", "host-probe/Cargo.toml",
            "--bin", binary]
    if wine:
        argv += ["--features", "wine_sc2"]
    native_mode = ({"military-parallel": "--initial-military",
                    "military-no-call": "--initial-military-no-call",
                    "military-loss": "--initial-military-loss",
                    "military-defense": "--military-defense"}.get(mode)
                   or "--" + mode)
    argv += ["--", map_name, native_mode]
    if objective is not None:
        argv += [str(v) for v in objective]
    runtime = validate.execute("native_run", argv, root, out, timeout)
    report["runtime"] = runtime
    audit = trace_audit.audit_file(out / runtime["log"])
    (out / "trace-audit.json").write_text(json.dumps(audit, indent=2) + "\n", encoding="utf-8")
    report["audit"] = {"file": "trace-audit.json", "status": audit["status"],
                       "trace_schema": audit["trace_schema"],
                       "combat_progress_actors": audit["counts"].get("combat_progress_actors", 0),
                       "parallel_pairs_with_combat_progress": audit["counts"].get(
                           "parallel_pairs_with_combat_progress", 0),
                       "v4_loss_peer_settlements": audit["counts"].get("v4_loss_peer_settlements", 0),
                       "parallel_attempt_calls": audit["counts"].get("parallel_attempt_calls", 0),
                       "max_concurrent_attempts": audit["counts"].get("max_concurrent_attempts", 0),
                       "parallel_attempt_reconciliations": audit["counts"].get(
                           "parallel_attempt_reconciliations", 0),
                       "independent_parallel_reconciliations": audit["counts"].get(
                           "independent_parallel_reconciliations", 0),
                       "settled_parallel_pairs": audit["counts"].get(
                           "settled_parallel_pairs", 0),
                       "attempt_no_call_releases": audit["counts"].get(
                           "attempt_no_call_releases", 0),
                       "no_call_gateway_recoveries": audit["counts"].get(
                           "no_call_gateway_recoveries", 0),
                       "lost_gateways_observed": audit["counts"].get(
                           "lost_gateways_observed", 0),
                       "gateway_loss_quarantines": audit["counts"].get(
                           "gateway_loss_quarantines", 0),
                       "gateway_loss_peer_reconciliations": audit["counts"].get(
                           "gateway_loss_peer_reconciliations", 0),
                       "gateway_loss_holds_remaining": audit["counts"].get(
                           "gateway_loss_holds_remaining", 0),
                       "sha256": validate.digest(out / "trace-audit.json")}
    report["source_unchanged"] = manifest == validate.source_manifest(root)
    report["native_lock_unchanged"] = lock.is_file() and validate.digest(lock) == lock_info["sha256"]
    report["log_hash_matches"] = audit["log_sha256"] == runtime["sha256"]
    if runtime["status"] == "FAIL" or audit["status"] == "FAIL":
        return finish("FAIL", "native process or trace check failed")
    if not all((report["source_unchanged"], report["native_lock_unchanged"],
                report["log_hash_matches"])):
        return finish("BLOCKED", "source, lock or log changed during experiment")
    if runtime["status"] != "PASS" or audit["status"] != "PASS" or audit["mode"] != mode:
        return finish("BLOCKED", "incomplete run, trace coverage or mode mismatch")
    if military_mode and mode not in ("military-raid","military-raid-recovery","military-raid-coordination") and audit["counts"].get("parallel_attempt_calls", 0) == 0:
        return finish("BLOCKED", "trace did not exercise concurrent Zealot attempts")
    if mode in {"military-parallel", "military-no-call", "military-defense"} and (
            audit["counts"].get("settled_parallel_pairs", 0) == 0
            or audit["counts"].get("independent_parallel_reconciliations", 0) == 0):
        return finish("BLOCKED", "concurrent Zealot attempts did not settle independently")
    if mode == "military-no-call" and (
            audit["counts"].get("attempt_no_call_releases", 0) == 0
            or audit["counts"].get("no_call_gateway_recoveries", 0) == 0):
        return finish("BLOCKED", "injected no-call did not release and recover its Gateway")
    if mode == "military-loss" and (
            audit["counts"].get("lost_gateways_observed", 0) == 0
            or audit["counts"].get("gateway_loss_quarantines", 0) == 0
            or audit["counts"].get("gateway_loss_peer_reconciliations", 0) == 0
            or audit["counts"].get("gateway_loss_holds_remaining", 0) == 0):
        return finish("BLOCKED", "no auditable Gateway-loss quarantine with independent peer settlement")
    if mode == "military-loss" and audit["trace_schema"] >= 4 and (
            audit["counts"].get("v4_loss_peer_settlements", 0) == 0):
        return finish("BLOCKED", "no already-overlapping peer settled after Gateway loss")
    if mode == "military-defense" and (
            audit["trace_schema"] != 4
            or audit["counts"].get("parallel_pairs_with_combat_progress", 0) == 0):
        return finish("BLOCKED", "no settled parallel pair with observed Move/Attack progress for both Actors")
    if mode in ("military-raid","military-raid-recovery","military-raid-coordination"):
        c = audit["counts"]
        report["audit"].update({k: c.get(k, 0) for k in ("raid_members", "raid_completed",
            "raid_returned_incomplete", "raid_full_progress", "raid_advance_progress_actors",
            "raid_return_progress_actors")})
        if (audit["trace_schema"] != (7 if mode == "military-raid-coordination" else 6 if mode == "military-raid-recovery" else 5) or c.get("raid_completed", 0) != 1
                or c.get("raid_members", 0) != 2 or c.get("raid_full_progress", 0) != 1
                or not audit.get("raid_objective")
                or not all(math.isclose(x,y,rel_tol=1e-7,abs_tol=1e-6) for x,y in zip(audit["raid_objective"],objective))):
            return finish("BLOCKED", "raid lacks full two-Actor objective/contact/return evidence or objective mismatch")
        if mode == "military-raid-recovery":
            report["audit"].update({k:c.get(k,0) for k in ("navigation_calls","navigation_no_route",
                "navigation_stalled","navigation_returned","navigation_observed_effects",
                "navigation_recovered","navigation_recovered_actors","navigation_route_timeouts",
                "navigation_budget_exhaustions")})
            if c.get("navigation_recovered",0)==0:
                return finish("BLOCKED","raid completed without observed bounded navigation recovery")
        if mode == "military-raid-coordination":
            report["audit"].update({k:c.get(k,0) for k in ("graph_move_calls","graph_progress_actors",
                "graph_peer_waits","graph_peer_timeouts","graph_coordination_calls","graph_coordination_progress_actors")})
            if c.get("graph_progress_actors",0)!=2 or c.get("graph_coordination_progress_actors",0)<1:
                return finish("BLOCKED","raid lacks both Actors' cell-edge progress and observed coordination opportunity")
    return finish("PASS", "preflight, process and recorded trace checks only; not conformance")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--map", required=True, dest="map_name", help="installed SC2 map name")
    parser.add_argument("--mode", choices=sorted(trace_audit.MODES), default="supply-defense")
    parser.add_argument("--objective", nargs=2, type=float, metavar=("X", "Y"))
    parser.add_argument("--out", type=Path)
    parser.add_argument("--timeout", type=int, default=1800, help="native process timeout in seconds")
    parser.add_argument("--wine", action="store_true", help="enable rust-sc2 wine_sc2 feature")
    args = parser.parse_args()
    out = args.out or ROOT / "runs" / ("experiment-" + dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%S%fZ"))
    try:
        report = run_experiment(ROOT, out, args.map_name, args.mode, args.timeout, args.wine, args.objective)
    except (OSError, ValueError) as exc:
        print("BLOCKED: " + str(exc), file=sys.stderr)
        return 2
    print("Preflight:", report["preflight_status"])
    print("Runtime:", report["runtime"]["status"])
    print("Overall:", report["overall"], "-", report["reason"])
    print("Evidence:", out / "experiment.json")
    return report["exit_code"]

if __name__ == "__main__":
    raise SystemExit(main())
