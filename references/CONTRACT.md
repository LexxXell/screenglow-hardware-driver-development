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
- A system buffer that is full is `Deferred` as well, not an error.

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
- A light the user switched off gets no frames, also after a restart (G). A remembered "off" holds frames back and sends no command.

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
