import pathlib
import tempfile
import unittest
from evaluate_match import parse,summarize

HEADER="""SKYLYN_MATCH_CONFIG version=beta-1.0-candidate race=Protoss opponent=Protoss difficulty=Medium map=Test Map
SKYLYN_MATCH_START version=beta-1.0-candidate scope=FullOwnedParticipant map=Test Map
SKYLYN_MATCH_FACT frame=192 workers=25 bases=2 minerals=100 gas=200 cap=50 free=0 army=20 phase=Pressure ready=Nexus:2,WarpGate:2,Carrier:1 upgrades=WarpGate pending=0 blocked=0 native_errors=0 callback_us=300
"""
PROVENANCE="SKYLYN_MATCH_PROVENANCE source_sha256="+"a"*64+" exe_sha256="+"b"*64+"\n"
class MatchEvaluationTests(unittest.TestCase):
    def test_complete_and_incomplete_all_denominator(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"a.log";b=pathlib.Path(d)/"b.log"
            a.write_text(HEADER+"SKYLYN_MATCH_END result=Victory unresolved=0\n")
            b.write_text(HEADER)
            r=summarize([a,b])
            self.assertEqual(r["wins_per_all_submitted_runs"],0.5)
            self.assertEqual(r["results"],{"Victory":1,"InvalidOrIncomplete":1})
            self.assertEqual(r["games"][0]["config"]["map"],"Test Map")
            self.assertEqual(r["games"][0]["supply_block_samples"],1)
    def test_calls_do_not_claim_skill_or_warp_effect(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"a.log"
            a.write_text(HEADER+"SKYLYN_MATCH_CALL frame=208 intent=Intent { action: Skill(Blink, None) } sdk_returned=true native_acceptance=UNCONFIRMED\nSKYLYN_MATCH_SKILL frame=320 actor=1 skill=Blink evidence=Unconfirmed\nSKYLYN_MATCH_TASK frame=320 id=1 job=Warp(Stalker) state=UnconfirmedTimeout\nSKYLYN_MATCH_END result=Defeat unresolved=0\n")
            r=parse(a)
            self.assertEqual(r["skill_calls"],{"Blink/true":1})
            self.assertEqual(r["observed_capabilities"]["skills_with_evidence"],[])
            self.assertFalse(r["observed_capabilities"]["warp_unit"])
            self.assertTrue(r["observed_capabilities"]["carrier"])
    def test_duplicate_end_is_invalid(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"a.log";a.write_text(HEADER+"SKYLYN_MATCH_END result=Victory\n"*2)
            self.assertFalse(parse(a)["valid_standard_medium"])
    def test_positive_evidence_and_wrong_version(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"a.log"
            a.write_text(HEADER.replace("beta-1.0-candidate","previous")+"SKYLYN_MATCH_TASK frame=320 id=1 job=Warp(Stalker) state=ObservedWorld\nSKYLYN_MATCH_SKILL frame=320 actor=1 skill=Blink evidence=StateChanged\nSKYLYN_MATCH_END result=Victory\n")
            r=parse(a)
            self.assertFalse(r["valid_standard_medium"])
            self.assertTrue(r["observed_capabilities"]["warp_unit"])
            self.assertEqual(r["observed_capabilities"]["skills_with_evidence"],["Blink"])

    def test_rc1_requires_successful_process_and_matching_version(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc1")
            a.write_text(header+"SKYLYN_MATCH_END result=Victory\n")
            self.assertFalse(parse(a)["valid_standard_medium"])
            a.write_text(header+"SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=1\n")
            self.assertFalse(parse(a)["valid_standard_medium"])
            a.write_text(header+"SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            self.assertTrue(parse(a)["valid_standard_medium"])
            self.assertEqual(summarize([a,a])["wins_per_all_submitted_runs"],0.5)

    def test_mixed_versions_are_not_one_win_rate(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"legacy.log";b=pathlib.Path(d)/"rc.log"
            a.write_text(HEADER+"SKYLYN_MATCH_END result=Victory\n")
            b.write_text(PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc1")+"SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            report=summarize([a,b])
            self.assertTrue(report["mixed_versions"])
            self.assertIsNone(report["wins_per_all_submitted_runs"])
            self.assertEqual(report["by_version"]["beta-1.0-rc1"]["wins"],0)

    def test_rc2_transient_and_passenger_facts_are_not_real_army_and_orders_not_effects(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc2.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc2").replace("callback_us=300","callback_us=300 temporary=HallucinatedPhoenix:2,NovaOrb:1,Shade:0 cargo=1")
            a.write_text(header+"SKYLYN_MATCH_SKILL frame=200 actor=2 skill=PrismLoad evidence=OrderObserved\n"
                "SKYLYN_MATCH_SKILL frame=240 actor=2 skill=PrismLoad evidence=Unconfirmed\n"
                "SKYLYN_MATCH_TASK frame=240 id=6 job=RearmCarrier state=ObservedOrder\n"
                "SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            r=parse(a)
            self.assertTrue(r["valid_standard_medium"])
            self.assertEqual(r["peaks_temporary"],{"HallucinatedPhoenix":2,"NovaOrb":1,"Shade":0})
            self.assertNotIn("HallucinatedPhoenix",r["peaks_ready"])
            self.assertTrue(r["observed_capabilities"]["cargo_seen"])
            self.assertFalse(r["observed_capabilities"]["prism_load_state"])
            self.assertTrue(r["observed_capabilities"]["carrier_rearm_order"])

    def test_rc2_confirmed_identity_and_recall_evidence_is_separate(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc2.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc2")
            a.write_text(header+"SKYLYN_MATCH_SKILL frame=200 actor=2 skill=PrismUnload evidence=StateChanged\n"
                "SKYLYN_MATCH_SKILL frame=240 actor=3 skill=MassRecall evidence=StateChanged\n"
                "SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            r=parse(a)
            self.assertTrue(r["observed_capabilities"]["prism_unload_state"])
            self.assertTrue(r["observed_capabilities"]["recall_state"])
            self.assertFalse(r["observed_capabilities"]["prism_load_state"])

    def test_rc3_queue_is_not_completion_and_timing_separate(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc3.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc3").replace("callback_us=300","callback_us=300 observation_us=50 strategy_us=25 offers_us=100 runtime_us=75 accepted=1 commitments=1")
            a.write_text(header+"SKYLYN_MATCH_COMMITMENT frame=193 id=1 job=Train(Probe) state=Open desired=3 observed=2 outstanding=2\n"
                "SKYLYN_MATCH_LINK frame=193 task=2 commitment=1\n"
                "SKYLYN_MATCH_ORDER frame=200 task=2 commitment=1 job=Train(Probe) progress=QueueObserved\n"
                "SKYLYN_MATCH_ORDER frame=240 task=2 commitment=1 job=Train(Probe) progress=OrderEndedUnconfirmed\n"
                "SKYLYN_MATCH_RELEASE frame=240 actor=1 task=5 reason=MacroClaim\n"
                "SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            r=parse(a)
            self.assertTrue(r["valid_standard_medium"])
            self.assertEqual(r["order_progress"],{"QueueObserved":1,"OrderEndedUnconfirmed":1})
            self.assertEqual(r["accepted_unresolved"],0)
            self.assertEqual(r["stage_us"]["offers_us"]["p95"],100)
            self.assertEqual(r["assignment_releases"],{"MacroClaim":1})

    def test_rc3_orphan_order_evidence_is_invalid(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc3.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc3")
            a.write_text(header+"SKYLYN_MATCH_ORDER frame=200 task=2 commitment=1 job=Train(Probe) progress=QueueObserved\n"
                "SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            self.assertFalse(parse(a)["valid_standard_medium"])

    def test_rc4_strategy_samples_distinguish_map_search_from_observed_enemy(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc4.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc4")
            strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=MapSweep force=40 visible_force=0 air_pressure=0 dry_confirmed=1 productive_target=3 search_points=140 cohort_main=10 cohort_near=3 cohort_quorum=5 assembling=true\n"
            a.write_text(header+strategy+"SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n")
            r=parse(a)
            self.assertTrue(r["valid_standard_medium"])
            self.assertEqual(r["objective_samples"],{"MapSweep":1})
            self.assertEqual(r["cohort_assembling_samples"],1)
            self.assertEqual(r["strategy_estimate_peaks"]["visible_force"],0)

    def test_rc4_rejects_inconsistent_or_missing_strategy_samples(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc4.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc4")
            suffix="SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=0\n"
            a.write_text(header+suffix)
            self.assertFalse(parse(a)["valid_standard_medium"])
            a.write_text(header+"SKYLYN_MATCH_STRATEGY frame=192 objective=MapSweep force=40 visible_force=0 air_pressure=0 dry_confirmed=1 productive_target=3 search_points=140 cohort_main=10 cohort_near=3 cohort_quorum=5 assembling=false\n"+suffix)
            self.assertFalse(parse(a)["valid_standard_medium"])
