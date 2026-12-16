# Evidence: the example driver

Observed on 2026-12-16 on Linux 7.0, Rust 1.97.1, with ScreenGlow at `70f0e477301384ae47a6e0486ee345db7d4f0ddf`. The bar is emulated; no hardware was involved.

| Check | Result |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --all-targets` | clean |
| `cargo test --locked` on Linux | 25 passed: 3 for packets, 15 for the driver, 13 of them under the real scheduler, 7 for the acceptance program |
| the same tests as Windows programs under Proton 11 | passed (without the last of the 25, written afterwards); Windows itself was not used |
| the same with timers up to 50 ms late, three times | passed |
| the same offline, with an empty cargo home, against a local tree | passed |
| strict lints for `x86_64-pc-windows-msvc` | clean |
| `cargo check` for `aarch64-apple-darwin` | compiled before the acceptance program was added; not run there |
| `install.py` on a clean tree | one new folder, 3 changed files, 5 lines added, 1 removed |
| strict lints of the whole workspace with the driver inside | clean |
| all tests of the workspace with the driver inside | 485 passed, **1 failed**, 4 ignored; see below |
| the real application without a window, an isolated network, the bar in a second process, the serial number typed in small letters | found, 12 points shown, session ended when the application ended |

The failing test starts all built-in drivers and expects the search messages of exactly one. With its registry limited to the driver it is about it passes again, together with the other 47 tests of the file.

The same was repeated with a second source tree that has the same interface, but no driver for real lights: all 25 tests of the example pass there, and with the example installed all 454 tests of the workspace.

## What writing it taught

1. A frame whose answer is missing was counted as lost after 250 ms. Two full buffers of a slow bar honestly take 240 ms. With late timers the driver sent frames the bar had no room for. The wait is one second now. The
   failing test looked like a test that is too strict; the driver was wrong.
2. All tests passed at the first attempt. Only deliberate defects showed that one rule had no test: a keep-alive task that outlives its connection.
3. "Silence counts as confirmation" survived the test for reserved lights, because the emulated bar defends itself: it answers BUSY. Only the test for stopping finds it. Faults of a driver can hide behind a careful light.
4. The first version of the visit ended before it began: it waited for a connection while sending one color, which a light with five points refuses. Found by the test with a played person, before a real one had to come.

## The tools that replace a person

| Check | Result |
| --- | --- |
| `acceptance find`, `alone` for one minute, `visit`: the real program, the emulated bar in a second process, an isolated network, the driver registered in the project and the program unchanged | found with 12 points; 20 of 20 connections and releases; 60 s at 30 frames per second without an interruption; power reported by the light; a plug that nobody pulled is "not answered", and the result is not "good" |
| visit, person played by a program that sees only the emulated bar | 4 questions, 1 plug; power and plug confirmed by the light itself |
| the same with red and green mixed up for the eye | exactly "colors" reported as wrong |
| the same without any answer | "not answered", never "good" |
| a bar that does not become free, one that drops out, an identity that cannot exist | each reported as wrong |
| `tools/test_ble_survey.py`: a Bluetooth service played on a private message bus | lists, inspects, releases; not one write; a light in use is left alone |
| reading the list of objects from the real Bluetooth service of one Linux computer | understood completely; no search, no connection |
| `tools/ble-survey-windows` | strict lints for Windows clean; 3 tests for addresses, names and values; started under Proton without Bluetooth it says so. **Never run on Windows itself, and never with a device** |

The survey for Linux first used the JSON output of `busctl`. The test showed that this fails without a message as soon as a device sends maker's data, which nearly every light does. **Not tested: all these tools with a real light, and everything in [Research](../references/RESEARCH.md) beyond them.**

## Deliberate defects

All sixteen are found by at least one test:

`release` answers "free" without asking · silence counts as confirmation · the attempt is not remembered before it is sent · frames are sent without a free buffer · a wrong length breaks the connection · the
picture is not refreshed · the rate limit is not reported · an unconfirmed power command is reported as done · the endpoint keeps the typed spelling · a lost connection is not noticed · a bar is found several
times · the keep-alive task outlives its connection · a guessed number of points · a busy bar is given up for good · an assumed power state · red and green are swapped

## Repeat it

```sh
export CARGO_TARGET_DIR=/tmp/candela-target CARGO_PROFILE_DEV_DEBUG=0   # outside the package, and small
mkdir work && cp -r example work/example && git clone TARGET_REPOSITORY work/project   # check out the revision with the interface
(cd work/example && cargo test)
cp -r work/project work/copy && python3 work/example/install.py work/copy && cd work/copy
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --no-fail-fast
```

The run with the real application broadcasts a search. Do it in a network of its own, for example `unshare -rn` with `ip link set lo up` and `ip route add 255.255.255.255 dev lo`. Start `candela-bar CN00DEMO 12`, put this into
`PROFILE/screenglow/config.json`, and run `screenglow-cli --config-root PROFILE --no-bluetooth --headless --start --seconds 7 --metrics` from the tree with the driver:

```json
{
  "format_version": 4,
  "active": "main",
  "room": {
    "screens": [{ "id": "main", "output": "", "x": 3.0, "y": 0.5, "width": 1.4,
                  "image_source": { "kind": "calibration_pattern", "pattern": "VerticalBands" } }],
    "lights": [{ "id": "bar", "name": "Candela bar", "x": 3.0, "y": 1.5, "shape": "LED Strip", "zone_count": 12,
                 "device": { "transport": "candela/udp", "value": "cn00demo" } }]
  }
}
```
