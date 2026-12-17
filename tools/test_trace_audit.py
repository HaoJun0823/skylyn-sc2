"""Synthetic trace tests; not SC2 match results."""
import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import trace_audit as a

def h(frame=1, cost=None):
    return {"frame": frame, "cost": cost or [100, 0, 0]}

def event(kind, task=3, hold=None, **extra):
    return {"kind": kind, "task": task, "hold": hold or h(), **extra}

def call(kind="build_pylon", actor=1, task=3, frame=1, cursor=1, **extra):
    return {"kind": kind, "actor": actor, "task": task, "frame": frame,
            "sdk_returned": True, "granted": True, "retired": False,
            "claim": task, "attempt": None, "hold": h() if kind in a.SPENDING else None,
            "cursor": cursor, "native_acceptance": "UNCONFIRMED", **extra}

# Explicit updates rather than duplicate kwargs in fixtures.
def changed(obj, **kwargs):
    return dict(obj, **kwargs)

def step(seq=1, frame=1, **kwargs):
    return {"v": 2, "type": "step", "seq": seq, "frame": frame,
            "bank": [100, 0, 3], "before": [], "attempt_before": [],
            "events": [event("reserve")], "calls": [call()],
            "after": [{"task": 3, "hold": h()}], "attempt_after": [], **kwargs}

def trace(*steps, mode="supply-defense"):
    return [{"v": 2, "type": "start", "frame": 0, "mode": mode},
            *steps, {"v": 2, "type": "end", "count": len(steps)}]

def v3_step(*args, lost_gateways=None, military_attempts=None, **kwargs):
    row = step(*args, **kwargs)
    row["v"] = 3
    row["lost_gateways"] = lost_gateways or []
    row["military_attempts"] = military_attempts or []
    return row

def attempt_state(attempt, gateway, state, returned=True, task=5):
    return {"task": task, "attempt": attempt, "gateway": gateway,
            "sdk_returned": returned, "state": state}

def trace_v3(*steps, mode="military-parallel"):
    return [{"v": 3, "type": "start", "frame": 0, "mode": mode},
            *steps, {"v": 3, "type": "end", "count": len(steps)}]

def lines(rows):
    return [a.PREFIX + json.dumps(r) + "\n" for r in rows]

