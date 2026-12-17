# The contract

Source: `crates/screenglow-devices/src/api.rs` and `scheduler` at revision `70f0e47`. The guide of the project,
`docs/HARDWARE_DRIVER_DEVELOPMENT.md`, has further details and a smaller example.

Marks in this package: **G** guaranteed by the contract and covered by its tests, **O** observed, **L** limitation of the implementation, **E** experimental.

## Who does what

```text
engine → scheduler ─┬─ thread of driver A: DeviceDriver ─ DeviceConnection → light
                    ├─ thread of driver B
                    └─ coordinator of searches
```

| The scheduler | Your driver |
| --- | --- |
| one task per light; starts, cancels, stops it | finds lights, opens and closes connections |
| exclusive use of each `Endpoint`, across drivers | names the hardware behind an identity |
| keeps only the newest frame | encodes one frame and sends it now |
| rate, refresh, pauses between attempts | reports limits, and why something failed |
| wishes about power, their age and their order | one command, and what the light reported |
| state shown to the user | knowing whether the light is free |

You implement two traits. `DeviceDriver`: `info`, `endpoint`, `connect`, `release`, and optionally `discover` and `enter_thread`. `DeviceConnection`: `capabilities`,
`health`, `send_frame`, `close`, and optionally `power`, `initialize` and `set_power`.

## Registration

1. `pub mod <driver>;` in `src/lib.rs`
2. one `registry.register(…)` in `builtin_drivers` in `src/registry.rs`

The identifier consists of `a-z`, `0-9` and `-`. It is stored in every configuration, so it can never be renamed. A light is
stored as `{"transport": "<driver>/<transport>", "value": "<identity>"}`. There is no default driver and no guessing (G). Drivers are part of the
build; they cannot be loaded at run time (L).

## Identity and endpoint

- `value` is the name in a file. Choose what stays: a serial number is better than a network address.
- `endpoint` turns it into the hardware itself. **All spellings must give equal endpoints**, because the scheduler compares nothing else. It is a
  pure function: no I/O, no name lookup, always the same answer.
- Drivers for one transport share a namespace: `Endpoint::bluetooth(address)` for Bluetooth, `"udp"` or `"tcp"` with a printed socket address, `"usb"` or
  `"serial"` with a stable number or path. A namespace of your own is right if only your protocol can name the hardware.
- `Configuration` from `endpoint` is final until the user changes the entry. An absent light is not a configuration error.
- One light reachable by two names in different namespaces is two lights for ScreenGlow (L).

## Life of a connection

`endpoint` → `connect` → `initialize` → `capabilities` / `send_frame` / `set_power` … → `close`. After a failed, cancelled or panicked step: `release`.

- Call `found` in `connect` when the light was located. It only changes the displayed state.
- `connect` and `initialize` must not change what the light shows, and never switch it on.
- **Cancelling means dropping your future** at its last `await` (G). It stops no thread, no system service and no packet on its way.
- `health` reports a lost connection, and also the loss of your ability to notice one. The scheduler then closes and connects again. Never
  reconnect yourself.

## Points and frames

- `points` is what the hardware *reported*, or `None`. A count from a search shapes the first layout only. The confirmed count decides the length
  of frames, also when it changes later (G). More than 256 points cannot be one light (L).
- `send_frame` gets one RGB color per point in the order of the hardware. Rotation and layout are already applied.
- A frame of the previous length may still arrive after a change. Answer `Rejected`; an error would cost the connection.

| Answer | Meaning | Next offer (G) |
| --- | --- | --- |
| `Sent { transfer }` | handed to the light | a new frame, after the rate limit |
| `Unchanged` | the light already shows it, nothing sent | a new frame, at once |
| `Deferred` | not ready, nothing sent | the *newest* frame after 2 ms, doubling up to 250 ms |
| `Rejected(reason)` | this light cannot show this frame | a different frame |
| `Err` | communication failed | the newest frame on the next connection |

