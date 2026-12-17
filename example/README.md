# Candela, the worked example

A driver for a light bar that does not exist, over UDP. The [protocol](PROTOCOL.md) was invented to raise the questions that real lights raise: sessions, a lease, lost and late packets, two frame buffers, a program
of its own, a number of points that changes. Use the structure, not the packets.

## Set it up

The example belongs to the project you work on. Copy this folder to `work/example`, next to the checkout `work/project`:

```sh
cd work/example
cargo test        # 26 tests on the loopback interface, about 20 seconds
```

`Cargo.toml` names `../project` and deliberately no address: another copy of the project must never come in unnoticed. If the checkout has other dependencies than revision `70f0e47`, Cargo adjusts the lock file of your copy.

## Files

| File | Shows |
| --- | --- |
| [PROTOCOL.md](PROTOCOL.md) | how to write a protocol down before coding |
| `src/protocol.rs` | encoding, decoding and their tests, without sockets |
| `src/driver.rs` | both traits; start with `Hold`, `open` and `end_session` |
| `src/emulator.rs` | the light, its faults, and a record of what happened to it |
| `tests/driver.rs` | the promises of a driver, under the real scheduler |
| `src/acceptance.rs`, `src/bin/acceptance.rs` | **for every driver:** find the light, probe the scheduler, then run remaining visual observations |
| `tests/acceptance.rs` | both parts, with good and bad lights and a person played by a program |
| `install.py` | the three changes in the source tree of the project |
| `src/bin/candela-bar.rs` | the light in a terminal, for a run with the real application |

## Inside the project

```sh
python3 install.py COPY_OF_PROJECT && git -C COPY_OF_PROJECT diff
```

Use a scratch copy: the example has no place in a real contribution. It adds `src/candela/`, the module line, the registration, and the feature `net` of `tokio`, which only this driver needs. Run the checks of SCROLL.md in the copy afterwards.


## Independent acceptance dossier

Copy `acceptance-dossier.json` into private notes. It is an artificial positive fixture for the gate and does not describe the Candela transport emulator. Use `python3 acceptance_gate.py plan DOSSIER` before implementation. Replace its synthetic measurements and expected capabilities with independently obtained evidence. `probe DOSSIER --binary PATH --value IDENTITY` calls the Rust diagnostic with explicit frame size, reported count (0 for unknown), rate, and individual Power Off and On expectations (`reported`, `observed` or `unsupported`). Do not use a private device identifier in tracked material.

Direct diagnostic syntax is `acceptance alone DRIVER TRANSPORT VALUE FRAME_POINTS REPORTED_POINTS_OR_0 RATE OFF ON`; `visit` accepts the same arguments. The probe can only check scheduler-facing behavior. Use `python3 acceptance_gate.py verify DOSSIER` for the whole matrix and measured transitions. `verify acceptance-dossier.json --simulation` only exercises the gate with synthetic evidence. Python 3.10+ and its standard library are sufficient for the gate and mutation suite.
