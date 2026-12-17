# Testing, diagnostics, acceptance

## Four layers

| Layer | Knows the truth about | Example |
| --- | --- | --- |
| packets against recordings | the protocol | `src/protocol.rs` |
| driver alone against an emulator | sessions, cancellation, silence | `a_dropped_connection_falls_silent` |
| driver under the real scheduler | the contract | `tests/driver.rs` |
| the real light, then one visit | everything above | the tables below |

## The emulator

- Written from the protocol document. It must not call the encoder of the driver for what it *checks*; sharing pure packet code is acceptable if recordings test that code.
- Uses the real transport where possible. Real datagrams on the loopback interface find mistakes that a function call hides.
- Records what the *hardware* went through: pictures with their time, commands, sessions opened, sessions expired, frames wasted.
- Has separate switches for "the request got lost" and "the answer got lost". Most mistakes hide in the second one.

Ask the emulator, not the driver. `assert!(close().await.is_ok())` checks a claim. `assert_eq!(bar.seen().session, None)` checks a fact.

## Checklist

Each line needs a test, and each test needs to fail once:

- [ ] recorded packets are encoded and decoded exactly; damaged and foreign ones are ignored
- [ ] all spellings of an identity give one endpoint; impossible ones give `Configuration`
- [ ] a search finds each light once, with the identity that `endpoint` accepts
- [ ] every native point arrives, in order, with the right colors
- [ ] connecting changes neither picture nor power
- [ ] the rate reported by the light is kept
- [ ] a slow light shows the newest frame soon, skips old ones, and gets nothing it has no room for
- [ ] a changed number of points changes the frames without a new connection
- [ ] a light with a program of its own is refreshed in time
- [ ] power is confirmed only by the light; a lost answer is settled by its report
- [ ] a light that lost power is noticed, waited for, and gets the newest frame first
- [ ] a light used by somebody else is waited for, not given up
- [ ] an attempt that is cancelled before its answer leaves nothing behind
- [ ] a dropped connection stops all its tasks
- [ ] an unconfirmed release keeps the light reserved, also for another spelling
- [ ] stopping names the light that could not be released

`Scheduler::start_with` takes shorter limits for tests that would otherwise wait long. Compare counts with the time that really passed, because computers under load sleep longer than asked.
On Linux `prctl(PR_SET_TIMERSLACK)` makes this reproducible; 50 ms found a wrong timeout in the example.

## Breaking it on purpose

Change one line, run the tests, undo it. Useful defects: `release` always returns `Ok`; a timeout counts as confirmation; the attempt is remembered after it was sent; no check of free buffers; a
wrong length is an error; no refresh; the requested power state is returned; the typed text becomes the endpoint; the loss is never reported; `Drop` stops nothing; a guessed
number of points; two colors swapped. Results for the example are in [Evidence](../evidence/EXAMPLE.md).

## Diagnostics

- Log with `tracing`: steps of a connection at `debug`, single frames at `trace`. Say what you waited for and how long, not only that it failed. Logs reach public bug reports: no keys, and
  identities only where they are needed.
- `screenglow-cli --config-root <empty directory> --headless --start --seconds 10 --metrics` runs without a window and without the profile of the user, and prints state, rate and delays of every light. With
  `"image_source": {"kind": "calibration_pattern", "pattern": "VerticalBands"}` in a display it needs no screen either.
- A small probe in `crates/screenglow-devices/examples` that only connects, reads and shows one picture is worth its lines.

| What you see | Look at |
| --- | --- |
| "waiting" forever | the search: interface, firewall, permission, identity |
| connects and drops in a loop | an error where `Rejected` belongs; a keep-alive that is too slow |
| picture lags more and more | a queue, in your driver or in the light |
| "Already controlled as …" | two entries for one light, or a release that is not confirmed |
| quarantine after every end | what you take for the confirmation |
| works once, then only after a restart of the light | a session you did not end |

