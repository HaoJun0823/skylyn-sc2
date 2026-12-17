#!/usr/bin/env python3
"""Replay SkyLyn trace v1-v7. PASS is scoped to the recorded internal checks.

No SC2 API, no inferred causal credit, no authentication of the log producer.
Python 3.11+, standard library only.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import sys
from raid_evidence import RaidReplay, check_raid
from navigation_evidence import NavigationReplay
from graph_evidence import GraphReplay

PREFIX = "SKYLYN_TRACE "
MODES = {"initial-defense", "workforce-defense", "supply-defense",
         "military-parallel", "military-no-call", "military-loss", "military-defense", "military-raid", "military-raid-recovery", "military-raid-coordination"}
MILITARY_MODES = {"military-parallel", "military-no-call", "military-loss", "military-defense", "military-raid", "military-raid-recovery", "military-raid-coordination"}
SPENDING = {"train_probe", "build_pylon", "build_gateway", "train_zealot"}
KINDS = SPENDING | {"gather", "combat"}
U64 = 2**64 - 1
U32 = 2**32 - 1
EPS = 1e-5  # f32 supply arithmetic; integer resources remain exact
QUARANTINE_REASONS = {
    "invalid_decision", "unauthorized", "dependency_unavailable",
    "gateway_lost", "not_ready", "unpowered", "busy", "unknown_rule",
    "rule_unavailable", "unknown_ability", "ability_unavailable",
    "budget_exceeded", "deadline", "effect_unconfirmed",
    "ambiguous_new_units", "sdk_not_called", "inactive",
}
ATTEMPT_STATES = {"awaiting_order", "awaiting_unit", "settled", "no_call"} | {
    "quarantined_" + reason for reason in QUARANTINE_REASONS
}

class Invalid(ValueError):
    pass

def require(ok, reason):
    if not ok:
        raise Invalid(reason)

def fields(obj, *names):
    require(type(obj) is dict and set(obj) == set(names),
            "unexpected or missing fields")
    return obj

def uint(x, name, maximum=U64, minimum=0):
    require(type(x) is int and minimum <= x <= maximum, "invalid " + name)
    return x

def boolean(x, name):
    require(type(x) is bool, "invalid " + name)
    return x

def array(x):
    require(type(x) is list, "expected array")
    return x

def cost(x, bank=False):
    require(type(x) is list and len(x) == 3, "invalid cost")
    m, g = uint(x[0], "minerals", U32), uint(x[1], "gas", U32)
    s = x[2]
    if bank and s is None:
        return (m, g, None)
    require(type(s) in (int, float) and -3.4028235e38 <= s <= 3.4028235e38,
            "invalid supply")
    require(bank or s >= 0, "negative hold supply")
    return (m, g, float(s))

def hold(x):
    fields(x, "frame", "cost")
    return (uint(x["frame"], "hold frame"), cost(x["cost"]))

def holds(x):
    out = {}
    for row in array(x):
        fields(row, "task", "hold")
        t = uint(row["task"], "task", minimum=1)
        require(t not in out, "duplicate hold")
        out[t] = hold(row["hold"])
    return out

def attempt_holds(x):
    out = {}
    for row in array(x):
        fields(row, "task", "attempt", "hold")
        key = (uint(row["task"], "task", minimum=1),
               uint(row["attempt"], "attempt", maximum=U32, minimum=1))
        require(key not in out, "duplicate attempt hold")
        out[key] = hold(row["hold"])
    return out

def gateway_tags(x):
    out = set()
    for tag in array(x):
        tag = uint(tag, "lost Gateway", minimum=1)
        require(tag not in out, "duplicate lost Gateway")
        out.add(tag)
    return out

def military_attempts(x, version):
    out = {}
    for row in array(x):
        fields(row, "task", "attempt", "gateway", "sdk_returned", "state",
               *(("evidence_limit", "order_frame", "completed_frame", "candidates", "accepted") if version >= 4 else ()))
        key = (uint(row["task"], "task", minimum=1),
               uint(row["attempt"], "attempt", maximum=U32, minimum=1))
        require(key not in out, "duplicate military Attempt snapshot")
        gateway = uint(row["gateway"], "Gateway", minimum=1)
        returned = row["sdk_returned"]
        require(returned is None or type(returned) is bool,
                "invalid Attempt SDK outcome")
        state = row["state"]
        require(type(state) is str and state in ATTEMPT_STATES,
                "invalid military Attempt state")
        out[key] = (gateway, returned, state)
    return out

def valid_attempt_transition(old, new):
    if old == new:
        return True
    if old == "awaiting_order":
        return new == "awaiting_unit" or new.startswith("quarantined_")
    if old == "awaiting_unit":
        return new == "settled" or new.startswith("quarantined_")
    return False

def pairs(items):
    obj = {}
    for k, v in items:
        require(k not in obj, "duplicate JSON key")
        obj[k] = v
    return obj

def bad_constant(s):
    raise Invalid("non-JSON constant " + s)

def replay_step(row, previous, previous_attempt_actors, previous_attempt_states,
                seen_attempts, last_attempts, all_attempt_actors,
                seen_lost_gateways,
                returned_attempts, parallel_attempts, parallel_pairs,
                reconciled_attempts, no_call_gateways, counts, version, mode):
    if version == 1:
        fields(row, "v", "type", "seq", "frame", "bank", "before", "events", "calls", "after")
    elif version == 2:
        fields(row, "v", "type", "seq", "frame", "bank", "before", "attempt_before",
               "events", "calls", "after", "attempt_after")
    else:
        fields(row, "v", "type", "seq", "frame", "bank", "before", "attempt_before",
               "events", "calls", "after", "attempt_after", "lost_gateways",
               "military_attempts", *(("observed_zealots", "observed_gateways", "enrolled_gateways", "bound_gateways",
                                      "combat_effects") if version >= 4 else ()),
               *(("operation",) if version >= 5 else ()),
               *(("navigation",) if version >= 6 else ()),
               *(("graph",) if version == 7 else ()))
    frame = uint(row["frame"], "frame")
    bank = cost(row["bank"], bank=True)
    ledger = holds(row["before"])
    attempt_ledger = {} if version == 1 else attempt_holds(row["attempt_before"])
    require((ledger, attempt_ledger) == previous, "hold continuity mismatch")
    attempt_actors = previous_attempt_actors.copy()
    require(all(h[0] < frame for h in ledger.values())
            and all(h[0] < frame for h in attempt_ledger.values()), "nonhistorical opening hold")
    states = [(ledger.copy(), attempt_ledger.copy())]
    reserves = {}
    releases = {}
    reconciled_this_step = set()
    for i, ev in enumerate(array(row["events"]), 1):
        require(type(ev) is dict, "invalid event")
        kind = ev.get("kind")
        t = uint(ev["task"], "task", minimum=1)
        h = hold(ev["hold"])
        is_attempt = kind in {"attempt_reserve", "attempt_no_call", "attempt_reconcile"}
        attempt = uint(ev["attempt"], "attempt", maximum=U32, minimum=1) if is_attempt else None
        key = (t, attempt)
        if kind in {"reconcile", "attempt_reconcile"}:
            fields(ev, "kind", "task", "hold", "evidence_frame", *(('attempt',) if is_attempt else ()))
        elif is_attempt:
            fields(ev, "kind", "task", "attempt", "hold")
        else:
            fields(ev, "kind", "task", "hold")
        target = attempt_ledger if is_attempt else ledger
        target_key = (t, attempt) if is_attempt else t
        if kind in {"reserve", "attempt_reserve"}:
            require(target_key not in target and key not in reserves, "duplicate reservation")
            if is_attempt:
                require(target_key not in seen_attempts, "attempt identity reused")
                expected = last_attempts.get(t, 0) + 1
                require(attempt == expected,
                        "attempt identity is not the next task-local sequence")
                seen_attempts.add(target_key)
                last_attempts[t] = attempt
            require(h[0] == frame, "reservation frame mismatch")
            require(bank[2] is not None and bank[2] >= 0, "reservation against unknown bank")
            total_holds = list(ledger.values()) + list(attempt_ledger.values())
            totals = [sum(v[1][j] for v in total_holds) for j in range(3)]
            for j in range(3):
                limit = max(0, bank[j] - totals[j])
                require(h[1][j] <= limit + (EPS if j == 2 else 0),
                        "reservation exceeds unreserved bank")
            target[target_key] = h
            reserves[key] = (i, h)
            counts["reservations"] += 1
        elif kind in {"no_call", "reconcile", "attempt_no_call", "attempt_reconcile"}:
            require(target.get(target_key) == h, "release does not match live hold")
            if kind in {"no_call", "attempt_no_call"}:
                require(h[0] == frame and key in reserves, "no-call release of historical hold")
                releases[key] = i
                counts["no_call_releases"] += 1
                if kind == "attempt_no_call":
                    counts["attempt_no_call_releases"] += 1
            else:
                evidence = uint(ev["evidence_frame"], "evidence frame")
                require(h[0] < evidence <= frame, "invalid reconciliation evidence frame")
                counts["reconciliations"] += 1
                if is_attempt:
                    counts["attempt_reconciliations"] += 1
                    reconciled_attempts.add(target_key)
                    reconciled_this_step.add(target_key)
                    if target_key in parallel_attempts:
                        counts["parallel_attempt_reconciliations"] += 1
                        if any(active != target_key and active in parallel_attempts
                               for active in attempt_ledger):
                            counts["independent_parallel_reconciliations"] += 1
                    counts["settled_parallel_pairs"] = sum(
                        pair.issubset(reconciled_attempts) for pair in parallel_pairs)
            del target[target_key]
        else:
            raise Invalid("unknown ledger event")
        states.append((ledger.copy(), attempt_ledger.copy()))

    if version >= 2:
        peak_attempt_holds = max((len(state[1]) for state in states), default=0)
        counts["max_concurrent_attempts"] = max(
            counts["max_concurrent_attempts"], peak_attempt_holds)
        require(peak_attempt_holds <= 2,
                "more than two concurrent Gateway attempts")

    actors = set()
    spending = {}
    last_cursor = 0
    for c in array(row["calls"]):
        if version == 1:
            fields(c, "kind", "actor", "task", "frame", "sdk_returned", "granted",
                   "retired", "claim", "hold", "cursor", "native_acceptance")
        else:
            fields(c, "kind", "actor", "task", "frame", "sdk_returned", "granted",
                   "retired", "claim", "attempt", "hold", "cursor", "native_acceptance",
                   *(("action",) if version >= 4 else ()),
                   *(("phase", "point", "target") if version >= 5 else ()),
                   *(("recovery",) if version >= 6 else ()))
        kind = c["kind"]
        require(type(kind) is str and kind in KINDS, "unknown command kind")
        actor = uint(c["actor"], "actor", minimum=1)
        task = uint(c["task"], "task", minimum=1)
        attempt = None if version == 1 or c["attempt"] is None else uint(c["attempt"], "attempt", maximum=U32, minimum=1)
        if version >= 2:
            if attempt is not None:
                require(kind == "train_zealot",
                        "attempt identity is only valid for Zealot calls")
            if (mode in MILITARY_MODES or version >= 3) and kind == "train_zealot":
                require(attempt is not None,
                        "military Zealot call lacks attempt identity")
        key = (task, attempt)
        require(uint(c["frame"], "call frame") == frame, "stale call frame")
        require(actor not in actors, "duplicate Actor admission in frame")
        actors.add(actor)
        returned = boolean(c["sdk_returned"], "sdk_returned")
        granted = boolean(c["granted"], "granted")
        retired = boolean(c["retired"], "retired")
        claim = None if c["claim"] is None else uint(c["claim"], "claim", minimum=1)
        require(granted and not retired and claim == task, "invalid authorization or task claim")
        require(c["native_acceptance"] == "UNCONFIRMED", "unsupported native acceptance claim")
        cursor = uint(c["cursor"], "event cursor", maximum=len(states)-1)
        require(cursor >= last_cursor, "call event cursor regressed")
        last_cursor = cursor
        witness = None if c["hold"] is None else hold(c["hold"])
        witness_ledger = states[cursor][1] if attempt is not None else states[cursor][0]
        witness_key = (task, attempt) if attempt is not None else task
        require(witness == witness_ledger.get(witness_key), "admission hold witness mismatch")
        if kind in SPENDING:
            require(key not in spending and key in reserves and witness is not None,
                    "spending without unique current reservation")
            index, reserved = reserves[key]
            require(index <= cursor and reserved == witness, "spending before reservation")
            if attempt is not None:
                require(index == cursor,
                        "Attempt call was not immediately preceded by its reservation")
                for active_key in states[cursor][1]:
                    if active_key != key and active_key in attempt_actors:
                        require(attempt_actors[active_key] != actor,
                                "Gateway reused while another attempt is unresolved")
                attempt_actors[key] = actor
                require(key not in all_attempt_actors,
                        "Attempt call identity reused")
                all_attempt_actors[key] = (actor, returned)
                if returned and len(states[cursor][1]) > 1:
                    counts["parallel_attempt_calls"] += 1
                    parallel_attempts.update(states[cursor][1])
                    for active_key in states[cursor][1]:
                        if active_key != key and active_key in returned_attempts:
                            parallel_pairs.add(frozenset((key, active_key)))
                if returned:
                    if actor in no_call_gateways and no_call_gateways[actor] != key:
                        counts["no_call_gateway_recoveries"] += 1
                        del no_call_gateways[actor]
                    returned_attempts.add(key)
            if returned:
                require(key not in releases, "SDK-returned spend released as no-call")
            else:
                require(releases.get(key, 0) > cursor, "no-call spend lacks later release")
                if attempt is not None:
                    no_call_gateways[actor] = key
            spending[key] = returned
            counts["spending_calls"] += 1
        else:
            require(witness is None, "nonspending task has spending hold")
        counts["calls"] += 1
        counts["sdk_returned" if returned else "sdk_not_called"] += 1
        counts["kind:" + kind] += 1
    for key in reserves:
        require(key in spending or key in releases, "orphan reservation")
    require(holds(row["after"]) == ledger, "closing hold mismatch")
    if version >= 2:
        require(attempt_holds(row["attempt_after"]) == attempt_ledger, "closing attempt hold mismatch")
    attempt_states = previous_attempt_states
    if version >= 3:
        lost = gateway_tags(row["lost_gateways"])
        require(not (lost & seen_lost_gateways), "lost Gateway reported more than once")
        seen_lost_gateways.update(lost)
        counts["lost_gateways_observed"] += len(lost)
        attempt_states = military_attempts(row["military_attempts"], version)
        require(set(attempt_states) == set(all_attempt_actors),
                "military Attempt snapshot coverage mismatch")
        for key, (gateway, returned, state) in attempt_states.items():
            actor, called = all_attempt_actors[key]
            require(gateway == actor and returned is called,
                    "military Attempt snapshot contradicts its call")
            old = previous_attempt_states.get(key)
            if old is None:
                require(state == ("awaiting_order" if called else "no_call"),
                        "invalid initial military Attempt state")
            else:
                require(old[:2] == (gateway, returned)
                        and valid_attempt_transition(old[2], state),
                        "invalid military Attempt state transition")
            if state in {"no_call", "settled"}:
                require(key not in attempt_ledger,
                        "terminal military Attempt retained a hold")
            else:
                require(called and key in attempt_ledger,
                        "unresolved military Attempt lacks a returned call or hold")
            if state == "no_call":
                require(not called, "no-call Attempt reports an SDK return")
            if state == "settled":
                require(called and key in reconciled_attempts,
                        "settled Attempt lacks reconciliation evidence")
            if state == "quarantined_gateway_lost" and (
                    old is None or old[2] != "quarantined_gateway_lost"):
                require(gateway in lost,
                        "Gateway-loss quarantine lacks same-step loss evidence")
                counts["gateway_loss_quarantines"] += 1
        loss_live = {key for key, (_, _, state) in attempt_states.items()
                     if state == "quarantined_gateway_lost" and key in attempt_ledger}
        for key in reconciled_this_step:
            if any(lost_key != key for lost_key in loss_live):
                counts["gateway_loss_peer_reconciliations"] += 1
    attempt_actors = {key: actor for key, actor in attempt_actors.items()
                      if key in attempt_ledger}
    return (ledger, attempt_ledger), attempt_actors, attempt_states

def identities(rows, name):
    result = set()
    for row in array(rows):
        tag = uint(row, name, minimum=1)
        require(tag not in result, "duplicate " + name)
        result.add(tag)
    return result


class EvidenceV4:
    """Replay cumulative evidence separately from the admission ledger.

    This checks recorded observations, never independently authenticates SDK
    state or establishes causal attribution.
    """
    def __init__(self):
        self.seen = set()
        self.enrolled = set()
        self.bound = set()
        self.retired = set()
        self.admission_frames = {}
        self.details = {}
        self.limits = {}
        self.combat_calls = {}
        self.latest_combat = {}
        self.progress = set()
        self.loss_pairs = set()

    def check(self, row, states, pairs, counts, mode):
        frame = row["frame"]
        observed = identities(row["observed_zealots"], "ready Zealot")
        fresh = observed - self.seen
        self.seen.update(observed)
        enrolled = identities(row["enrolled_gateways"], "enrolled Gateway")
        bound = identities(row["bound_gateways"], "bound Gateway")
        lost = identities(row["lost_gateways"], "lost Gateway")
        observed_gates = {}
        for gate in array(row["observed_gateways"]):
            fields(gate, "tag", "idle", "zealot_order")
            tag = uint(gate["tag"], "observed Gateway", minimum=1)
            require(tag not in observed_gates, "duplicate observed Gateway")
            observed_gates[tag] = (boolean(gate["idle"], "Gateway idle"),
                                   boolean(gate["zealot_order"], "Gateway order"))
        require(bound <= observed_gates.keys() and not (lost & observed_gates.keys()),
                "binding or loss contradicts current Gateway observation")
        require(self.enrolled <= enrolled and len(enrolled) <= 2,
                "cumulative Gateway slots exceeded or erased")
        require(bound <= enrolled and lost <= enrolled and not (lost & bound),
                "invalid bound or lost Gateway")
        self.retired.update((enrolled - bound) | lost)
        require(not (bound & self.retired), "retired Gateway rebound")
        require(not (observed & enrolled), "Gateway and Zealot identity conflict")
        self.enrolled, self.bound = enrolled, bound
        for c in row["calls"]:
            if c["kind"] == "train_zealot":
                require(c["actor"] in bound, "Zealot call lacks live Gateway binding")
                self.admission_frames[(c["task"], c["attempt"])] = frame

        require(len({key[0] for key in states}) <= 1, "multiple military production tasks")
        current = {}
        reconciliations = {(ev["task"], ev["attempt"]): ev["evidence_frame"]
                           for ev in row["events"] if ev["kind"] == "attempt_reconcile"}
        new_settlements = set()
        for a in row["military_attempts"]:
            key = (a["task"], a["attempt"])
            gateway, returned, state = states[key]
            require(gateway in enrolled, "Attempt uses an unenrolled Gateway")
            if state in ("awaiting_order", "awaiting_unit"):
                require(gateway in bound, "live Attempt on unbound Gateway")
            order = a["order_frame"]
            completion = a["completed_frame"]
            admission = self.admission_frames[key]
            limit = uint(a["evidence_limit"], "attempt evidence limit")
            require(admission < limit and limit == self.limits.setdefault(key, limit),
                    "invalid or changed Attempt evidence limit")
            if order is not None:
                order = uint(order, "order frame")
                require(admission < order <= min(frame, limit) and returned, "invalid observed order frame")
            if completion is not None:
                completion = uint(completion, "completion frame")
                require(order is not None and order < completion <= min(frame, limit),
                        "completion lacks earlier observed order")
            candidates = identities(a["candidates"], "candidate Zealot")
            old = self.details.get(key)
            if old is None:
                require(order is None and completion is None and not candidates,
                        "evidence on admission frame")
                old_order, old_completion, old_candidates, old_accepted, old_state = (
                    None, None, set(), None, None)
            else:
                old_order, old_completion, old_candidates, old_accepted, old_state = old
            for value, previous in ((order, old_order), (completion, old_completion)):
                require(value == previous or (previous is None and value == frame),
                        "historical order or completion evidence changed")
            if order != old_order:
                require(observed_gates.get(gateway, (False, False))[1],
                        "order evidence missing in current Gateway observation")
            if completion != old_completion:
                require(observed_gates.get(gateway) == (True, False),
                        "completion lacks current idle Gateway observation")
            require(old_candidates <= candidates, "candidate evidence erased")
            require(candidates - old_candidates <= fresh,
                    "candidate not newly observed ready")
            if candidates - old_candidates:
                require(frame <= limit, "candidate recorded after evidence limit")
                require(completion == frame or state in
                        ("quarantined_gateway_lost", "quarantined_unauthorized"),
                        "candidate lacks completion or authority-loss window")
            require(state != "awaiting_unit" or order is not None,
                    "awaiting unit lacks order evidence")
            accepted = a["accepted"]
            if state == "settled":
                fields(accepted, "tag", "frame", "attribution")
                tag = uint(accepted["tag"], "acquired Zealot", minimum=1)
                acquired_frame = uint(accepted["frame"], "acquisition frame")
                require(accepted["attribution"] == "UNCONFIRMED"
                        and completion is not None and completion <= acquired_frame <= frame
                        and candidates == {tag}, "invalid settlement evidence")
                if old_accepted is None:
                    require(acquired_frame == frame and frame < limit and tag in observed
                            and reconciliations.get(key) == frame,
                            "settlement lacks current observed acquisition/reconciliation")
                    new_settlements.add(key)
                else:
                    require(accepted == old_accepted, "acquisition evidence changed")
            else:
                require(accepted is None, "unsettled Attempt has acquisition")
            if old_state == "settled":
                require((order, completion, candidates, accepted) == old[:4],
                        "settled evidence changed")
            current[key] = (order, completion, candidates, accepted, state)

        require(new_settlements == set(reconciliations),
                "Attempt reconciliation lacks new settlement")
        acquired = {key: a[3]["tag"] for key, a in current.items() if a[3] is not None}
        require(len(set(acquired.values())) == len(acquired), "duplicate acquired Zealot")
        # Include every unresolved component and the new settlements together.
        degree = Counter(tag for key, a in current.items()
                         if a[4] not in ("settled", "no_call") or key in new_settlements
                         for tag in a[2])
        for key in new_settlements:
            tag = acquired[key]
            require(degree[tag] == 1, "ambiguous candidate settled")
            # When a new unit appears in an authority-lost Attempt's still
            # open evidence window, runtime must include that candidate
            # edge. A missing edge must not enable a peer settlement.
            require(not any(other != key
                            and a[4] in ("quarantined_gateway_lost", "quarantined_unauthorized")
                            and self.admission_frames[other] < frame <= self.limits[other]
                            and tag in fresh for other, a in current.items()),
                    "settlement overlaps authority-lost evidence window")

        # A loss experiment must isolate a peer already unresolved when
        # the loss occurred, not an unrelated future reservation.
        opening = attempt_holds(row["attempt_before"])
        closing = attempt_holds(row["attempt_after"])
        for key, a in current.items():
            old = self.details.get(key)
            if a[4] == "quarantined_gateway_lost" and (old is None or old[4] != a[4]):
                for peer in opening:
                    pair = frozenset((key, peer))
                    if key != peer and key[0] == peer[0] and pair in pairs:
                        self.loss_pairs.add((key, peer))
        for lost_key, peer in self.loss_pairs:
            if lost_key in closing and peer in new_settlements:
                counts["v4_loss_peer_settlements"] += 1

        previous_combat = self.latest_combat.copy()
        for c in row["calls"]:
            action = c["action"]
            if c["kind"] == "combat":
                require(mode not in MILITARY_MODES or mode in ("military-defense", "military-raid", "military-raid-recovery", "military-raid-coordination"),
                        "combat command in production-only mode")
                require(action in ("move", "attack", "hold"), "invalid combat action")
                require(c["actor"] in acquired.values() and c["actor"] in observed,
                        "combat Actor lacks observed military acquisition")
                key = (c["task"], c["actor"], frame)
                self.latest_combat[c["actor"]] = key
                if c["sdk_returned"]:
                    self.combat_calls[key] = action
            else:
                require(action is None, "noncombat command has combat action")
        effects = set()
        legal = {"move": {"arrived", "moved_closer"}, "attack": {"target_hits_decreased"},
                 "hold": {"stationary_observed"}}
        for effect in array(row["combat_effects"]):
            fields(effect, "task", "actor", "admitted_frame", "action", "effect", "attribution")
            task = uint(effect["task"], "combat task", minimum=1)
            actor = uint(effect["actor"], "combat Actor", minimum=1)
            admitted = uint(effect["admitted_frame"], "combat admitted frame")
            action = effect["action"]
            key = (task, actor, admitted)
            require(admitted < frame and previous_combat.get(actor) == key and key in self.combat_calls
                    and self.combat_calls[key] == action and actor in observed,
                    "combat effect lacks prior returned action and current observation")
            require(action in legal and effect["effect"] in legal[action]
                    and effect["attribution"] == "UNCONFIRMED",
                    "invalid combat effect evidence")
            require(key not in effects, "duplicate combat effect within step")
            effects.add(key)
            counts["combat_effects"] += 1
            if action in ("move", "attack"):
                self.progress.add(actor)
        counts["combat_progress_actors"] = len(self.progress)
        counts["parallel_pairs_with_combat_progress"] = sum(
            all(key in acquired and acquired[key] in self.progress for key in pair)
            for pair in pairs)
        self.details = current


def audit(lines):
    counts = Counter()
    ledger = ({}, {})
    started = ended = False
    seq = 0
    frame = None
    mode = None
    trace_version = None
    error = None
    line_no = 0
    attempt_actors = {}
    attempt_states = {}
    seen_attempts = set()
    last_attempts = {}
    all_attempt_actors = {}
    seen_lost_gateways = set()
    returned_attempts = set()
    parallel_attempts = set()
    parallel_pairs = set()
    reconciled_attempts = set()
    no_call_gateways = {}
    v4 = EvidenceV4()
    v5 = RaidReplay()
    v6 = NavigationReplay()
    v7 = GraphReplay()
    try:
        for line_no, line in enumerate(lines, 1):
            if not line.startswith(PREFIX):
                continue
            row = json.loads(line[len(PREFIX):], object_pairs_hook=pairs,
                             parse_constant=bad_constant)
            require(type(row) is dict and type(row.get("v")) is int and row["v"] in (1, 2, 3, 4, 5, 6, 7),
                    "unsupported trace schema")
            if trace_version is None:
                trace_version = row["v"]
            require(row["v"] == trace_version, "mixed trace schemas")
            kind = row.get("type")
            require(not ended, "trace record after end")
            if kind == "start":
                fields(row, "v", "type", "frame", "mode")
                require(not started, "duplicate start")
                require(type(row["mode"]) is str and row["mode"] in MODES, "invalid mode")
                mode = row["mode"]
                require(mode not in MILITARY_MODES or trace_version >= 2,
                        "military mode requires trace schema v2 or newer")
                require(mode != "military-defense" or trace_version >= 4,
                        "combined defense requires trace schema v4")
                require((mode == "military-raid") == (trace_version == 5), "raid requires trace v5 exclusively")
                require((mode == "military-raid-recovery") == (trace_version == 6), "recovery requires trace v6 exclusively")
                require((mode == "military-raid-coordination") == (trace_version == 7), "coordination requires trace v7 exclusively")
                frame = uint(row["frame"], "initial frame")
                v5.start_frame = frame
                started = True
            elif kind == "end":
                fields(row, "v", "type", "count")
                require(started and uint(row["count"], "end count") == seq,
                        "end count mismatch or missing start")
                ended = True
            elif kind in ("step", "rejected"):
                require(started, "missing start")
                require(uint(row.get("seq"), "sequence") == seq+1, "sequence gap or duplicate")
                seq += 1
                f = uint(row.get("frame"), "frame")
                if kind == "rejected":
                    fields(row, "v", "type", "seq", "frame")
                    counts["rejected_frames"] += 1
                else:
                    require(f > frame, "accepted frame not increasing")
                    ledger, attempt_actors, attempt_states = replay_step(
                        row, ledger, attempt_actors, attempt_states,
                        seen_attempts, last_attempts, all_attempt_actors,
                        seen_lost_gateways,
                        returned_attempts, parallel_attempts, parallel_pairs,
                        reconciled_attempts, no_call_gateways,
                        counts, trace_version, mode)
                    if trace_version >= 4:
                        v4.check(row, attempt_states, parallel_pairs, counts, mode)
                    if trace_version >= 5:
                        check_raid(v5,row,counts,require=require,fields=fields,uint=uint,array=array)
                    if trace_version == 7:
                        v7.check(row,counts,v6.history,require=require,fields=fields,uint=uint,array=array)
                    if trace_version >= 6:
                        v6.check(row,counts,require=require,fields=fields,uint=uint,array=array)
                    frame = f
                    counts["steps"] += 1
            else:
                raise Invalid("unknown trace record")
    except (Invalid, ValueError, TypeError, KeyError, OverflowError) as exc:
        error = {"line": line_no, "reason": str(exc)}
    if error:
        status, reason = "FAIL", "trace contradiction or invalid record"
    elif not started or not ended:
        status, reason = "BLOCKED", "missing start/end; no complete trace"
    elif counts["calls"] == 0:
        status, reason = "BLOCKED", "no command admission coverage"
    else:
        status, reason = "PASS", "recorded internal checks only"
    counts["gateway_loss_holds_remaining"] = sum(
        key in ledger[1] and state == "quarantined_gateway_lost"
        for key, (_, _, state) in attempt_states.items())
    return {"schema": "skylyn-sc2-trace-audit/7" if trace_version == 7 else ("skylyn-sc2-trace-audit/6" if trace_version == 6 else ("skylyn-sc2-trace-audit/5" if trace_version == 5 else "skylyn-sc2-trace-audit/4")), "trace_schema": trace_version, "status": status,
            "reason": reason, "mode": mode, "complete": started and ended,
            "last_accepted_frame": frame, "records": seq,
            "counts": dict(counts), "remaining_holds": sum(map(len,ledger)),
            **({"raid_objective": v5.previous["decision"]["objective"] if v5.previous else None}
               if trace_version in (5,6,7) else {}),
            "error": error, "native_acceptance": "NOT_EVALUATED",
            "causal_attribution": "NOT_EVALUATED", "conformance": "NOT_EVALUATED"}

def audit_file(path):
    # Hash the exact bytes being parsed, not a separate earlier read.
    digest = hashlib.sha256()
    with Path(path).open("rb") as f:
        def lines():
            for raw in f:
                digest.update(raw)
                yield raw.decode("utf-8", errors="replace")
        result = audit(lines())
        # Audit stops at first contradiction; still hash all remaining bytes.
        for raw in f:
            digest.update(raw)
    result["log_sha256"] = digest.hexdigest()
    return result

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    try:
        result = audit_file(args.log)
        text = json.dumps(result, indent=2, ensure_ascii=False) + "\n"
        if args.out:
            with args.out.open("x", encoding="utf-8") as f:
                f.write(text)
        print(text, end="")
    except OSError as exc:
        print("BLOCKED: " + str(exc), file=sys.stderr)
        return 2
    return {"PASS": 0, "FAIL": 1, "BLOCKED": 2}[result["status"]]

if __name__ == "__main__":
    raise SystemExit(main())
