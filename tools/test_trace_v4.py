"""Synthetic v4 integration evidence (not native SC2 outcomes)."""
import copy
import unittest
import trace_audit as a
from test_trace_audit import step, call, changed, h, event, lines, v3_step, trace_v3, attempt_state


def evidence(attempt, gateway, state, order=None, completed=None, candidates=(),
             accepted=None, returned=True, limit=51):
    return dict(attempt_state(attempt, gateway, state, returned=returned),
                evidence_limit=limit, order_frame=order, completed_frame=completed,
                candidates=list(candidates),
                accepted=None if accepted is None else {
                    "tag": accepted, "frame": completed, "attribution": "UNCONFIRMED"})


def v4_step(seq, frame, attempts, *, observed=(), enrolled=(31, 32),
            bound=(31, 32), lost=(), effects=(), gateway_observations=None, **kwargs):
    row = step(seq, frame, before=[], after=[], events=[], calls=[])
    row.update(kwargs)
    if gateway_observations is None:
        # Explicit synthetic order facts from each current fixture stage.
        gateway_observations = [
            {"tag": tag,
             "idle": not any(a["gateway"] == tag and a["state"] == "awaiting_unit"
                             and a["completed_frame"] is None for a in attempts),
             "zealot_order": any(a["gateway"] == tag and a["state"] == "awaiting_unit"
                                and a["completed_frame"] is None for a in attempts)}
            for tag in bound]
    row.update(v=4, lost_gateways=list(lost), military_attempts=attempts,
               observed_gateways=gateway_observations,
               observed_zealots=list(observed), enrolled_gateways=list(enrolled),
               bound_gateways=list(bound), combat_effects=list(effects))
    for c in row["calls"]:
        c.setdefault("action", None)
    return row


def v4_trace(*steps, mode="military-defense"):
    return [{"v": 4, "type": "start", "frame": 0, "mode": mode}, *steps,
            {"v": 4, "type": "end", "count": len(steps)}]


def combat(actor, frame, action="move"):
    return changed(call("combat", actor, 9, frame, 1), action=action)


def effect(actor, admitted, action="move", effect="arrived"):
    return {"task": 9, "actor": actor, "admitted_frame": admitted, "action": action,
            "effect": effect, "attribution": "UNCONFIRMED"}


def combined_trace():
    hold = h(1, [100, 0, 2])
    both = [{"task": 5, "attempt": i, "hold": hold} for i in (1, 2)]
    one = both[1:]
    first = evidence(1, 31, "awaiting_order")
    second = evidence(2, 32, "awaiting_order")
    order1 = evidence(1, 31, "awaiting_unit", 2)
    order2 = evidence(2, 32, "awaiting_unit", 2)
    settled1 = evidence(1, 31, "settled", 2, 3, [40], 40)
    settled2 = evidence(2, 32, "settled", 2, 4, [41], 41)
    return v4_trace(
        v4_step(1, 1, [first, second], bank=[200, 0, 4],
                events=[event("attempt_reserve", 5, hold, attempt=i) for i in (1, 2)],
                calls=[changed(call("train_zealot", 30+i, 5, 1, i), attempt=i, hold=hold)
                       for i in (1, 2)], attempt_after=both),
        v4_step(2, 2, [order1, order2], attempt_before=both, attempt_after=both),
        v4_step(3, 3, [settled1, order2], observed=[40], attempt_before=both,
                attempt_after=one, events=[event("attempt_reconcile", 5, hold,
                                                 attempt=1, evidence_frame=3)],
                calls=[combat(40, 3)]),
        v4_step(4, 4, [settled1, settled2], observed=[40, 41], attempt_before=one,
                events=[event("attempt_reconcile", 5, hold, attempt=2, evidence_frame=4)],
                calls=[combat(41, 4)], effects=[effect(40, 3)]),
        v4_step(5, 5, [settled1, settled2], observed=[40, 41], effects=[effect(41, 4)])
    )