- `Deferred` is the only form of backpressure. Never queue: a queue makes the light lag behind forever.
- `max_rate` only lowers the rate of the user. `refresh_interval` is for lights that return to their own program; such a driver must not answer `Unchanged`.
- A known full buffer with no accepted frame can return `Deferred`. A partial or ambiguous transfer must follow the transport failure rule.

## Power

The wish of the user lasts; a command does not. A request starts within 8 seconds or never, and one command may take 10 seconds (G).

| `PowerControl` | Use it if | After an uncertain outcome |
| --- | --- | --- |
| `None` | there is no command | reported as unsupported |
| `Absolute` | the command names a state | repeated on the next connection while the request is valid |
| `NotRepeatable` | repeating could undo it | never repeated; unconfirmed unless the light reports the state |

- `set_power` returns the state the light **reported afterwards**, or `None` if it cannot tell. Never the requested state.
- An error means "I do not know what happened". Keep it for exactly that.
- `power` is the last reported state. Read it while connecting: it settles commands whose answer was lost.
- The scheduler suppresses frames while an Off wish is latched. Across app restarts it depends on loading and applying saved state. A remembered "off" holds frames back and sends no command.

The interface adds its own automatic power at start and exit on top of this. It uses the same requests and needs nothing from a driver.

## Errors and pauses

| Error | Say it when | Effect |
| --- | --- | --- |
| `Unavailable` | it is not there now, or somebody else uses it | waits and tries again |
| `Connect`, `Communication`, `Lost` | something went wrong that may go right | tries again |
| `Unsupported` | the function does not exist | final from `connect`; on an open connection only an answer |
| `Configuration` | this entry can never work | final until it is changed |
| `Permanent` | this light can never work | final |

Pauses grow from 0.6 to 5 seconds and start over only after a session of at least 3 seconds (G). Immediate repeats of one question inside the protocol are yours;
everything longer is not. Choose the text for a user, it is shown.

## Threads

Each driver has one thread with its own single-threaded Tokio runtime (G). Everything you write runs there, except the constructor and `info`.

- Blocking the thread stops all lights of *your* driver, including their release. Others continue (G).
- `spawn_blocking` keeps your thread free, at most 16 calls per driver (G). It makes a call neither cancellable nor limited. Use only calls with a time limit of their own, and
  let `release` fail while one can still touch the light.
- `enter_thread` prepares the thread for interfaces bound to a thread. Its guard is dropped last.
- All drivers share one process (L): a crash, an abort, exhausted memory or a lock inside a shared library affects everybody.
- A panic ends the task of one light; `release` follows on the same driver object (G). Keep the state of the driver usable: no poisoned lock, no half-finished change.

## Time limits

| What | Limit |
| --- | --- |
| one `close` or `release` | 30 s, then the light counts as not released |
| search of one driver | asked for 6 s, dropped after 10 s |
| stopping: all releases of a driver / its blocking calls / its thread | 30 s / 5 s / 5 s |
| `Scheduler::close` | returns after at most 40 s and names what was not released |

These are limits of *waiting*. None of them proves anything about the light.

## Mandatory operation specification

