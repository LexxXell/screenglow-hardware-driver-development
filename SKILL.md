---
name: screenglow-hardware-driver-development
description: Make ScreenGlow operate a new LED light with almost no help from the person. Identify the light, research its protocol, write and test a driver for Bluetooth LE, network, USB or serial against the Rust driver API, and validate it on the device. Use when somebody wants ScreenGlow to support a light, or when writing, testing or reviewing such a driver. Not for lighting effects or for setting up a light that is supported already.
---

# Hardware driver development for ScreenGlow

The person pasted a short instruction. **That is all you get, and all you need.** Do not ask for specifications, recordings, addresses, paths or logs: obtaining them is your work.

**Settle three things from the instruction first:**

| | Where it comes from | If it is missing |
| --- | --- | --- |
| target repository | the line `Target repository:` | `https://github.com/Patternity/ScreenGlow` |
| light | the person's words, if any | find it: step 4 of SCROLL.md |
| permissions | the instruction | the list in [AGENTS.md](AGENTS.md); ask once for what it does not cover |

**The target repository is the only source for the project.** If it cannot be used, say so and stop. Never replace it with the official repository, a fork, a release or a cached copy, and do not read those for hints. Its own rules (README, CONTRIBUTING, AGENTS) come on top of this scroll.

Then follow [SCROLL.md](SCROLL.md) from step 1. Load a reference when a step needs it:

| When | Read |
| --- | --- |
| **before any question to the person** | [Interventions](references/INTERVENTIONS.md) |
| preparing the computer, choosing a transport | [Operating systems](references/PLATFORMS.md) |
| finding the light and its protocol | [Research](references/RESEARCH.md) |
| implementing the traits, choosing an answer or an error | [Contract](references/CONTRACT.md) |
| **before** writing `connect`, `close` or `release` | [Ownership and release](references/OWNERSHIP.md) |
| emulator, tests, the real light, the one visit | [Testing](references/TESTING.md) |
| wanting to see all of it in code | [Example](example/README.md) |

Two rules stand above the rest. **Never accept a working subset.** Before implementation complete planning for every row of the [mandatory coverage matrix](references/COVERAGE.md). Before complete acceptance run its strict gate with independently justified hardware facts and native transition evidence. A default is not permission to omit a supported operation.

**Never invent a detail of a protocol, and never claim that hardware works without evidence**: an unknown stays unknown, and a blocker is reported with the smallest step that removes it. **Every intervention needs a reason**: if you could have found it out, it was a mistake to ask.

Finish with the driver in the checkout, its evidence, and the record of interventions.
