#!/usr/bin/env python3
"""Fail-closed review of a ScreenGlow driver dossier. No hardware side effects in verify."""

import argparse
import json
import math
import re
from pathlib import Path
import subprocess
import sys

OPERATIONS = frozenset("""
registration discovery identity endpoint connect initialize native_points capabilities
encoding frame_delivery brightness rate backpressure refresh power_on power_off power_state
health errors cancellation reconnect ownership release shutdown restoration thread_setup realtime
""".split())
# A missing API default or missing protocol evidence cannot make these work optional.
REQUIRED = OPERATIONS - frozenset("""
discovery native_points refresh power_on power_off power_state restoration thread_setup
""".split())
STATUSES = {
    "implemented_verified", "implemented_unverified", "unsupported_hardware",
    "missing_implementation", "blocked_insufficient_evidence",
}
LAYERS = {"submission", "acknowledgment", "device_state", "optical"}
SCENARIOS = {"abrupt", "alternating", "burst", "stationary", "convergence", "continuous", "application"}
INDEPENDENT = {"protocol", "device", "wire", "system", "camera", "observer", "emulator"}
NO_EMULATOR = {"native_points", "encoding", "frame_delivery", "brightness", "backpressure", "refresh",
               "realtime", "power_on", "power_off", "power_state", "connect", "initialize", "health",
               "cancellation", "reconnect", "ownership", "release", "shutdown", "restoration"}