Read the exact selected target before implementing. The authoritative reference is [api.rs at 70f0e477](https://github.com/Patternity/ScreenGlow/blob/70f0e477301384ae47a6e0486ee345db7d4f0ddf/crates/screenglow-devices/src/api.rs) with the [scheduler](https://github.com/Patternity/ScreenGlow/tree/70f0e477301384ae47a6e0486ee345db7d4f0ddf/crates/screenglow-devices/src/scheduler), [registry](https://github.com/Patternity/ScreenGlow/blob/70f0e477301384ae47a6e0486ee345db7d4f0ddf/crates/screenglow-devices/src/registry.rs), and [contract tests](https://github.com/Patternity/ScreenGlow/tree/70f0e477301384ae47a6e0486ee345db7d4f0ddf/crates/screenglow-devices/tests). Its hardware reference implementations are examples of contract use, not portable protocol specifications. Inspect those only within the operator's and selected target's access rules. These engineering acceptance requirements add no API methods or scheduler guarantees.

`DeviceDriver` is `Debug + Send + Sync`; `DeviceConnection` is `Debug + Send`. A `BoxFuture` is pinned, boxed and Send with its stated lifetime. A connection has one scheduler task. Defaults below still need implementation where applicable. Apply the [coverage matrix](COVERAGE.md) before coding.

| Symbol | Preconditions, behavior, results and postconditions | Mandatory acceptance or invalid case |
| --- | --- | --- |
| `DeviceDriver::info` required, `DriverInfo` | At registration return stable config ID, UI name, hardware description and optional discovery hint. No hardware I/O or blocking during startup. | Exact registry dispatch and config round trip; duplicate or invalid ID rejected. |
| `DeviceDriver::endpoint` required, `Endpoint::{new, bluetooth, private}` | Pure validation and canonical identity. No DNS, I/O or blocked locks. Equal endpoints for aliases. `new` does no normalization, `bluetooth` validates and uppercases six octets, `private` is driver-scoped. Failure is final for the configured record. | Two aliases and two drivers contend for the same endpoint; a valid absent device still resolves. Do not mark shared endpoints private. |
| `DeviceDriver::discover` defaults to None, `DeviceCandidate` | Optional future returns candidates or error. None means manual-only. Candidate includes valid device ID, name, optional preliminary point count and signal in dBm. Deduplicate observations of the same identity. Default asks for ~6 s, times out after 10 s and cancels. Search overlaps connection and streaming, not other searches. | Validate duplicates/foreign samples, known identities while rescanning, timeout cleanup, active output during discovery, manual-only route. |
| `DeviceDriver::enter_thread` defaults to None | Brief lane-local setup. Return optional platform guard; it is dropped on the same thread after driver and connections. | Affinity and destructor ordering when required; dropping one device must not affect another. |
| `DeviceDriver::connect` required | Runs after endpoint acceptance/reservation. Call found when located. Open without powering on or changing output. Return a connection or typed error; record all external acquisition work for release after failure/cancellation. | Absent/busy/permanent cases, cancel before and after ownership, late success, no startup write. |
| `DeviceConnection::initialize` defaults to Ok | Before frames, read required capabilities and original state without changing light/power. Errors close and follow target retry policy; Unsupported is a nonfatal answer where accepted. | Observe output before/after, cap/readback failure and cancellation. A startup flash fails. |
| `DeviceConnection::capabilities` required, `DeviceCapabilities` | Cheap snapshot with no I/O. Points are confirmed native points or unknown; an unknown count is not one. Confirmed changes rebuild layout. Enforce target layout limits. max_rate only lowers configured rate; None adds no ceiling. refresh_interval is only for expiry-driven hardware. power_control declares command semantics. Default points/rate/refresh unknown or absent and power None. | Independently verify count/order. Test fixed layout with unknown count, changes up/down, limits, rate basis and refresh. No hot getter polling. |
| `DeviceConnection::power` defaults to None | Return last reported bool or unknown, without I/O. A request, ACK, black RGB and remembered preference are not reports. Scheduler uses state to settle lost confirmations and keep an explicitly off light off. | Independent changed state, stale/lost reply, absence of reporting. |
| `DeviceConnection::health` required, `ConnectionHealth::{channel,is_connected,lost}`, conversion from watch receiver, `HealthSignal::lost` | Watch current session. False or dropped sender reports loss. Keep signal alive for valid sessions including connectionless modes with no unsolicited loss. Getter does no I/O. Scheduler closes/retries. | Unplug/drop and lost monitor; connectionless session does not accidentally end immediately. |
| `DeviceConnection::send_frame` required, `FrameOutcome` | One RGB8 per point in native order. Validate actual length at dispatch; empty/incompatible frame is rejected without transport side effects. Submit newest with no historical queue. Sent measures host transfer; Unchanged sends nothing and starts no rate delay; Deferred sends no frame and asks scheduler to retry newest; Rejected keeps connection and suppresses the same last refusal until frame/capabilities change or a power attempt intervenes. Unsupported acts as rejection; communication errors close/retry by policy. | Wire bytes, native order, brightness, length changes, duplicates, expiry, full buffer, blocked call, newest convergence and stalled peer. Dropping the wait cannot authorize later stale submission. |
| `DeviceConnection::set_power` defaults to Unsupported, `PowerControl::{None,Absolute,NotRepeatable}` | Set requested state if supported. Some(actual) only from fresh report; even a known opposite state must remain truthful. None for unconfirmed outcome. Toggle only after immediate state read; inability to read means Unsupported. Absolute is retryable within scheduler authority, nonrepeatable is never retried blindly. Default admission ~8 s, command budget ~10 s. | Independently verify On and Off from opposites, stale/wrong reply, lost request vs lost response, cancellation and supersession. An ACK is not state. |
| `DeviceConnection::close` required | Consume session and release without changing the displayed lighting merely to simulate release. Restore intentionally touched settings where authorized and possible, keeping absolute power semantics. Ok confirms release, not attempted close. On error or timeout scheduler keeps reservation and calls release. | Actual handle or remote session ended; cancellation, failure, unconfirmed cleanup and no takeover before release. |
| `DeviceDriver::release` required | Called after failed/cancelled open, failed/timed-out close, or recovery. Verify all recorded work including remote operations and after-drop work. Ok only when no owned work can still use the endpoint. Unknown is error. Confirmation polls back off separately; no early reuse. | Cancel at every acquisition boundary, late successful connect, panic, blocked close and restart. Missing notification or local timeout alone must fail. |

### Scheduler test traceability

- `scheduler::Scheduler::{start,start_with,close}`, `SchedulerLimits`: use `driver_isolation::all_faulty_drivers_share_one_deadline`, `blocking_calls_that_never_return_do_not_pile_up_threads` and `driver_contract::shutdown_is_bounded_and_names_what_could_not_be_released`. Default budgets are not proofs of release.
- `SchedulerHandle` and `DeviceOutput`: publish complete current targets, request power, latch remembered power without sending, report statuses, search, compare known endpoints and query fresh power progress. Rolling LinkStatus Hz, write_ms, wait_ms, coalesced and pending are diagnostic snapshots. PowerProgress Pending, Confirmed, Unconfirmed, NotSent and Unsupported distinguish request progress from delivery.
- `scheduler/device.rs`: `endless_deferral_backs_off_and_recovers_with_the_newest_frame`, `unchanged_frames_are_sent_once_unless_the_hardware_needs_refreshing`, `only_the_last_refusal_is_remembered`, `layouts_follow_the_confirmed_point_count_up_and_down`. The scheduler owns offering cadence and reconnect. Transport backpressure bounds admitted data; it does not license a driver queue or a parallel pacing loop.
- `scheduler/power.rs`: `a_lost_answer_is_settled_by_the_reported_state_without_repeating_the_command`, `a_lost_answer_without_a_readable_state_is_repeated_only_if_that_is_harmless`, `an_expired_power_request_is_never_carried_out_later`, `a_remembered_power_off_never_sends_a_command`.
- `scheduler/discovery.rs`, `scheduler/lane.rs`: `discovery_combines_drivers_without_overlapping_searches`, `a_search_that_blocks_its_thread_is_not_started_twice`, `a_candidate_keeps_its_identity_while_a_new_search_stalls`, `destructors_run_on_the_thread_of_their_driver`.
- `scheduler/state.rs`: `one_light_is_never_operated_by_two_drivers`, `a_hanging_close_keeps_the_light_reserved_until_the_release_is_confirmed`, `a_cancelled_handshake_that_cannot_be_undone_keeps_the_light_reserved`, `a_panicking_driver_does_not_free_the_light_early`.
- `DeviceError::is_retryable` classifies Unavailable, Connect, Lost and Communication as retryable; Unsupported, Configuration and Permanent are terminal for a new connection. Operation-specific handling above takes precedence. Recovery after failed close is governed by observed release. Design fixtures for each applicable category.

Restoration, optical observations and numeric latency targets are scroll acceptance requirements where applicable. They are not additional methods in ScreenGlow. Finite buffering, latching, ACK semantics and native brightness behavior require separate evidence for each target model and firmware.
