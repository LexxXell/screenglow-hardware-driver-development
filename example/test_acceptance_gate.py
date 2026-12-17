"""Mutation tests for the generic dossier. No devices, external calls or clocks."""

import copy
import json
from pathlib import Path
import unittest

from acceptance_gate import verify

FIXTURE = Path(__file__).with_name("acceptance-dossier.json")


class GateTests(unittest.TestCase):
    def setUp(self):
        self.data = json.loads(FIXTURE.read_text())

    def blocked(self, edit, diagnostic):
        case = copy.deepcopy(self.data)
        edit(case)
        with self.assertRaisesRegex(ValueError, diagnostic):
            verify(case, simulation=True)

    def test_control_and_native_boundary(self):
        self.assertEqual(len(verify(self.data, simulation=True)), 7)
        with self.assertRaisesRegex(ValueError, "independent evidence"):
            verify(self.data)

    def test_missing_operation(self):
        self.blocked(lambda d: d["operations"].pop("initialize"), "every contract operation")
        self.blocked(lambda d: d["operations"]["connect"].update(status="missing_implementation"), "connect")

    def test_missing_each_power_direction_and_false_confirmation(self):
        for direction in ("power_on", "power_off"):
            with self.subTest(direction=direction):
                self.blocked(lambda d: d["operations"][direction].update(status="missing_implementation"), direction)
                self.blocked(lambda d: d["measured"][direction].update(fresh=False), "fresh observed")
                self.blocked(lambda d: d["measured"][direction].update(confirmation=None), "false or missing")

    def test_unjustified_unsupported_claim(self):
        self.blocked(lambda d: d["operations"]["power_off"].update(status="unsupported_hardware"),
                     "justify hardware limitation")

    def test_circular_count_and_unjustified_rate(self):
        self.blocked(lambda d: d["measured"].update(points=20), "point count")
        self.blocked(lambda d: d["measured"].update(rate_cap=12), "rate cap")
        self.blocked(lambda d: d["operations"]["native_points"].update(evidence=[
            dict(kind="driver", ref="capabilities", observation="reports 18")]), "independent")

    def test_slow_stream_inside_an_independent_rate_target(self):
        def mutate(data):
            trace = next(row for row in data["trace"] if row["case"] == "continuous")
            # Leave every observed latency and the final picture correct. A
            # 20% miss allowance still cannot waive the 19 Hz rate target.
            trace["seen"] = [row for row in trace["seen"] if row["seq"] not in (4, 9, 14, 19)]
            data["limits"]["max_missed_fraction"] = .2
            data["limits"]["max_stall_ms"] = 110
        self.blocked(mutate, "effective delivery rate")

    def test_omitted_preview(self):
        self.blocked(lambda d: d["measured"]["realtime_semantics"].pop("transient_picture"), "omitted real-time")

    def test_stale_delivery(self):
        def mutate(data):
            seen = data["trace"][0]["seen"]
            seen[-1].update(seq=seen[0]["seq"])
        self.blocked(mutate, "stale frame")

    def test_excessive_synchronization_despite_good_observation_count(self):
        def mutate(data):
            # All frames still appear, but each is delayed uniformly. The old
            # first/last-quarter growth check accepted a flat delay.
            seen = data["trace"][0]["seen"]
            for row in seen:
                row["ms"] += 250
        self.blocked(mutate, "worst latency")

    def test_average_hides_a_latency_spike(self):
        def mutate(data):
            # Preserve the count and the delivery times within the run interval
            # except for a single endpoint stall.
            data["trace"][0]["seen"][-1]["ms"] += 500
        self.blocked(mutate, "worst latency")

    def test_unconfirmed_release(self):
        self.blocked(lambda d: d["measured"]["release"].update(confirmed=False), "release needs independent")

    def test_optical_claim_from_host_counters(self):
        self.blocked(lambda d: d.update(claim_optical_equivalence=True), "optical equivalence")


if __name__ == "__main__":
    unittest.main()