LIMITS = {
    "offered_hz", "min_continuous_hz", "max_p95_ms", "max_worst_ms", "max_convergence_ms",
    "max_stall_ms", "max_missed_fraction", "max_frame_age_ms", "max_jitter_ms",
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(value):
    return type(value) in (float, int) and math.isfinite(value)


def integer(value):
    return type(value) is int


def text(value):
    return isinstance(value, str) and bool(value.strip())


def independent(item, simulation, allowed=INDEPENDENT):
    kinds = allowed if simulation else allowed - {"emulator"}
    return item.get("kind") in kinds and text(item.get("ref")) and text(item.get("observation"))


def plan(data):
    scope = data["scope"]
    require(all(text(scope.get(k)) for k in ("revision", "driver", "model", "firmware", "platform", "transport")),
            "scope must identify the target revision, driver, model, firmware, platform and transport")
    require(re.fullmatch(r"[a-f0-9]{40}", scope["revision"]) is not None, "pin the exact target Git revision")
    rows = data["operations"]
    require(isinstance(rows, dict) and set(rows) == OPERATIONS, "every contract operation needs exactly one row")
    for name, row in rows.items():
        require(row.get("status") in STATUSES and text(row.get("requirement")), f"incomplete row: {name}")
    expected = data["expected"]
    require(isinstance(expected["realtime_semantics"], list) and expected["realtime_semantics"]
            and all(text(x) for x in expected["realtime_semantics"])
            and len(set(expected["realtime_semantics"])) == len(expected["realtime_semantics"]),
            "name unique independently specified wire and real-time semantics")
    count = expected["reported_points"]
    configured = expected["frame_points"]
    require(integer(configured) and configured > 0, "configured frame size must be independently specified")
    require(count is None or integer(count) and count > 0 and count == configured,
            "reported point count and native test frame size must agree")
    rate = expected["rate_cap"]
    require(rate is None or integer(rate) and rate > 0, "rate cap must be null or a positive integer")
    for direction in ("power_on", "power_off"):
        require(expected[direction] in {"reported", "observed", "unsupported"}, f"missing power expectation: {direction}")
    limits = data["limits"]
    require(set(limits) >= LIMITS and all(number(limits[k]) and limits[k] > 0 for k in LIMITS - {"max_missed_fraction"})
            and number(limits["max_missed_fraction"]) and 0 <= limits["max_missed_fraction"] < 1
            and limits["min_continuous_hz"] <= limits["offered_hz"]
            and integer(limits["offered_hz"])
            and (rate is None or limits["min_continuous_hz"] <= rate),
            "missing or contradictory performance targets")
    require(limits["layer"] in LAYERS and text(limits["basis"]), "measurement layer and device-specific target basis required")
    require(not data.get("claim_optical_equivalence") or limits["layer"] == "optical",
            "optical equivalence requires paired optical measurements")
    return rows, expected, limits


def evidence_gate(data, rows, expected, simulation):
    for name, row in rows.items():
        status = row["status"]
        require(status in {"implemented_verified", "unsupported_hardware"}, f"{name}: {status} blocks acceptance")
        require(status != "unsupported_hardware" or name not in REQUIRED, f"{name}: required operation cannot be waived")
        proof = row.get("evidence", [])
        require(proof and all(independent(p, simulation) for p in proof), f"{name}: independent evidence required")
        if status == "unsupported_hardware":
            require(text(row.get("reason")), f"{name}: justify hardware limitation")
        elif name in NO_EMULATOR and not simulation:
            require(any(p["kind"] in {"device", "wire", "system", "camera", "observer"} for p in proof),
                    f"{name}: reference alone cannot verify an implementation")
    measured = data["measured"]
    require("points" in measured and measured["points"] == expected["reported_points"], "native point count differs")
    require("rate_cap" in measured and measured["rate_cap"] == expected["rate_cap"], "unjustified driver rate cap")
    if expected["rate_cap"] is not None:
        require(text(expected.get("rate_basis")) and any(
            p["kind"] in {"device", "wire", "protocol", "emulator"} for p in rows["rate"]["evidence"]),
            "device-specific cap evidence required")
    require((expected["reported_points"] is None) == (rows["native_points"]["status"] == "unsupported_hardware"),
            "unknown native count needs a justified no-readback row")
    for name, level in (("power_on", True), ("power_off", False)):
        supported = expected[name] != "unsupported"
        require(supported == (rows[name]["status"] == "implemented_verified"), f"{name}: matrix and hardware disagree")
        if supported:
            sample = measured[name]
            require(sample.get("initial") is (not level)
                    and sample.get("after") is level and sample.get("fresh") is True
                    and independent(sample, simulation, {"device", "camera", "observer", "emulator"}),
                    f"{name}: fresh observed opposite-to-requested transition required")
            if expected[name] == "reported":
                require(sample.get("kind") in {"device", "emulator"} and sample.get("confirmation") is level,
                        f"{name}: false or missing driver confirmation")
            else:
                require("confirmation" in sample and sample["confirmation"] is None,
                        f"{name}: unreportable state must not be asserted by driver")
    semantics = measured["realtime_semantics"]
    require(set(semantics) == set(expected["realtime_semantics"]), "omitted real-time protocol semantics")
    require(all(v.get("observed") is True and independent(v, simulation, {"wire", "device", "camera", "emulator"})
                for v in semantics.values()), "unverified real-time protocol semantics")
    release = measured["release"]
    require(release.get("confirmed") is True and independent(release, simulation, {"system", "device", "wire", "emulator"}),
            "release needs independent confirmation after settlement")


def quantile(values, fraction):
    return sorted(values)[math.ceil(len(values) * fraction) - 1]


def trace_gate(trace, limits, simulation):
    traces = {t["case"]: t for t in trace}
    require(len(trace) == len(traces) and set(traces) == SCENARIOS, "all seven distinct scenarios are mandatory")
    summary = {}
    for case, sample in traces.items():
        require(sample["layer"] == limits["layer"] and independent(sample["source"], simulation,
                {"wire", "device", "camera", "observer", "emulator"}), f"{case}: measurement layer or oracle missing")
        require(sample["source"]["kind"] in {
            "submission": {"wire", "emulator"}, "acknowledgment": {"wire", "device", "emulator"},
            "device_state": {"device", "emulator"}, "optical": {"camera", "observer", "emulator"},
        }[sample["layer"]], f"{case}: observer cannot establish measurement layer")
        offered = sample["offered"]
        seen = sample["seen"]
        require(len(offered) >= (20 if case == "continuous" else 3), f"{case}: too few offers")
        require(all(integer(x["seq"]) and number(x["ms"]) and x["ms"] >= 0 for x in offered + seen),
                f"{case}: invalid frame identifier or timestamp")
        expected = {x["seq"]: x["ms"] for x in offered}
        require(len(expected) == len(offered) and list(expected) == sorted(expected)
                and list(expected.values()) == sorted(expected.values()), f"{case}: invalid offer trace")
        require(seen and all(x["seq"] in expected and x["ms"] >= expected[x["seq"]] for x in seen),
                f"{case}: false or missing frame observation")
        require(all(a["seq"] <= b["seq"] and a["ms"] <= b["ms"] for a, b in zip(seen, seen[1:])),
                f"{case}: stale frame or unordered observation")
        first = {}
        for x in seen:
            first.setdefault(x["seq"], x["ms"])
        lags = [t - expected[seq] for seq, t in first.items()]
        require(max(lags) <= min(limits["max_worst_ms"], limits["max_frame_age_ms"]),
                f"{case}: unacceptable worst latency or frame age")
        require(quantile(lags, .95) <= limits["max_p95_ms"], f"{case}: unacceptable p95 latency")
        require(not (limits.get("max_p99_ms") is not None and
                     (len(lags) < 100 or quantile(lags, .99) > limits["max_p99_ms"])),
                f"{case}: p99 target missed or too few observations")
        final = offered[-1]["seq"]
        require(final in first and first[final] - expected[final] <= limits["max_convergence_ms"],
                f"{case}: newest picture did not converge")
        missed = 1 - len(first) / len(offered)
        require(missed <= limits["max_missed_fraction"], f"{case}: too many missed transitions")
        begin, end = offered[0]["ms"], offered[-1]["ms"]
        delivered = sum(t <= end for t in first.values())
        rate = delivered * 1000 / (end - begin) if end > begin else 0
        actual_offered = (len(offered) - 1) * 1000 / (end - begin) if end > begin else 0
        active = [begin, *(t for t in first.values() if t <= end), end]
        stall = max(b - a for a, b in zip(active, active[1:]))
        jitter = max(lags) - min(lags)
        require(jitter <= limits["max_jitter_ms"], f"{case}: unacceptable latency spread")
        if case in {"continuous", "alternating", "burst", "application"}:
            require(stall <= limits["max_stall_ms"], f"{case}: unacceptable delivery stall")
        if case == "continuous":
            require(actual_offered >= limits["offered_hz"] * .95 and rate >= limits["min_continuous_hz"],
                    "continuous: insufficient offered or effective delivery rate")
        if case == "stationary":
            require(number(sample.get("observed_until_ms")) and sample["observed_until_ms"] - end >= limits["max_stall_ms"],
                    "stationary: observation ended too soon")
        summary[case] = dict(samples=len(lags), offered_hz=actual_offered, delivery_hz=rate, missed=missed,
                             median_ms=quantile(lags,.5), p95_ms=quantile(lags,.95),
                             p99_ms=quantile(lags,.99) if len(lags)>=100 else None, worst_ms=max(lags),
                             jitter_range_ms=jitter, stall_ms=stall, convergence_ms=first[final]-expected[final])
    return summary


def verify(data, simulation=False):
    rows, expected, limits = plan(data)
    evidence_gate(data, rows, expected, simulation)
    require(simulation or limits["layer"] in {"device_state", "optical"},
            "host submission or acknowledgment alone cannot pass native real-time acceptance")
    summary = trace_gate(data["trace"], limits, simulation)
    if data.get("claim_optical_equivalence"):
        baseline = data["baseline"]
        require(text(baseline["revision"]) and baseline["revision"] != data["scope"]["revision"]
                and text(baseline["equivalent_conditions"]), "paired baseline provenance required")
        reference = trace_gate(baseline["trace"], limits, simulation)
        tolerance = data.get("optical_p95_tolerance_ms")
        require(number(tolerance) and tolerance >= 0
                and all(v["p95_ms"] <= reference[k]["p95_ms"] + tolerance for k, v in summary.items()),
                "paired optical p95 exceeded the specified tolerance")
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["plan", "verify", "probe"])
    parser.add_argument("dossier", type=Path)
    parser.add_argument("--simulation", action="store_true")
    parser.add_argument("--binary", type=Path, help="built Rust acceptance binary for probe")
    parser.add_argument("--value", help="private device identity for probe")
    args = parser.parse_args()
    try:
        data = json.loads(args.dossier.read_text(encoding="utf-8"))
        _, expected, limits = plan(data)
        if args.action == "verify":
            print(json.dumps(verify(data, args.simulation), indent=2))
            print("PASS (simulation only)" if args.simulation else "PASS (review the referenced native evidence)")
        elif args.action == "probe":
            require(args.binary is not None and args.value, "probe needs --binary and --value")
            scope = data["scope"]
            print("Scheduler diagnostic only. Complete acceptance requires verify.", flush=True)
            return subprocess.call([str(args.binary.resolve()), "alone", scope["driver"], scope["transport"],
                                    args.value, str(expected["frame_points"]),
                                    str(expected["reported_points"] or 0), str(limits["offered_hz"]),
                                    expected["power_off"], expected["power_on"]])
        else:
            print("Plan structurally valid. Verification evidence may still be pending.")
        return 0
    except (ValueError, KeyError, TypeError, AttributeError, OSError) as error:
        print(f"BLOCKED: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
