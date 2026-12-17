"""Synthetic, independently authored allocation records. Not Rust output."""
import copy
import json
import unittest

from portfolio_evidence import PREFIX, audit


def make_task(task, priority, count, seq, frame, pre="waiting", post="waiting", roster=(), launch=None):
    d = {"id": task, "team": 6, "fixed_base": 9, "home": [0, 0], "home_radius": 4,
         "members": count, "launch_deadline": 60, "objective": [20, task-10]}
    return {"priority": priority, "phase_before": pre,
            "operation": {"decision": d, "phase": post, "launch_frame": launch,
                          "members": [{"tag": tag, "status": status} for tag, status in roster]},
            "navigation": {"policy": {"task": task, "team": 6}},
            "graph": {"frame": frame, "tick": seq, "policy": {"task": task, "team": 6}}}


def candidate(tag, state="guard", task=None, idle=True, move=True, pos=(2, 2)):
    return {"tag": tag, "state": state, "assigned": task, "claim": task,
            "granted": state != "revoked", "retired": state == "revoked",
            "pos": list(pos) if pos is not None else None, "idle": idle, "move_available": move}


def alloc(task, priority, count, eligible, available, selected, result):
    return dict(task=task, priority=priority, count=count, eligible=eligible, available=available,
                selected=selected, result=result)


def call(tag, task, frame, returned=True):
    return dict(actor=tag, task=task, frame=frame, kind="combat", claim=task, granted=True, retired=False,
                native_acceptance="UNCONFIRMED", sdk_returned=returned, phase="advancing", action="move")


def row(seq, frame, candidates, pool, before, after, allocations, tasks,
        claims_before=(), claims_after=(), calls=()):
    return dict(schema=1, seq=seq, frame=frame, candidates=candidates, pool=pool,
                consumed_before=list(before), consumed_after=list(after), allocations=allocations,
                tasks=tasks, claims_before_dispatch=list(claims_before), claims_after=list(claims_after),
                calls=list(calls))


def fixture():
    """Strict wait, concurrent groups, then release & no reuse."""
    launch = [[40, 10], [41, 11]]
    a = row(1, 7, [candidate(40, move=None)], [40], [], [],
            [alloc(10, 1, 1, [], [], [], "insufficient"),
             alloc(11, 2, 1, [], [], [], "higher_priority"),
             alloc(12, 3, 1, [], [], [], "higher_priority")],
            [make_task(i, i-9, 1, 1, 7) for i in (10, 11, 12)])
    b = row(2, 8, [candidate(40), candidate(41)], [40, 41], [], launch,
            [alloc(10, 1, 1, [40, 41], [40, 41], [40], "assigned"),
             alloc(11, 2, 1, [40, 41], [41], [41], "assigned"),
             alloc(12, 3, 1, [40, 41], [], [], "insufficient")],
            [make_task(10, 1, 1, 2, 8, post="advancing", roster=[(40, "active")], launch=8),
             make_task(11, 2, 1, 2, 8, post="advancing", roster=[(41, "active")], launch=8),
             make_task(12, 3, 1, 2, 8)],
            launch, launch, [call(40, 10, 8), call(41, 11, 8)])
    c = row(3, 9, [candidate(40), candidate(41, "revoked")], [], launch, launch,
            [alloc(12, 3, 1, [], [], [], "insufficient")],
            [make_task(10, 1, 1, 3, 9, "cancelled", "cancelled", [(40, "released")], 8),
             make_task(11, 2, 1, 3, 9, "paused", "paused", [(41, "revoked")], 8),
             make_task(12, 3, 1, 3, 9)])
    return [a, b, c]


def encode(rows):
    return [PREFIX + json.dumps(r) for r in rows]


