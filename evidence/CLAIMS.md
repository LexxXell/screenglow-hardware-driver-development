# Evidence for the claims of this package

Reference: ScreenGlow `70f0e477301384ae47a6e0486ee345db7d4f0ddf`, public, examined by an independent review on 2026-12-16. Driver interface, scheduler and the Linux and Windows backends are those of revision
`7fceeab`, whose architecture an independent review had accepted before.

## Kinds of statements

| Kind | Meaning | Examples |
| --- | --- | --- |
| **Guaranteed** | part of the contract, covered by tests of ScreenGlow (`driver_contract.rs`, `driver_isolation.rs`) | one connection per endpoint; newest frame only; isolation between drivers; pauses; age of power requests; `close` of the scheduler within 40 s |
| **Observed** | seen in a run, named with its conditions | everything in [EXAMPLE.md](EXAMPLE.md); one real lamp on Linux, by the project |
| **Limitation** | known and unsolved | no settings per driver, no credentials, one connection per light, 256 points, one process for all drivers, drivers fixed at build time, Windows does not confirm the end of a radio link |
| **Experimental** | exists, unproven | Bluetooth on macOS |

## Claims

| Claim | Level | Where |
| --- | --- | --- |
| A driver needs its own files, a module line and a registration | automated test, inspection | `install.py`, example |
| … and nothing else | **true for the program, not for its tests**: at the reference revision one existing test assumes a single built-in driver | example |
| The rules in [Contract](../references/CONTRACT.md) marked G | automated tests of ScreenGlow, 483 passed at this revision; inspection of `api.rs` and the scheduler | ScreenGlow |
| A light that did not confirm its release stays reserved for all spellings and drivers | automated test | ScreenGlow, example |
| The example driver works with the real application | simulation: real program, real datagrams, emulated bar | example |
| The method works on real hardware | **unverified**: the only driver used with real lights is older than this scroll | |
| Linux with real lights | real hardware, one model, by the project; point order and colors only partly confirmed | reports of ScreenGlow |
| Windows with real lights | statement of the owner; details were not available to the review | reports of ScreenGlow |
| macOS | automated tests and a start on a virtual Mac; no light, no permission dialog, no capture | continuous integration of ScreenGlow |
| Statements about BlueZ, WinRT and CoreBluetooth | documentation of the platforms and the development of one Bluetooth driver | |
| Statements about USB, serial ports and real networks | general knowledge, **not checked here** | |
| An agent can do research and validation almost without a person | **unverified**: the way is described and its tools are tested without hardware; nobody has gone it yet | |
| A light can be accepted alone, and then with four or five questions and one plug | simulation with a played person | example |
| `ble_survey.py` never writes to a device | automated test on a private message bus; inspection | `tools` |
| The survey for Windows works with devices | **unverified**: compiled and linted for Windows, started under Proton without Bluetooth | `tools` |
| Commands for phones, cameras, networks, USB, and for installing tools on Windows and macOS | general knowledge, **not run here**; they differ between versions | |
| The example and the acceptance program use only the checkout next to them | inspection of `Cargo.toml` and `Cargo.lock`, which name no address of the project; built without a network | example |
| The scroll helps somebody without history | **unverified** | |

## Not covered

Lights with several outputs behind one connection, mesh systems and bridges, encrypted or paired protocols, firmware updates, color calibration, and the question whether you may use a protocol you found out.
