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

    def test_rc5_economy_and_difficulty_pairing(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"medium.log"
            b=pathlib.Path(d)/"harder.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc5")
            strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=MapSweep force=40 visible_force=0 air_pressure=0 dry_confirmed=0 productive_target=3 search_points=140 cohort_main=10 cohort_near=5 cohort_quorum=5 assembling=false\n"
            econ="SKYLYN_MATCH_ECON frame=192 income_known=true income_m=600 income_g=220 productive=2 mineral_slots=32 gas_slots=6 gas_assigned=5 gas_target=4 worker_target=39 production_ready=3 production_idle=1 gas_transfers=0 mineral_transfers=1 budget_m=20 budget_g=30 gas_buffer=400 mineral_remaining=Some(12000) gas_remaining=Some(4000) focus=Robotics investment=None enemy_air=0 enemy_armored_ground=4 enemy_light_ground=0 enemy_cloak_seen=0 unknown_order_sentinels=0\n"
            suffix="SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=0\n"
            a.write_text(header+strategy+econ+suffix)
            b.write_text(header.replace("difficulty=Medium","difficulty=Harder")+strategy+econ+suffix.replace("Victory","Defeat"))
            r=summarize([a,b])
            self.assertTrue(r["games"][0]["valid_standard_medium"])
            self.assertTrue(r["games"][1]["valid_standard_pvp"])
            self.assertFalse(r["games"][1]["valid_standard_medium"])
            self.assertIsNone(r["wins_per_all_submitted_runs"])
            self.assertEqual(len(r["by_difficulty_source"]),2)
            self.assertEqual(r["games"][1]["economy_peaks"]["income_m"],600)
            b.write_text(header+strategy+suffix)
            self.assertFalse(parse(b)["valid_standard_pvp"])
            b.write_text(header+strategy+econ+econ+suffix)
            self.assertFalse(parse(b)["valid_standard_pvp"])

    def test_rc5_unknown_income_not_zero_and_transfer_not_effect(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"test.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc5")
            strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=None force=0 visible_force=0 air_pressure=0 dry_confirmed=0 productive_target=1 search_points=0 cohort_main=0 cohort_near=0 cohort_quorum=0 assembling=false\n"
            econ="SKYLYN_MATCH_ECON frame=192 income_known=false income_m=0 income_g=0 productive=1 mineral_slots=16 gas_slots=0 gas_assigned=0 gas_target=0 worker_target=19 production_ready=1 production_idle=0 gas_transfers=0 mineral_transfers=0 budget_m=0 budget_g=0 gas_buffer=250 mineral_remaining=None gas_remaining=None focus=General investment=None enemy_air=0 enemy_armored_ground=0 enemy_light_ground=0 enemy_cloak_seen=0 unknown_order_sentinels=0\n"
            suffix="SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n"
            a.write_text(header+strategy+econ+"SKYLYN_MATCH_TRANSFER frame=200 to_gas=1 to_minerals=2\n"+suffix)
            r=parse(a)
            self.assertTrue(r["valid_standard_pvp"])
            self.assertNotIn("income_m",r["economy_peaks"])
            self.assertEqual(r["transfer_allocations"],{"to_gas":1,"to_minerals":2})

    def test_rc5_project_completion_is_not_nexus_ready(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"project.log"
            # Lifecycle evidence is parsed independently of complete-match status.
            log=HEADER+"SKYLYN_MATCH_EXPANSION frame=200 id=3 x=40 y=40 nexus=None state=VisibleCandidate\n"
            log+="SKYLYN_MATCH_EXPANSION frame=208 id=3 x=40 y=40 nexus=None state=AwaitingEvidence\n"
            log+="SKYLYN_MATCH_EXPANSION frame=216 id=3 x=40 y=40 nexus=Some(5) state=Observed\n"
            log+="SKYLYN_MATCH_EXPANSION frame=300 id=3 x=40 y=40 nexus=Some(5) state=Ready\n"
            a.write_text(log)
            self.assertEqual(parse(a)["expansion_projects"]["3"]["events"][-1]["state"],"Ready")
            a.write_text(log+"SKYLYN_MATCH_EXPANSION frame=400 id=3 x=40 y=40 nexus=Some(5) state=Staffed\n")
            self.assertEqual(parse(a)["expansion_projects"]["3"]["events"][-1]["state"],"Staffed")
            a.write_text(log+"SKYLYN_MATCH_EXPANSION frame=400 id=3 x=40 y=40 nexus=None state=Staffed\n")
            self.assertGreater(parse(a)["protocol_violations"],0)

    def test_rc6_composition_samples_pair_and_preserve_uncertainty(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc6.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc6").replace("difficulty=Medium","difficulty=Harder")
            strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=MapSweep force=40 visible_force=0 air_pressure=0 dry_confirmed=0 productive_target=3 search_points=140 cohort_main=10 cohort_near=5 cohort_quorum=5 assembling=false\n"
            econ="SKYLYN_MATCH_ECON frame=192 income_known=true income_m=600 income_g=220 productive=2 mineral_slots=32 gas_slots=6 gas_assigned=5 gas_target=4 worker_target=39 production_ready=3 production_idle=1 gas_transfers=0 mineral_transfers=1 budget_m=20 budget_g=30 gas_buffer=400 mineral_remaining=Some(12000) gas_remaining=Some(4000) focus=Robotics investment=None enemy_air=0 enemy_armored_ground=4 enemy_light_ground=0 enemy_cloak_seen=0 unknown_order_sentinels=0\n"
            composition="SKYLYN_MATCH_COMPOSITION frame=192 active=true current=4 stale=2 air_weight=100 ground_weight=390 coverage=Some(75) nominal_own=Some(200) nominal_enemy=Some(400) specialist=Some(Immortal) next=Some(Build(RoboticsFacility)) waiting=false route_m=400 route_g=200 duration=Some(1000) budget_m=500 budget_g=300 budget_supply=10 planned_supply=4 routes=5 ground_ready=4 air_ready=2 wave=Stalker:5:2:2:1:4,Zealot:3:2:2:0:2\n"
            suffix="SKYLYN_MATCH_END result=Defeat\nSKYLYN_MATCH_PROCESS exit_code=0\n"
            a.write_text(header+strategy+econ+composition+suffix)
            r=parse(a);self.assertTrue(r["valid_standard_pvp"]);self.assertFalse(r["valid_standard_medium"])
            self.assertEqual(r["coverage_min_current"],75)
            self.assertEqual(r["composition_gap_peaks"],{"Stalker":1,"Zealot":1})
            self.assertEqual(r["composition_target_peaks"]["Stalker"],5)
            a.write_text(header+strategy+econ+suffix)
            self.assertFalse(parse(a)["valid_standard_pvp"])
            a.write_text(header+strategy+econ+composition+composition+suffix)
            self.assertFalse(parse(a)["valid_standard_pvp"])
            for bad in [composition.replace("coverage=Some(75)","coverage=Some(101)"),
                        composition.replace("ground_weight=390","ground_weight=900"),
                        composition.replace("planned_supply=4","planned_supply=11"),
                        composition.replace("Stalker:5:2:2:1:4","Stalker:5:2:2:1:2")]:
                a.write_text(header+strategy+econ+bad+suffix)
                self.assertFalse(parse(a)["valid_standard_pvp"])

    def test_rc6_no_current_contact_has_no_coverage_even_with_memory(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc6.log"
            header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc6")
            strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=None force=0 visible_force=0 air_pressure=0 dry_confirmed=0 productive_target=1 search_points=0 cohort_main=0 cohort_near=0 cohort_quorum=0 assembling=false\n"
            econ="SKYLYN_MATCH_ECON frame=192 income_known=false income_m=0 income_g=0 productive=1 mineral_slots=16 gas_slots=0 gas_assigned=0 gas_target=0 worker_target=19 production_ready=1 production_idle=0 gas_transfers=0 mineral_transfers=0 budget_m=0 budget_g=0 gas_buffer=250 mineral_remaining=None gas_remaining=None focus=General investment=None enemy_air=0 enemy_armored_ground=0 enemy_light_ground=0 enemy_cloak_seen=0 unknown_order_sentinels=0\n"
            composition="SKYLYN_MATCH_COMPOSITION frame=192 active=false current=0 stale=2 air_weight=60 ground_weight=0 coverage=None nominal_own=None nominal_enemy=None specialist=None next=None waiting=false route_m=0 route_g=0 duration=None budget_m=0 budget_g=0 budget_supply=0 planned_supply=0 routes=0 ground_ready=0 air_ready=0 wave=\n"
            suffix="SKYLYN_MATCH_END result=Victory\nSKYLYN_MATCH_PROCESS exit_code=0\n"
            a.write_text(header+strategy+econ+composition+suffix)
            r=parse(a);self.assertTrue(r["valid_standard_pvp"]);self.assertIsNone(r["coverage_min_current"])
            a.write_text(header+strategy+econ+composition.replace("coverage=None","coverage=Some(100)")+suffix)
            self.assertFalse(parse(a)["valid_standard_pvp"])

    def _rc7_log(self):
        header=PROVENANCE+HEADER.replace("beta-1.0-candidate","beta-1.0-rc7").replace("difficulty=Medium","difficulty=Harder")
        strategy="SKYLYN_MATCH_STRATEGY frame=192 objective=MapSweep force=40 visible_force=15 air_pressure=0 dry_confirmed=0 productive_target=3 search_points=140 cohort_main=10 cohort_near=5 cohort_quorum=5 assembling=false\n"
        econ="SKYLYN_MATCH_ECON frame=192 income_known=true income_m=600 income_g=220 productive=2 mineral_slots=32 gas_slots=6 gas_assigned=5 gas_target=4 worker_target=39 production_ready=3 production_idle=1 gas_transfers=0 mineral_transfers=1 budget_m=20 budget_g=30 gas_buffer=400 mineral_remaining=Some(12000) gas_remaining=Some(4000) focus=Robotics investment=None enemy_air=0 enemy_armored_ground=4 enemy_light_ground=0 enemy_cloak_seen=0 unknown_order_sentinels=0\n"
        comp="SKYLYN_MATCH_COMPOSITION frame=192 active=true current=4 stale=2 air_weight=100 ground_weight=390 coverage=Some(75) nominal_own=Some(200) nominal_enemy=Some(400) specialist=None next=None waiting=false route_m=0 route_g=0 duration=Some(1000) budget_m=500 budget_g=300 budget_supply=10 planned_supply=4 routes=5 ground_ready=4 air_ready=2 wave=Stalker:5:2:2:1:4\n"
        facts="SKYLYN_MATCH_TACTICS frame=192 assessed=8 threatened=4 withdrawing=2 recovering=1 field_engaged=4 field_isolated=2 missing=4 missing_weight=8 workers_missing=3 bases_missing=0 ambiguous=1 combat_recovery=true economy_recovery=true shot_calls=20 maneuver_calls=10 skill_calls=4 focus_preferences=2 skill_conflicts=1\n"
        end="SKYLYN_MATCH_END result=Defeat shot_calls=22 maneuver_calls=11 skill_calls=4 focus_preferences=2 skill_conflicts=1\nSKYLYN_MATCH_PROCESS exit_code=0\n"
        return header+strategy+econ+comp,facts,end

    def test_rc7_tactics_pairs_with_full_match_and_final_counters(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc7.log"
            header,tactics,end=self._rc7_log()
            a.write_text(header+tactics+end)
            r=parse(a);self.assertTrue(r["valid_standard_pvp"]);self.assertFalse(r["valid_standard_medium"])
            self.assertEqual(r["tactical_final"]["shot_calls"],22)
            self.assertEqual(r["combat_recovery_samples"],1)
            self.assertEqual(r["economy_recovery_samples"],1)
            self.assertEqual(r["tactical_peaks"]["withdrawing"],2)
            for bad in ["",tactics+tactics,tactics.replace("frame=192","frame=193"),
                        tactics.replace("field_isolated=2","field_isolated=5"),
                        tactics.replace("combat_recovery=true","combat_recovery=false"),
                        tactics.replace("withdrawing=2","withdrawing=8")]:
                a.write_text(header+bad+end)
                self.assertFalse(parse(a)["valid_standard_pvp"])
            a.write_text(header+tactics+end.replace("shot_calls=22","shot_calls=19"))
            self.assertFalse(parse(a)["valid_standard_pvp"])

    def test_rc7_cumulative_tactical_counters_never_regress(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc7.log"
            header,tactics,end=self._rc7_log()
            paired="\n".join(line for line in header.splitlines() if "frame=192" in line)+"\n"
            paired=paired.replace("frame=192","frame=384")
            later=tactics.replace("frame=192","frame=384").replace("shot_calls=20","shot_calls=21")
            a.write_text(header+tactics+paired+later+end)
            self.assertTrue(parse(a)["valid_standard_pvp"])
            a.write_text(header+tactics+paired+later.replace("shot_calls=21","shot_calls=19")+end)
            self.assertFalse(parse(a)["valid_standard_pvp"])


    def _rc8_intel(self):
        return ("SKYLYN_MATCH_INTEL frame=192 terrain_tiles=65536 bases_current=2 bases_stale=1 base_credit=240 "
                "production_current=1 production_stale=2 tech_current=1 tech_stale=1 air_signal=100 robotics_signal=60 gateway_signal=20 templar_signal=30 cloak_signal=50 "
                "surveyed=3 surveyed_complete=2 enemy_growth=true expansion_active=true expansion_score=-12 expansion_route=Some(640) survey_age=Some(224) survey_complete=true survey_minerals=Some(8200) "
                "scout=RefreshProduction scout_air=true target_role=Other target_current=false approach=Ground approach_cost=Some(500) narrow=4 uphill=2 hold=true defensive_terrain=true secondary_quota=2\n")

    def test_rc8_intel_required_and_validated(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc8.log"
            header,tactics,end=self._rc7_log()
            header=header.replace("beta-1.0-rc7","beta-1.0-rc8")
            intel=self._rc8_intel()
            a.write_text(header+tactics+intel+end)
            r=parse(a)
            self.assertTrue(r["valid_standard_pvp"]);self.assertFalse(r["valid_standard_medium"])
            self.assertEqual(r["intel_peaks"]["base_credit"],240)
            self.assertEqual(r["intel_flags"]["hold"],1)
            self.assertEqual(r["scout_samples"]["RefreshProduction"],1)
            self.assertEqual(r["approach_samples"]["Ground"],1)
            for bad in ("",intel+intel,intel.replace("frame=192","frame=193"),
                        intel.replace("base_credit=240","base_credit=301"),
                        intel.replace("surveyed_complete=2","surveyed_complete=4"),
                        intel.replace("approach_cost=Some(500)","approach_cost=None"),
                        intel.replace("approach=Ground","approach=Disconnected"),
                        intel.replace("survey_minerals=Some(8200)","survey_minerals=None"),
                        intel.replace("narrow=4","narrow=22")):
                a.write_text(header+tactics+bad+end)
                self.assertFalse(parse(a)["valid_standard_pvp"],bad)

    def test_rc8_unknown_terrain_and_no_scout_are_valid(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc8.log"
            header,tactics,end=self._rc7_log()
            header=header.replace("beta-1.0-rc7","beta-1.0-rc8")
            intel=self._rc8_intel()
            for x,y in (("terrain_tiles=65536","terrain_tiles=0"),("approach=Ground","approach=Unknown"),
                        ("approach_cost=Some(500)","approach_cost=None"),("narrow=4","narrow=0"),
                        ("uphill=2","uphill=0"),("hold=true","hold=false"),("scout=RefreshProduction","scout=None"),
                        ("scout_air=true","scout_air=false")):
                intel=intel.replace(x,y)
            a.write_text(header+tactics+intel+end)
            self.assertTrue(parse(a)["valid_standard_pvp"])
            a.write_text(header+tactics+intel.replace("scout_air=false","scout_air=true")+end)
            self.assertFalse(parse(a)["valid_standard_pvp"])

    def _rc9_campaign(self):
        return ("SKYLYN_MATCH_CAMPAIGN frame=192 control_cells=240 home_ground=0 home_support=16 expansion_ground=0 scout_air_risk=8 "
                "target_ground=48 target_air=10 target_support=2 raid_ground=9 raid_air=20 local_threat=true emergency=false threatened_bases=1 posture=Reinforce "
                "detour=true direct_risk=400 selected_risk=200 searched=160 target_deferred=true deferred_targets=1 scout_deferred=true deferred_scouts=2 scout_age=64 "
                "defensive_fighters=4 ready_fighters=10 delegated_fighters=9 delegated_defense=4 delegated_main=3 delegated_raid=1 delegated_scout_fighters=0 delegated_other=1 scout_actors=1\n")

    def _rc9_log(self):
        header,tactical,end=self._rc7_log()
        return header.replace("beta-1.0-rc7","beta-1.0-rc9"),tactical,self._rc8_intel(),self._rc9_campaign(),end

    def test_rc9_campaign_requires_complete_valid_paired_evidence(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc9.log"
            header,tactical,intel,campaign,end=self._rc9_log()
            a.write_text(header+tactical+intel+campaign+end)
            r=parse(a);self.assertTrue(r["valid_standard_pvp"])
            self.assertEqual(r["campaign_flags"]["detour"],1)
            self.assertEqual(r["spend_posture_samples"]["Reinforce"],1)
            self.assertEqual(r["campaign_peaks"]["delegated_fighters"],9)
            for bad in ("",campaign+campaign,campaign.replace("frame=192","frame=193"),
                        campaign.replace("emergency=false","emergency=true"),
                        campaign.replace("threatened_bases=1","threatened_bases=2"),
                        campaign.replace("searched=160","searched=1801"),
                        campaign.replace("selected_risk=200","selected_risk=390"),
                        campaign.replace("delegated_main=3","delegated_main=5"),
                        campaign.replace("scout_age=64","scout_age=1793"),
                        campaign.replace("deferred_targets=1","deferred_targets=0")):
                a.write_text(header+tactical+intel+bad+end)
                self.assertFalse(parse(a)["valid_standard_pvp"],bad)

    def test_rc9_campaign_crosschecks_intel_and_groups_exact_map_build(self):
        with tempfile.TemporaryDirectory() as d:
            a=pathlib.Path(d)/"rc9.log";b=pathlib.Path(d)/"other.log"
            header,tactical,intel,campaign,end=self._rc9_log()
            a.write_text(header+tactical+intel.replace("hold=true","hold=false")+campaign+end)
            self.assertFalse(parse(a)["valid_standard_pvp"])
            a.write_text(header+tactical+intel+campaign+end)
            b.write_text(header.replace("Test Map","Other Map")+tactical+intel+campaign+end)
            r=summarize([a,b])
            self.assertEqual(len(r["by_map_build"]),2)
            self.assertEqual(sum(x["valid_completed"] for x in r["by_map_build"].values()),2)
