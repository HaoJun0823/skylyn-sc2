"""Exercise the experiment gate with synthetic processes and traces."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import experiment
import validate
from test_trace_audit import (lines, trace, step, event, call, changed, h,
                              v3_step, trace_v3, attempt_state)

class ExperimentTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        (self.root / "Cargo.toml").write_text("[package]\nname='fixture'\n")
        (self.root / "host-probe").mkdir()
        self.lock = self.root / "host-probe" / "Cargo.lock"
        self.lock.write_text("version = 3\n")
        self.out = self.root / "runs" / "test"

    def preflight(self, root, out, scope, timeout):
        out.mkdir()
        result = {"overall": "PASS", "source_sha256": validate.source_manifest(root),
                  "locks": validate.lock_evidence(root, out)}
        (out / "report.json").write_text(json.dumps(result))
        return result

    def fake_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
        log.write_text("".join(lines(trace(step()))))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def fake_military_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        parallel = step(bank=[200, 0, 4], events=[
            event("attempt_reserve", 5, h1, attempt=1),
            event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}])
        settled = step(2, 2, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 1, "hold": h1},
                {"task": 5, "attempt": 2, "hold": h2}],
            events=[event("attempt_reconcile", 5, h1, attempt=1, evidence_frame=2),
                    event("attempt_reconcile", 5, h2, attempt=2, evidence_frame=2)],
            calls=[], after=[], attempt_after=[])
        mode = "military-loss" if argv[-1] == "--initial-military-loss" else "military-parallel"
        rows = trace(parallel, settled, mode=mode)
        log.write_text("".join(lines(rows)))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def fake_unsettled_military_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        parallel = step(bank=[200, 0, 4], events=[
            event("attempt_reserve", 5, h1, attempt=1),
            event("attempt_reserve", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1},
                                     {"task": 5, "attempt": 2, "hold": h2}])
        log.write_text("".join(lines(trace(parallel, mode="military-parallel"))))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def fake_serial_military_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
        rows = trace(step(), mode="military-parallel")
        log.write_text("".join(lines(rows)))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def fake_failed_parallel_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
        h1, h2 = h(1, [100, 0, 2]), h(1, [100, 0, 2])
        parallel = step(bank=[200, 0, 4], events=[
            event("attempt_reserve", 5, h1, attempt=1),
            event("attempt_reserve", 5, h2, attempt=2),
            event("attempt_no_call", 5, h2, attempt=2)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1), attempt=1, hold=h1),
                   changed(call("train_zealot", 32, 5, 1, 2), attempt=2,
                           sdk_returned=False, hold=h2)],
            after=[], attempt_after=[{"task": 5, "attempt": 1, "hold": h1}])
        log.write_text("".join(lines(trace(parallel, mode="military-parallel"))))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def no_call_runtime(self, argv, root, out, recovery=True):
        log = out / "native_run.log"
        h1 = h(1, [100, 0, 2])
        h2, h3 = h(2, [100, 0, 2]), h(2, [100, 0, 2])
        first = step(bank=[100, 0, 2], events=[
                event("attempt_reserve", 5, h1, attempt=1),
                event("attempt_no_call", 5, h1, attempt=1)],
            calls=[changed(call("train_zealot", 31, 5, 1, 1),
                           attempt=1, sdk_returned=False, hold=h1)],
            after=[], attempt_after=[])
        first_actor = 31 if recovery else 32
        second_actor = 32 if recovery else 33
        parallel = step(2, 2, bank=[200, 0, 4], events=[
                event("attempt_reserve", 5, h2, attempt=2),
                event("attempt_reserve", 5, h3, attempt=3)],
            calls=[changed(call("train_zealot", first_actor, 5, 2, 1), attempt=2, hold=h2),
                   changed(call("train_zealot", second_actor, 5, 2, 2), attempt=3, hold=h3)],
            after=[], attempt_after=[{"task": 5, "attempt": 2, "hold": h2},
                                     {"task": 5, "attempt": 3, "hold": h3}])
        settled = step(3, 3, bank=[0, 0, 0], attempt_before=[
                {"task": 5, "attempt": 2, "hold": h2},
                {"task": 5, "attempt": 3, "hold": h3}],
            events=[event("attempt_reconcile", 5, h2, attempt=2, evidence_frame=3),
                    event("attempt_reconcile", 5, h3, attempt=3, evidence_frame=3)],
            calls=[], after=[], attempt_after=[])
        log.write_text("".join(lines(trace(first, parallel, settled,
                                             mode="military-no-call"))))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def fake_no_call_runtime(self, name, argv, root, out, timeout):
        return self.no_call_runtime(argv, root, out, True)

    def fake_no_call_without_recovery(self, name, argv, root, out, timeout):
        return self.no_call_runtime(argv, root, out, False)

    def fake_gateway_loss_runtime(self, name, argv, root, out, timeout):
        log = out / "native_run.log"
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
        mode = "military-loss" if argv[-1] == "--initial-military-loss" else "military-parallel"
        log.write_text("".join(lines(trace_v3(opening, ordered, isolated, mode=mode))))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def test_real_missing_tool_gate_never_launches(self):
        with patch("validate.shutil.which", return_value=None), \
             patch("experiment.trace_audit.audit_file") as audit:
            r = experiment.run_experiment(self.root, self.out, "fixture", "supply-defense")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertEqual(r["runtime"]["status"], "NOT_RUN")
        audit.assert_not_called()

    def test_pass_is_scoped_and_locked(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "supply-defense")
        self.assertEqual(r["overall"], "PASS")
        self.assertEqual(r["conformance"], "NOT_EVALUATED")
        self.assertIn("--locked", run.call_args.args[1])
        self.assertEqual(run.call_args.args[1][-2:], ["fixture", "--supply-defense"])

    def test_parallel_military_mode_runs_its_native_host(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_military_runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-parallel")
        self.assertEqual(r["overall"], "PASS")
        argv = run.call_args.args[1]
        self.assertIn("protoss-military", argv)
        self.assertEqual(argv[-2:], ["fixture", "--initial-military"])
        self.assertGreater(r["audit"]["parallel_attempt_calls"], 0)
        self.assertEqual(r["audit"]["max_concurrent_attempts"], 2)
        self.assertEqual(r["audit"]["parallel_attempt_reconciliations"], 2)
        self.assertEqual(r["audit"]["independent_parallel_reconciliations"], 1)
        self.assertEqual(r["audit"]["settled_parallel_pairs"], 1)

    def test_parallel_military_mode_blocks_without_independent_settlement(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_unsettled_military_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-parallel")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("settle independently", r["reason"])

    def test_parallel_military_mode_blocks_without_concurrent_attempts(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_serial_military_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-parallel")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("concurrent Zealot attempts", r["reason"])

    def test_parallel_military_mode_blocks_when_parallel_sdk_call_fails(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_failed_parallel_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-parallel")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertEqual(r["audit"]["parallel_attempt_calls"], 0)

    def test_no_call_mode_runs_fault_host_and_requires_gateway_recovery(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_no_call_runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-no-call")
        self.assertEqual(r["overall"], "PASS")
        self.assertEqual(run.call_args.args[1][-2:], ["fixture", "--initial-military-no-call"])
        self.assertEqual(r["audit"]["attempt_no_call_releases"], 1)
        self.assertEqual(r["audit"]["no_call_gateway_recoveries"], 1)
        self.assertEqual(r["audit"]["settled_parallel_pairs"], 1)

    def test_no_call_mode_blocks_when_failed_gateway_never_recovers(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_no_call_without_recovery):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-no-call")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("release and recover", r["reason"])

    def test_gateway_loss_evidence_is_reported_but_does_not_relax_parallel_gate(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_gateway_loss_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-parallel")
        self.assertEqual(r["audit"]["gateway_loss_quarantines"], 1)
        self.assertEqual(r["audit"]["gateway_loss_peer_reconciliations"], 1)
        self.assertEqual(r["audit"]["gateway_loss_holds_remaining"], 1)
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("settle independently", r["reason"])

    def test_loss_mode_requires_and_reports_observed_isolation(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_gateway_loss_runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-loss")
        self.assertEqual(run.call_args.args[1][-2:], ["fixture", "--initial-military-loss"])
        self.assertEqual(r["audit"]["lost_gateways_observed"], 1)
        self.assertEqual(r["audit"]["gateway_loss_quarantines"], 1)
        self.assertEqual(r["audit"]["gateway_loss_peer_reconciliations"], 1)
        self.assertEqual(r["audit"]["gateway_loss_holds_remaining"], 1)
        self.assertEqual(r["overall"], "PASS")

    def test_loss_mode_blocks_when_parallel_pair_settles_without_loss(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_military_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-loss")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("Gateway-loss quarantine", r["reason"])

    def test_v4_loss_gate_accepts_only_isolated_overlapping_peer(self):
        from test_trace_v4 import loss_trace
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(loss_trace())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-loss")
        self.assertEqual(r["overall"], "PASS")
        self.assertEqual(r["audit"]["v4_loss_peer_settlements"], 1)

    def test_combined_mode_requires_effects_for_both_parallel_actors(self):
        from test_trace_v4 import combined_trace
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(combined_trace())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-defense")
        self.assertEqual(r["overall"], "PASS")
        self.assertEqual(run.call_args.args[1][-2:], ["fixture", "--military-defense"])
        self.assertEqual(r["audit"]["parallel_pairs_with_combat_progress"], 1)

    def test_combined_mode_blocks_without_progress_for_both_actors(self):
        from test_trace_v4 import combined_trace
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            rows = combined_trace()
            rows[-2]["combat_effects"] = []
            log.write_text("".join(lines(rows)))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-defense")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertIn("Move/Attack progress", r["reason"])

    def raid_runtime(self, name, argv, root, out, timeout):
        from test_raid_evidence import raid_fixture
        log = out / "native_run.log"
        log.write_text("".join(lines(raid_fixture())))
        return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}

    def test_raid_gate_passes_complete_fixture(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.raid_runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-raid",
                                          objective=[25,10])
        self.assertEqual(r["overall"], "PASS", r)
        self.assertEqual(run.call_args.args[1][-4:], ["fixture","--military-raid","25","10"])
        self.assertEqual(r["audit"]["raid_full_progress"], 1)

    def test_raid_gate_blocks_objective_mismatch(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.raid_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-raid",
                                          objective=[26,10])
        self.assertEqual(r["overall"], "BLOCKED", r)

    def test_raid_gate_blocks_missing_return_progress(self):
        from test_raid_evidence import raid_fixture
        def runtime(name, argv, root, out, timeout):
            rows = raid_fixture()
            for i in (9,10):
                rows[i]["combat_effects"] = []
            log = out / "native_run.log"
            log.write_text("".join(lines(rows)))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-raid",
                                          objective=[25,10])
        self.assertEqual(r["audit"]["status"], "PASS")
        self.assertEqual(r["overall"], "BLOCKED")

    def test_raid_gate_requires_valid_objective(self):
        for objective in (None, [float("nan"),10], [0,10], [1], [1,2,3]):
            with self.assertRaises(ValueError):
                experiment.run_experiment(self.root, self.out, "fixture", "military-raid",
                                          objective=objective)
        self.assertFalse(self.out.exists())

    def test_recovery_gate_requires_observed_progress_and_complete_raid(self):
        from test_navigation_evidence import recovered_fixture
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(recovered_fixture())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime) as run:
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-raid-recovery",
                                          objective=[25,10])
        self.assertEqual(r["overall"], "PASS", r)
        self.assertEqual(r["audit"]["navigation_recovered"], 1)
        self.assertEqual(run.call_args.args[1][-4:], ["fixture","--military-raid-recovery","25","10"])

    def test_recovery_gate_blocks_a_mission_without_recovery(self):
        from test_navigation_evidence import normal_v6
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(normal_v6())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "military-raid-recovery",
                                          objective=[25,10])
        self.assertEqual(r["overall"], "BLOCKED", r)
        self.assertEqual(r["audit"]["status"], "PASS")
        self.assertEqual(r["audit"]["navigation_recovered"], 0)

    def test_graph_coordination_gate_passes_complete_synthetic_fixture(self):
        from test_graph_evidence import graph_fixture
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(graph_fixture())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime) as run:
            r=experiment.run_experiment(self.root,self.out,"fixture","military-raid-coordination",objective=[25,10])
        self.assertEqual(r["overall"],"PASS",r)
        self.assertGreaterEqual(r["audit"]["graph_coordination_progress_actors"],1)
        self.assertEqual(run.call_args.args[1][-4:],["fixture","--military-raid-coordination","25","10"])

    def test_graph_gate_blocks_complete_mission_without_coordination(self):
        from test_graph_evidence import uncoordinated_fixture
        def runtime(name, argv, root, out, timeout):
            log = out / "native_run.log"
            log.write_text("".join(lines(uncoordinated_fixture())))
            return {"status": "PASS", "log": log.name, "sha256": validate.digest(log)}
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=runtime):
            r=experiment.run_experiment(self.root,self.out,"fixture","military-raid-coordination",objective=[25,10])
        self.assertEqual(r["audit"]["status"],"PASS")
        self.assertEqual(r["audit"]["raid_completed"],1)
        self.assertEqual(r["audit"]["graph_coordination_progress_actors"],0)
        self.assertEqual(r["overall"],"BLOCKED")

    def test_mode_mismatch_blocks(self):
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=self.fake_runtime):
            r = experiment.run_experiment(self.root, self.out, "fixture", "initial-defense")
        self.assertEqual(r["overall"], "BLOCKED")

    def test_changed_lock_blocks_after_runtime(self):
        def changed(*args):
            r = self.fake_runtime(*args)
            self.lock.write_text("version = 4\n")
            return r
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=changed):
            r = experiment.run_experiment(self.root, self.out, "fixture", "supply-defense")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertFalse(r["native_lock_unchanged"])

    def test_process_failure_not_hidden_by_good_trace(self):
        def failed(*args):
            r = self.fake_runtime(*args)
            r["status"] = "FAIL"
            return r
        with patch("experiment.validate.run_validation", side_effect=self.preflight), \
             patch("experiment.validate.execute", side_effect=failed):
            r = experiment.run_experiment(self.root, self.out, "fixture", "supply-defense")
        self.assertEqual(r["overall"], "FAIL")

if __name__ == "__main__":
    unittest.main()