class PortfolioTests(unittest.TestCase):
    def check_bad(self, mutate):
        rows = copy.deepcopy(fixture())
        mutate(rows)
        self.assertEqual(audit(encode(rows))["status"], "FAIL")

    def test_parallel_and_release(self):
        result = audit(encode(fixture()), True)
        self.assertEqual(result["status"], "PASS", result)
        self.assertEqual(result["parallel_claim_frames"], 1)
        self.assertEqual(result["parallel_sdk_return_frames"], 1)
        self.assertEqual(result["unique_allocated"], 2)

    def test_no_parallel_gate(self):
        result = audit(encode(fixture()[:1]), True)
        self.assertEqual(result["status"], "BLOCKED", result)

    def test_empty_rejected(self):
        self.assertEqual(audit([])["status"], "FAIL")

    def test_repeated_frame(self):
        self.check_bad(lambda r: r[2].update(frame=8))

    def test_missing_waiter(self):
        self.check_bad(lambda r: r[0]["allocations"].pop())

    def test_backfill_not_allowed(self):
        self.check_bad(lambda r: r[0]["allocations"][1].update(result="assigned", selected=[40]))

    def test_duplicate_actor(self):
        self.check_bad(lambda r: r[1]["allocations"][1].update(selected=[40]))

    def test_ignores_actor_availability(self):
        self.check_bad(lambda r: r[1]["candidates"][0].update(move_available=False))

    def test_foreign_order(self):
        self.check_bad(lambda r: r[1]["candidates"][0].update(idle=False))

    def test_offsite_actor(self):
        self.check_bad(lambda r: r[1]["candidates"][0].update(pos=[10, 10]))

    def test_wrong_priority(self):
        self.check_bad(lambda r: r[1]["allocations"].reverse())

    def test_ungranted_actor(self):
        self.check_bad(lambda r: r[1]["candidates"][0].update(granted=False))

    def test_reuse_released_actor(self):
        self.check_bad(lambda r: r[2].update(pool=[40]))

    def test_lost_tombstone(self):
        self.check_bad(lambda r: r[2]["consumed_before"].pop())

    def test_wrong_call_claim(self):
        self.check_bad(lambda r: r[1]["calls"][1].update(claim=10))

    def test_duplicate_call(self):
        self.check_bad(lambda r: r[1]["calls"].append(copy.deepcopy(r[1]["calls"][0])))

    def test_stale_graph(self):
        self.check_bad(lambda r: r[1]["tasks"][1]["graph"].update(frame=7))

    def test_frozen_priority(self):
        self.check_bad(lambda r: r[2]["tasks"][2].update(priority=4))

    def test_roster_mutation(self):
        self.check_bad(lambda r: r[2]["tasks"][0]["operation"].update(members=[]))

    def test_missing_active_claim(self):
        self.check_bad(lambda r: r[1]["claims_after"].pop())

    def test_no_call_releases(self):
        rows = fixture()[:2]
        rows[1]["calls"][1]["sdk_returned"] = False
        rows[1]["tasks"][1]["operation"]["members"][0]["status"] = "paused"
        rows[1]["claims_after"] = [[40, 10]]
        result = audit(encode(rows))
        self.assertEqual(result["status"], "PASS", result)
        self.assertEqual(result["sdk_no_calls"], 1)
        self.assertEqual(audit(encode(rows), True)["status"], "BLOCKED")

    def test_no_call_cannot_keep_claim(self):
        self.check_bad(lambda r: r[1]["calls"][0].update(sdk_returned=False))

    def test_active_claim_carried_into_next_frame(self):
        rows = fixture()[:2]
        both = [[40, 10], [41, 11]]
        carry = row(3, 9, [candidate(40, "assigned", 10), candidate(41, "assigned", 11)],
                    [], both, both, [alloc(12, 3, 1, [], [], [], "insufficient")],
                    [make_task(10, 1, 1, 3, 9, "advancing", "advancing", [(40, "active")], 8),
                     make_task(11, 2, 1, 3, 9, "advancing", "advancing", [(41, "active")], 8),
                     make_task(12, 3, 1, 3, 9)], both, both)
        result = audit(encode(rows + [carry]), True)
        self.assertEqual(result["status"], "PASS", result)
        self.assertEqual(result["parallel_claim_frames"], 2)
        carry["candidates"][0]["claim"] = 11
        self.assertEqual(audit(encode(rows + [carry]))["status"], "FAIL")

    def test_partial_group_not_allowed(self):
        rows = fixture()[:1]
        rows[0]["tasks"][0]["operation"]["decision"]["members"] = 2
        rows[0]["candidates"][0]["move_available"] = True
        rows[0]["allocations"][0].update(count=2, eligible=[40], available=[40], selected=[40], result="assigned")
        self.assertEqual(audit(encode(rows))["status"], "FAIL")


if __name__ == "__main__":
    unittest.main()
