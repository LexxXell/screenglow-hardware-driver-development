# Mandatory driver contract coverage matrix

Create the matrix before writing the driver. Copy `example/acceptance-dossier.json` into private working notes. Compare the selected checkout's actual API, scheduler, model, driver guide, and tests. Record its full commit, implementation revision, device model, firmware, platform and transport. A changed target revision reopens the relevant rows. Keep this file and raw traces available for handoff.

Each row names the selected-source symbol, requirement, fixture, independently expected observation, actual result, runnable test and evidence reference. Use the dossier requirement and evidence reference for symbols and tests. Keep real device identifiers private.

| Status key | Meaning |
| --- | --- |
| `implemented_verified` | Independent acceptance evidence confirms behavior |
| `implemented_unverified` | Implementation exists, but an applicable test or evidence level is pending |
| `unsupported_hardware` | Target hardware/transport cannot perform the operation, with independent justification |
| `missing_implementation` | Applicable implementation absent, including an API default that omits an available function |
| `blocked_insufficient_evidence` | Applicability, safety, observation or expected behavior is still unknown |

Defaults are not proof of absence. If hardware supports a feature but evidence or the current platform blocks verification, report blocked. Power On and Off are distinct even if one opcode implements both. One-way commands can be applicable without state readback.

| Matrix rows | What to specify |
| --- | --- |
| registration, discovery, identity, endpoint | Exact identity, aliases, config compatibility, candidate validity and scan bounds |
| connect, initialize, native_points, capabilities | Pre-write snapshot, confirmed count, owned lifecycle. If count readback is absent, independently verify configured physical count and order |
| encoding, frame_delivery, brightness | Wire fixture and semantic flags, transient mode, range, ordering, dim and black output |
| rate, backpressure, refresh, realtime | Evidence for every cap, offered rate, finite buffers, deadline targets, latest-only behavior and expiry |
| power_on, power_off, power_state | Opposite starting state for each, fresh independent observation and API outcome |
| health, errors, cancellation, reconnect | Lost-reply and stalled-operation fixtures, recovery and newest-frame convergence |
| ownership, release, shutdown, restoration, thread_setup | Alias contention, settled handles, permitted restoration and platform thread requirements |

Run `python3 example/acceptance_gate.py plan DOSSIER.json` before implementation. This permits pending rows. Run `verify DOSSIER.json` after gathering evidence. Pending applicable rows block complete acceptance. Use `--simulation` only for generic emulation and mutations. The verifier checks structure, status, evidence classification and measurements. Review the underlying artifacts for authenticity and applicability.

Each scenario supplies monotonic timestamps, frame sequence, offers, observed outcomes, layer, independent source and limits chosen before testing. Required cases are abrupt, alternating, burst, stationary, convergence, continuous and real-application stimulus. Produce actual application evidence even with a synthetic source. Optical comparisons require paired optical traces with equivalent settings and a justified p95 tolerance. A missed threshold or unverified required observation stays visible in the disposition.