def loss_trace(completion=52):
    first_hold = h(1, [100, 0, 2])
    peer_hold = h(3, [100, 0, 2])
    first = [{"task": 5, "attempt": 1, "hold": first_hold}]
    both = first + [{"task": 5, "attempt": 2, "hold": peer_hold}]
    order1 = evidence(1, 31, "awaiting_unit", 2, limit=51)
    order2 = evidence(2, 32, "awaiting_unit", 4, limit=53)
    lost1 = evidence(1, 31, "quarantined_gateway_lost", 2, limit=51)
    settled2 = evidence(2, 32, "settled", 4, completion, [41], 41, limit=53)
    return v4_trace(
        v4_step(1, 1, [evidence(1,31,"awaiting_order",limit=51)], bank=[100,0,2],
                events=[event("attempt_reserve",5,first_hold,attempt=1)],
                calls=[changed(call("train_zealot",31,5,1,1),attempt=1,hold=first_hold)],
                attempt_after=first),
        v4_step(2, 2, [order1], attempt_before=first, attempt_after=first),
        v4_step(3, 3, [order1,evidence(2,32,"awaiting_order",limit=53)], bank=[200,0,4],
                attempt_before=first,attempt_after=both,
                events=[event("attempt_reserve",5,peer_hold,attempt=2)],
                calls=[changed(call("train_zealot",32,5,3,1),attempt=2,hold=peer_hold)]),
        v4_step(4, 4, [order1, order2], attempt_before=both, attempt_after=both),
        v4_step(5, 5, [lost1, order2], bound=[32],lost=[31],
                attempt_before=both,attempt_after=both),
        v4_step(6, completion, [lost1, settled2], bound=[32], observed=[41],
                attempt_before=both,attempt_after=first,
                events=[event("attempt_reconcile",5,peer_hold,attempt=2,evidence_frame=completion)]),
        mode="military-loss")


