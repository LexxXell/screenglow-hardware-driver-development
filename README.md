# Hardware Driver Development for ScreenGlow

Let your AI coding agent teach ScreenGlow your light. The agent finds the light, finds out how it works, writes the driver, tests it and shows you the result. You do no research, prepare nothing and need no knowledge of protocols.

![A frame passes from the engine through the scheduler to the new driver and the light; the light stays reserved until it confirms that it is free](assets/cover.svg)

## Copy this into your agent

Open the [public EngiScroll](https://patternity.github.io/engiscrolls/scroll/49353940/screenglow-hardware-driver-development/) and choose **Copy for Agent**. Paste it into an AI coding agent on the computer that will operate the device, then describe the task. This equivalent manual instruction is also available:

```text
Make ScreenGlow support my light.

Target repository: https://github.com/Patternity/ScreenGlow

Instructions: https://patternity.github.io/engiscrolls/scroll/49353940/screenglow-hardware-driver-development/

Read that page, download the approved package it links to, verify
its SHA-256 and inventory, and follow its SKILL.md to the end.

Find the light yourself; it is on and near this computer. Take
everything about the project from the target repository and use no
other copy of it. Do the research, programming, building and testing
yourself. Map every applicable driver operation before coding and
complete the independent evidence and real-time acceptance checks. Ask me only for what you can neither find out nor do, all
at once, in plain words.

You may, without asking again: read public sources; download the
project, its dependencies and development tools into your own
folders; build and run them; list nearby devices; connect to my
light, read from it, and change its color, brightness and power. Ask
once before you need administrator rights, a camera or a phone, or
close a program of mine. Do not touch firmware, pairing, network
settings or other devices, and publish nothing.
```

This is the whole instruction. To use another version of the project, change the address behind **Target repository** and nothing else.

If you use the button **Copy for Agent** instead, the agent will ask for your task. Answer: *"Make ScreenGlow support my light"*, and the address of the project if it is not the official one.

## What to expect

- The agent may ask for **permissions** of your system, such as for Bluetooth or for installing a compiler. How often depends on its settings.
- **One question** may come if several lights are nearby: which one just changed its color?
- **One visit of about three minutes** at the end: you look at the light, answer four or five questions with yes or no, and pull the plug once.

If the agent cannot find out enough about your light, it says what is missing and proposes the smallest step that would help. It does not guess. You get a driver in a copy of the project on your computer, with its tests, the protocol it found, its sources, and what was confirmed by whom.

## What is inside

| File | Content |
| --- | --- |
| [SKILL.md](SKILL.md) | entry point for agents |
| [SCROLL.md](SCROLL.md) | the whole way in fourteen steps, acceptance criteria, limits |
| [Interventions](references/INTERVENTIONS.md) | when a person is needed, and how to need them as little as possible |
| [Research](references/RESEARCH.md) | from an unknown light to a documented protocol |
| [Coverage matrix](references/COVERAGE.md) | Mandatory planning and evidence gate |
| [Contract](references/CONTRACT.md) | traits, identity, frames, power, errors, threads, time limits |
| [Ownership and release](references/OWNERSHIP.md) | what proves that a light is free, and what does not |
| [Operating systems](references/PLATFORMS.md) | preparing the computer; Bluetooth, network, USB and serial on Linux, Windows and macOS |
| [Testing](references/TESTING.md) | emulator, checklist, deliberate defects, the real light alone, one visit |
| [Example](example/README.md) | a complete driver for an invented light, its emulator and tests, and an acceptance program for any driver |
| [ble_survey.py](tools/ble_survey.py), [ble-survey-windows](tools/ble-survey-windows/src/main.rs) | ask Bluetooth devices what they are, without writing to them |
| [Evidence](evidence/CLAIMS.md) | which statements are guaranteed, observed, limited or unproven |

## Requirements and limits

A light within reach of a computer with Windows, Linux or macOS, internet access, and an agent that can run programs there. Everything else the agent installs itself, if you allow it. See [requirements.json](requirements.json).

Not every light can be supported: some protect their connection, some have left no public trace. The reconstruction informed this version. The bundled acceptance gate and generic example have simulation evidence. See [the reconstruction audit](evidence/RECONSTRUCTION.md) for native findings and unresolved optical comparisons. Support for macOS is experimental in ScreenGlow itself.

**Download Package** and **View Source** on the Scroll page are for inspection and offline use; nobody needs them for the normal way.

Released under the [MIT license](LICENSE). ScreenGlow is a separate program under GPL-3.0-only: a program built together with it, and a driver contributed to it, follow that license. See [Provenance](evidence/PROVENANCE.md).