## The acceptance program

The [example](../example/README.md) contains a program for the real light that knows no protocol. Run the [mandatory matrix](COVERAGE.md) before implementation. The example provides a native scheduler probe and a separate strict acceptance gate. The probe can find a device but cannot define the expected count or establish native optical delivery. Start with the dossier from the example. Replace its synthetic evidence and targets in a private copy.

```sh
python3 example/acceptance_gate.py plan PRIVATE-DOSSIER.json
python3 example/acceptance_gate.py probe PRIVATE-DOSSIER.json --binary ACCEPTANCE_BINARY --value DEVICE_IDENTITY
python3 example/acceptance_gate.py verify PRIVATE-DOSSIER.json
```

The scheduler probe uses independently specified layout, expected reported count, rate and separate power claims. Treat its results as diagnostics. For strict acceptance attach independent measurements and evidence to the dossier, and check a final successful gate result. A scheduler release state alone cannot fill the required release observation. Keep raw identities out of reports.

## The real light, without a person

Do this completely before you ask anybody to look.

| Question | How | Who answers |
| --- | --- | --- |
| found once, with the right identity and number of points | `find` | the light |
| connects twenty times in a row, and is free after each end | `alone` | the light, the driver |
| meets the justified offered and delivered rates and latency bounds under sustained load | `alone` | the driver |
| changes Power On and Off and reports state when supported | `alone` | the light |
| free after the program was killed, and after it was ended while connecting | end it yourself, then `find` and `alone` again | the system, the next connection |
| follows the screen in the application | `screenglow-cli --config-root work/profile --headless --start --seconds 60 --metrics`, with the light in `config.json` | its metrics, the light |
| the original state is restored | its reports | the light |
| colors, order of the points, dark gray | a camera, if you were allowed to use one; otherwise the visit | the camera |

What the driver says about itself is weaker than what the light says. Where both are possible, use the light.

## One visit

Whatever is left needs eyes or hands. Ask for it once, when everything else is finished. `visit` shows, asks, and notices the plug by itself:

1. Was the whole light red, then green, then blue, in this order?
2. Did one white dot walk from one end to the other, without jumping?
3. Is the light very dim now, evenly and without a color of its own?
4. Is it on again, in a warm orange?
5. *(only if the light does not report its power)* Is it completely dark now?
6. *(no question)* Please pull the plug, and put it back when I say so.

About three minutes. Translate the questions into the language of the person. If a step is wrong, repair it and repeat only that step. If nobody is available, hand over with these lines marked "not confirmed"; that is better than waiting.

An emulator can never fill these tables, and nobody but the light, a camera or a person can confirm what it shows.

## Real-time acceptance and limits

Predeclare device-specific targets with a verified protocol limit, known-good comparison or application requirement. Use identical input, profile, brightness, pixel layout, requested rate, platform and observation layer for comparisons. Independently mark presentation, capture, sampling, composition, publication, mailbox replacement, dispatch, encoding, transport completion and observable device output. Use a monotonic clock and correlate transitions by distinct sequence or RGB markers. Collect at least 20 offers in the continuous trace and repeat enough to expose stalls. Produce separate abrupt, alternating, burst, stationary, convergence and real-application traces. Include sustained load, idle-to-change and rapid input followed by a held color. The final held color must arrive within target and older colors must not replay over it.

Record offered and delivered rate, per-frame age, latency, jitter or latency spread, stalls, missed/superseded transitions and final convergence. Preserve sample count, median, p95, p99 when supported, and maximum. The gate requires at least 100 matched events for an asserted p99 threshold. Report worst-case even if the median improves. Compare host submission, acknowledgment, device-reported state and camera/observer response as separate layers. Driver counters alone cannot prove any optical equivalence. If a valid paired camera or human timing observation is unavailable, report that scope pending. Never grant complete acceptance to a stable but arbitrarily slow driver.
