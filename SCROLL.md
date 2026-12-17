# Make ScreenGlow operate a new light

## Objective

A person pasted one instruction and has a light that ScreenGlow does not know. You do the rest: find out how the light works, write the driver, test it, and hand over a light that follows the screen.

**The second objective has the same weight: use as little of the person's time as possible.** They are neither your research assistant nor a tester of intermediate states. Everything that can be looked up, measured, recorded or derived is your work.

## Scope

You write a driver behind an interface that exists. The engine, the scheduler and other drivers stay as they are. Being asked for a driver covers: reading public sources, getting the project, its dependencies and tools, building in folders of your own, listing nearby devices, connecting to *the person's light*, reading from it, and changing its color, brightness and power.

Ask first, **once and for everything together**, for administrator rights, a camera, a connected phone, an account, changes to the system, or closing a program that occupies the light. Never without an explicit request: firmware, factory reset, pairing that locks others out, writing to any other device, publishing, or sending recordings to a service. The instruction of the person and the rules of your runtime come first.

## Methodology

**A. Start**

1. **Set up a work folder** outside this package: `work/project` for the target, `work/notes` for what you find. Keep four files there from the first minute: `progress.md`, `protocol.md`, `sources.md` with every address you opened, `interventions.md`. An interrupted session goes on from them without asking again.
2. **Get the target.** Clone the repository from the line `Target repository:` of the instruction into `work/project`, write its address and commit into the notes, and create a branch. Read its README, CONTRIBUTING and AGENTS files; their rules apply. It must contain `crates/screenglow-devices/src/api.rs`. If the default branch does not, use the branch or tag *of the same repository* that does, and say which. If none does, report that and stop. *Never* continue with another repository.
3. **Prepare the computer.** Identify the operating system, compilers, radios and ports, and install what is missing, see [Operating systems](references/PLATFORMS.md). *Expect:* the checks below pass before you change anything. Note failures that were there before you.
4. **Find the light.** List what is nearby, see [Research](references/RESEARCH.md), and leave out phones, headphones, computers and whatever is in use. *Expect:* one candidate. If there are several, compare names, makers, signal and what they offer. If that fails too, ask about something visible, or for the label on the light.
5. **Is it supported already?** Read `builtin_drivers` of the target and what each driver accepts. *Expect:* "no". If a driver serves a relative of this light, extend or fix that one instead of writing a second.

**B. Know the light**

6. **Research** with [the ladder](references/RESEARCH.md): the light itself, public sources, existing implementations, your own captures, careful experiments. Climb only as far as you have to; a person is the last rung. *Expect:* `protocol.md` like [this one](example/PROTOCOL.md), in which every fact names its source and how sure it is.
7. **Decide whether you know enough.** The ten questions in [Research](references/RESEARCH.md) are answered, or marked unknown with a cautious consequence. **Never fill a gap with plausible bytes.** If something essential is missing, report the blocker with the smallest step that removes it.

**C. Build**

8. **Block implementation until the contract is mapped.** Pin the exact target revision, read its driver API, scheduler, model and tests, draft every row in [the coverage matrix](references/COVERAGE.md), and run the plan validation. Resolve independent expected count, native modes, both power directions, supported readback and target latency before coding. Mark remaining unknowns explicitly. **Read the interface**: `api.rs` of the target, then [Contract](references/CONTRACT.md). If they differ, the target is right. The scheduler already does the newest frame, rates, pauses, retries, power requests and exclusive use. You write none of these.
9. **Identity, then packets.** One canonical spelling for the hardware behind a name. Encoding and decoding as pure functions, tested with bytes the light or a documented source produced.
10. **Emulator**, from the protocol document and not from your driver, with the faults of reality. See [Testing](references/TESTING.md).
11. **Connect and release together**, then frames, then power. Decide first what proves that the light is free, see [Ownership](references/OWNERSHIP.md). Use the transport that the light and this system support best.
12. **Register, test, and break it on purpose.** Execute the matrix tests, capture independent timed transition traces and run the strict dossier gate. A missing, unsupported-without-evidence or unverified applicable operation blocks complete acceptance. Run the checks below. Each rule needs a test that fails when the rule is broken.

**D. Prove it**

13. **Validate on the real light by yourself** with the [acceptance program](references/TESTING.md): found, connected and released again and again, a long run, power. Then the application itself with a profile of its own. Let the light answer for itself; use a camera if you were allowed to.
14. **One visit, then hand over.** Collect everything that only eyes or hands can settle, and settle it in one session of about three minutes. Then give a short report in the language of the person: what works, confirmed by whom, how to start it, known limits, the protocol and its sources, and the [record of interventions](references/INTERVENTIONS.md). Commit locally; offer a contribution, do not send one unasked.

## Files you may change

`crates/screenglow-devices/src/<driver>.rs` or a folder of that name with its tests, one line in `lib.rs`, one `register` call in `registry.rs`, a dependency in the `Cargo.toml` of that crate if necessary, the lock file that follows from it, and the user documentation.

**If the interface is really insufficient**, do not bend the engine or the scheduler to one device, and do not work around it silently. Report what the light needs, what the interface offers, and the smallest general change. Finish what works without it.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
```

`--locked` fails if you added a dependency; run it once without and commit the changed lock file. If the target documents other checks, run those.

An existing test may assume which drivers are built in, and fail only because there is one more. Make sure that this is the only reason, limit the test to the drivers it is about, and mention it. Never change another test to make your driver pass.

## Acceptance criteria

1. **The person was needed as little as possible.** The record lists every intervention with the reason why it could not be avoided. None was for something you could have found out. A normal run has the instruction, at most one question about consent, and one visit.
2. The driver was built and tested in the target repository that the instruction named, and nothing came from another copy of the project.
3. Nothing in the driver is invented. Every constant has a source in the protocol document.
4. Only the files above changed. The checks pass, including the contract tests.
5. Every rule of the [checklist](references/TESTING.md) has a test that fails when the rule is broken. Tests need no hardware.
6. The native dossier gate passes for the declared platform, hardware, firmware and revision. Real-time results meet justified limits and distinguish command submission, transport acknowledgment, state and optical response. Statements about the real light name model, firmware, system, and whether the light, the driver, a camera or a person confirmed them. Automated tests, the light's own answers and what somebody saw are kept apart.
7. If the driver could not be finished, the report names the blocker, what was tried, and the smallest step that would remove it.

## Recovery

If the light stays occupied, look for another program that holds it, wait longer than its own timeout, and connect again before you ask for the plug. If a test fails only sometimes, look for the timing assumption in the driver before you relax the test. If the light contradicts your document, correct the document first.

## Known limitations

This scroll was written for the interface at revision `70f0e477301384ae47a6e0486ee345db7d4f0ddf` of ScreenGlow. On 2026-12-16 the official repository had this interface on the branch `macos-support`, not yet on its default branch; step 2 covers that. The interface was accepted by an independent review. The way through research and validation without a person is new: nobody has gone it with a real light yet. ScreenGlow on macOS is experimental. Settings per driver, credentials, several lights behind one connection, one light on several transports, and loading drivers at run time are not supported. See [Evidence](evidence/CLAIMS.md).