class EvidenceTests(unittest.TestCase):
    def audit(self, rows, status="PASS", reason=None):
        result = a.audit(lines(rows))
        self.assertEqual(result["status"], status, result)
        if reason:
            self.assertIn(reason, result["error"]["reason"])
        return result

    def test_combined_pair_reconciles_and_both_actors_progress(self):
        result = self.audit(combined_trace())
        self.assertEqual(result["trace_schema"], 4)
        self.assertEqual(result["counts"]["settled_parallel_pairs"], 1)
        self.assertEqual(result["counts"]["combat_progress_actors"], 2)
        self.assertEqual(result["counts"]["parallel_pairs_with_combat_progress"], 1)
        self.assertEqual(result["causal_attribution"], "NOT_EVALUATED")

    def test_legacy_defense_v3_with_attempt_identity(self):
        row = combined_trace()[1]
        for name in ("observed_zealots", "observed_gateways", "enrolled_gateways", "bound_gateways", "combat_effects"):
            del row[name]
        row["v"] = 3
        for c in row["calls"]:
            del c["action"]
        for attempt in row["military_attempts"]:
            for name in ("evidence_limit", "order_frame", "completed_frame", "candidates", "accepted"):
                del attempt[name]
        self.audit(trace_v3(row, mode="supply-defense"))

    def test_new_combined_mode_requires_v4(self):
        self.audit(trace_v3(v3_step(), mode="military-defense"), "FAIL", "requires trace schema v4")

    def test_third_gateway_after_loss_rejected(self):
        rows = combined_trace()
        rows[2]["enrolled_gateways"] = [31, 32, 33]
        self.audit(rows, "FAIL", "cumulative Gateway slots")

    def test_gateway_call_requires_binding(self):
        rows = combined_trace()
        rows[1]["bound_gateways"] = [31]
        self.audit(rows, "FAIL", "lacks live Gateway binding")

    def test_duplicate_acquired_tag_rejected(self):
        rows = combined_trace()
        rows[4]["military_attempts"][1]["candidates"] = [40]
        rows[4]["military_attempts"][1]["accepted"]["tag"] = 40
        self.audit(rows, "FAIL", "not newly observed")

    def test_no_settlement_from_ambiguous_candidate_graph(self):
        rows = combined_trace()
        # The peer is quarantined against the very same new tag. Both
        # remain candidate owners at the moment of settlement.
        rows[3]["military_attempts"][1] = evidence(
            2, 32, "quarantined_ambiguous_new_units", 2, 3, [40])
        rows[3]["observed_gateways"][1] = {"tag":32,"idle":True,"zealot_order":False}
        self.audit(rows, "FAIL", "ambiguous candidate settled")

    def test_no_candidate_without_transition_or_authority_loss(self):
        rows = combined_trace()
        rows[2]["military_attempts"][0]["candidates"] = [44]
        rows[2]["observed_zealots"] = [44]
        self.audit(rows, "FAIL", "candidate lacks completion")

    def test_order_frame_cannot_be_rewritten(self):
        rows = combined_trace()
        rows[3]["military_attempts"][0]["order_frame"] = 3
        self.audit(rows, "FAIL", "completion lacks earlier observed order")

    def test_settlement_must_reference_current_ready_zealot(self):
        rows = combined_trace()
        rows[3]["observed_zealots"] = []
        self.audit(rows, "FAIL", "not newly observed ready")

    def test_combat_actor_must_come_from_acquisition(self):
        rows = combined_trace()
        rows[3]["calls"][0]["actor"] = 99
        self.audit(rows, "FAIL", "lacks observed military acquisition")

    def test_combat_effect_requires_prior_return_and_appropriate_action(self):
        rows = combined_trace()
        rows[4]["combat_effects"][0]["admitted_frame"] = 4
        self.audit(rows, "FAIL", "lacks prior returned action")
        rows = combined_trace()
        rows[4]["combat_effects"][0]["effect"] = "target_hits_decreased"
        self.audit(rows, "FAIL", "invalid combat effect evidence")

    def test_hold_only_not_movement_or_attack_progress(self):
        rows = combined_trace()
        rows[4]["calls"][0]["action"] = "hold"
        rows[5]["combat_effects"] = [effect(41, 4, "hold", "stationary_observed")]
        result = self.audit(rows)
        self.assertEqual(result["counts"]["parallel_pairs_with_combat_progress"], 0)
        self.assertEqual(result["counts"]["combat_progress_actors"], 1)

    def test_parallel_production_only_does_not_allow_combat(self):
        rows = combined_trace()
        rows[0]["mode"] = "military-parallel"
        self.audit(rows, "FAIL", "combat command in production-only mode")

    def test_order_snapshot_must_show_observed_order(self):
        rows = combined_trace()
        rows[2]["observed_gateways"][0]["zealot_order"] = False
        self.audit(rows, "FAIL", "order evidence missing")

    def test_completion_must_show_idle(self):
        rows = combined_trace()
        rows[3]["observed_gateways"][0]["idle"] = False
        self.audit(rows, "FAIL", "completion lacks current idle")

    def test_loss_isolation_requires_old_peer_and_disjoint_evidence_window(self):
        result = self.audit(loss_trace())
        self.assertEqual(result["counts"]["v4_loss_peer_settlements"], 1)
        self.audit(loss_trace(completion=6), "FAIL", "authority-lost evidence window")

    def test_unchanged_deadline_required(self):
        rows = combined_trace()
        rows[3]["military_attempts"][0]["evidence_limit"] = 52
        self.audit(rows, "FAIL", "changed Attempt evidence limit")

    def test_reject_causal_credit(self):
        rows = combined_trace()
        rows[4]["combat_effects"][0]["attribution"] = "CONFIRMED"
        self.audit(rows, "FAIL", "invalid combat effect evidence")


if __name__ == "__main__":
    unittest.main()