class TraceTests(unittest.TestCase):
    def check(self, rows, status, reason=None):
        r = a.audit(lines(rows))
        self.assertEqual(r["status"], status, r)
        if reason:
            self.assertIn(reason, r["error"]["reason"])
        return r

    def test_valid_reconcile_and_new_reservation(self):
        second = step(2, 2, before=[{"task": 3, "hold": h()}],
            events=[event("reconcile", evidence_frame=2),
                    event("reserve", task=5, hold=h(2, [100, 0, 2]))],
            calls=[changed(call("train_zealot", 31, 5, 2, 2), hold=h(2, [100, 0, 2]))],
            after=[{"task": 5, "hold": h(2, [100, 0, 2])}])
        r = self.check(trace(step(), second), "PASS")
        self.assertEqual(r["counts"]["spending_calls"], 2)
        self.assertEqual(r["counts"]["reconciliations"], 1)
        self.assertEqual(r["native_acceptance"], "NOT_EVALUATED")

    def test_valid_no_call_release_and_reuse_bank(self):
        s = step(events=[event("reserve"), event("no_call"),
            event("reserve", 1, h(1, [50, 0, 1]))],
            calls=[changed(call(), sdk_returned=False),
                   changed(call("train_probe", 9, 1, 1, 3), hold=h(1, [50, 0, 1]))],
            after=[{"task": 1, "hold": h(1, [50, 0, 1])}])
        self.check(trace(s), "PASS")

    def test_pre_admission_reservation_rollback(self):
        s = step(events=[event("reserve"), event("no_call")],
            calls=[call("gather", 2, 2, 1, 2)], after=[])
        self.check(trace(s), "PASS")

    def test_old_holds_may_exceed_new_bank_without_new_spend(self):
        s = step(2, 2, bank=[0, 0, 0], before=[{"task": 3, "hold": h()}],
            events=[], calls=[], after=[{"task": 3, "hold": h()}])
        self.check(trace(step(), s), "PASS")

    def test_unknown_bank_no_spend(self):
        s = step(bank=[100, 0, None], events=[], calls=[call("gather", 1, 2, 1, 0)], after=[])
        self.check(trace(s), "PASS")

    def test_unauthorized_retired_or_wrong_claim(self):
        for kw in ({"granted": False}, {"retired": True}, {"claim": 2}):
            with self.subTest(kw=kw):
                self.check(trace(step(calls=[changed(call(), **kw)])), "FAIL", "authorization")

    def test_actor_duplicate(self):
        self.check(trace(step(calls=[call(), call("gather", 1, 2)])), "FAIL", "duplicate Actor")

    def test_overcommit_each_resource(self):
        for bank, value in (([99, 0, 3], [100, 0, 0]), ([100, 1, 3], [100, 2, 0]),
                            ([100, 0, 1], [100, 0, 2])):
            with self.subTest(bank=bank):
                self.check(trace(step(bank=bank, events=[event("reserve", hold=h(1, value))])),
                           "FAIL", "unreserved bank")

    def test_two_spending_tasks_share_bank(self):
        s = step(events=[event("reserve"), event("reserve", 1, h(1, [50, 0, 1]))])
        self.check(trace(s), "FAIL", "unreserved bank")

    def test_parallel_attempt_holds_are_audited_independently(self):
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        s = step(bank=[200, 0, 4], events=[
            event("attempt_reserve", 5, h1, attempt=1),
            event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}])
        second = step(2, 2, bank=[0, 0, 0], before=[], attempt_before=[
            {"task": 5, "attempt": 1, "hold": h1}, {"task": 5, "attempt": 2, "hold": h2}],
            events=[event("attempt_reconcile", 5, h1, attempt=1, evidence_frame=2)],
            calls=[], after=[], attempt_after=[{"task": 5, "attempt": 2, "hold": h2}])
        result = self.check(trace(s, second, mode="military-parallel"), "PASS")
        self.assertEqual(result["counts"]["parallel_attempt_reconciliations"], 1)
        self.assertEqual(result["counts"]["independent_parallel_reconciliations"], 1)

    def test_attempt_identity_cannot_be_reused_after_reconciliation(self):
        h1, h2 = h(1, [100, 0, 2]), h(3, [100, 0, 2])
        first = step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        second = step(2, 2, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1}],
            events=[event("attempt_reconcile", 5, h1, attempt=1, evidence_frame=2)],
            calls=[], after=[], attempt_after=[])
        reused = step(3, 3, bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h2, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 3, 1), attempt=1, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h2}])
        self.check(trace(first, second, reused, mode="military-parallel"),
                   "FAIL", "attempt identity reused")

    def test_attempt_identity_must_be_contiguous_per_task(self):
        for attempt in (0, 2):
            with self.subTest(attempt=attempt):
                h1 = h(1, [100, 0, 2])
                s = step(bank=[100, 0, 2],
                    events=[event("attempt_reserve", 5, h1, attempt=attempt)],
                    calls=[changed(call("train_zealot", 31, 5, 1, 1),
                                   attempt=attempt, hold=h1)],
                    after=[], attempt_after=[{"task": 5, "attempt": attempt, "hold": h1}])
                reason = "invalid attempt" if attempt == 0 else "next task-local sequence"
                self.check(trace(s, mode="military-parallel"), "FAIL", reason)

        h1, h2 = h(1, [100, 0, 2]), h(2, [100, 0, 2])
        first = step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        second = step(2, 2, bank=[200, 0, 4], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1}],
            events=[event("attempt_reserve", 5, h2, attempt=3)],
            calls=[changed(call("train_zealot", 32, 5, 2, 1), attempt=3, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 3, "hold": h2}])
        self.check(trace(first, second, mode="military-parallel"),
                   "FAIL", "next task-local sequence")

    def test_parallel_mode_rejects_more_than_two_concurrent_attempts(self):
        holds = [h(1, [100, 0, 2]) for _ in range(3)]
        events = [event("attempt_reserve", 5, hold, attempt=i)
                  for i, hold in enumerate(holds, 1)]
        calls = [changed(call("train_zealot", 30 + i, 5, 1, i),
                         attempt=i, hold=hold)
                 for i, hold in enumerate(holds, 1)]
        after = [{"task": 5, "attempt": i, "hold": hold}
                 for i, hold in enumerate(holds, 1)]
        s = step(bank=[300, 0, 6], events=events, calls=calls,
                 after=[], attempt_after=after)
        self.check(trace(s, mode="military-parallel"), "FAIL", "more than two concurrent")

    def test_attempt_call_must_follow_its_reservation_cursor(self):
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        s = step(bank=[200, 0, 4], events=[
            event("attempt_reserve", 5, h1, attempt=1),
            event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 2), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}])
        self.check(trace(s, mode="military-parallel"), "FAIL", "immediately preceded")

    def test_military_zealot_trace_requires_attempt_identity(self):
        h1 = h(1, [100, 0, 2])
        s = step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        self.check(trace(s, mode="military-parallel"), "FAIL", "lacks attempt identity")

    def test_unresolved_attempt_keeps_gateway_exclusive_across_steps(self):
        h1, h2 = h(1, [100, 0, 2]), h(2, [100, 0, 2])
        first = step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        second = step(2, 2, bank=[200, 0, 4], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1}],
            events=[event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 2, 1), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}])
        self.check(trace(first, second, mode="military-parallel"), "FAIL", "Gateway reused")

    def test_reconciled_gateway_can_be_reused_in_same_step(self):
        h1, h2 = h(1, [100, 0, 2]), h(2, [100, 0, 2])
        first = step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        second = step(2, 2, bank=[100, 0, 2], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1}],
            events=[event("attempt_reconcile", 5, h1, attempt=1, evidence_frame=2),
                    event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 2, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 2, "hold": h2}])
        self.check(trace(first, second, mode="military-parallel"), "PASS")

    def test_no_call_gateway_can_be_reused_by_a_new_attempt(self):
        h1, h2 = h(1, [100, 0, 2]), h(2, [100, 0, 2])
        first = step(bank=[100, 0, 2], events=[
                event("attempt_reserve", 5, h1, attempt=1),
                event("attempt_no_call", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1),
                           attempt=1, sdk_returned=False, hold=h1)],
            after=[], attempt_after=[])
        second = step(2, 2, bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 2, 1), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 2, "hold": h2}])
        result = self.check(trace(first, second, mode="military-parallel"), "PASS")
        self.assertEqual(result["counts"]["attempt_no_call_releases"], 1)
        self.assertEqual(result["counts"]["no_call_gateway_recoveries"], 1)

    def test_v3_gateway_loss_quarantine_and_peer_reconciliation(self):
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        opening = v3_step(bank=[200, 0, 4], events=[
                event("attempt_reserve", 5, h1, attempt=1),
                event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}],
            military_attempts=[attempt_state(1, 31, "awaiting_order"),
                               attempt_state(2, 32, "awaiting_order")])
        ordered = v3_step(2, 2, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1},
                {"task": 5, "attempt": 2, "hold": h2}],
            events=[], calls=[], after=[], attempt_after=[
                {"task": 5, "attempt": 1, "hold": h1},
                {"task": 5, "attempt": 2, "hold": h2}],
            military_attempts=[attempt_state(1, 31, "awaiting_unit"),
                               attempt_state(2, 32, "awaiting_unit")])
        isolated = v3_step(3, 3, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1},
                {"task": 5, "attempt": 2, "hold": h2}],
            events=[event("attempt_reconcile", 5, h2, attempt=2,
                          evidence_frame=3)],
            calls=[], after=[], attempt_after=[
                {"task": 5, "attempt": 1, "hold": h1}],
            lost_gateways=[31],
            military_attempts=[attempt_state(1, 31, "quarantined_gateway_lost"),
                               attempt_state(2, 32, "settled")])
        result = self.check(trace_v3(opening, ordered, isolated), "PASS")
        self.assertEqual(result["trace_schema"], 3)
        self.assertEqual(result["counts"]["gateway_loss_quarantines"], 1)
        self.assertEqual(result["counts"]["gateway_loss_peer_reconciliations"], 1)
        self.assertEqual(result["counts"]["gateway_loss_holds_remaining"], 1)

    def test_v3_gateway_loss_quarantine_requires_loss_record(self):
        h1 = h(1, [100, 0, 2])
        opening = v3_step(bank=[100, 0, 2],
            events=[event("attempt_reserve", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}],
            military_attempts=[attempt_state(1, 31, "awaiting_order")])
        lost = v3_step(2, 2, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1}],
            events=[], calls=[], after=[], attempt_after=[
                {"task": 5, "attempt": 1, "hold": h1}],
            military_attempts=[attempt_state(1, 31, "quarantined_gateway_lost")])
        self.check(trace_v3(opening, lost), "FAIL", "same-step loss evidence")

    def test_v3_nonmilitary_trace_uses_empty_attempt_snapshot(self):
        result = self.check(trace_v3(v3_step(), mode="supply-defense"), "PASS")
        self.assertEqual(result["trace_schema"], 3)
        self.assertEqual(result["counts"]["gateway_loss_holds_remaining"], 0)

    def test_no_call_release_after_sdk_return(self):
        self.check(trace(step(events=[event("reserve"), event("no_call")], after=[])),
                   "FAIL", "SDK-returned")

    def test_false_call_requires_release(self):
        self.check(trace(step(calls=[changed(call(), sdk_returned=False)])), "FAIL", "lacks later release")

    def test_stale_evidence(self):
        s = step(2, 2, before=[{"task": 3, "hold": h()}],
            events=[event("reconcile", evidence_frame=1)], calls=[], after=[])
        self.check(trace(step(), s), "FAIL", "evidence frame")

    def test_missing_hold_witness(self):
        self.check(trace(step(calls=[changed(call(), hold=None)])), "FAIL", "witness mismatch")

    def test_orphan_reservation(self):
        self.check(trace(step(calls=[])), "FAIL", "orphan")

    def test_hold_continuity(self):
        self.check(trace(step(), step(2, 2)), "FAIL", "continuity")

    def test_bad_closing_ledger(self):
        self.check(trace(step(after=[])), "FAIL", "closing hold")

    def test_sequence_gap(self):
        self.check(trace(step(2, 1)), "FAIL", "sequence gap")

    def test_stale_call_and_native_acceptance_claim(self):
        self.check(trace(step(calls=[changed(call(), frame=0)])), "FAIL", "stale call")
        self.check(trace(step(calls=[changed(call(), native_acceptance="ACCEPTED")])),
                   "FAIL", "unsupported native acceptance")

    def test_truncation_no_commands_and_no_trace(self):
        self.check(trace(step())[:-1], "BLOCKED")
        self.check(trace(step(events=[], calls=[], after=[])), "BLOCKED")
        self.check([], "BLOCKED")

    def test_rejected_frame_has_no_commands_and_counts(self):
        r = self.check(trace({"v": 2, "type": "rejected", "seq": 1, "frame": 0},
                             step(2, 1)), "PASS")
        self.assertEqual(r["counts"]["rejected_frames"], 1)

    def test_legacy_v1_trace_remains_readable(self):
        old = step()
        old["v"] = 1
        del old["attempt_before"], old["attempt_after"]
        del old["calls"][0]["attempt"]
        rows = [{"v": 1, "type": "start", "frame": 0, "mode": "supply-defense"},
                old, {"v": 1, "type": "end", "count": 1}]
        result = self.check(rows, "PASS")
        self.assertEqual(result["trace_schema"], 1)

    def test_military_mode_rejects_legacy_v1_schema(self):
        old = step()
        old["v"] = 1
        del old["attempt_before"], old["attempt_after"]
        del old["calls"][0]["attempt"]
        rows = [{"v": 1, "type": "start", "frame": 0,
                 "mode": "military-parallel"}, old,
                {"v": 1, "type": "end", "count": 1}]
        self.check(rows, "FAIL", "requires trace schema v2")

    def test_malformed_json_duplicate_keys_and_nan(self):
        for text in ('{', '{"v":1,"v":1}', '{"v":NaN}'):
            self.assertEqual(a.audit([a.PREFIX + text])["status"], "FAIL")

    def test_log_hash_includes_trailing_bytes_after_error(self):
        raw = (a.PREFIX + "{\ntrailing raw bytes\n").encode()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "log"
            path.write_bytes(raw)
            self.assertEqual(a.audit_file(path)["log_sha256"], hashlib.sha256(raw).hexdigest())

if __name__ == "__main__":
    unittest.main()
