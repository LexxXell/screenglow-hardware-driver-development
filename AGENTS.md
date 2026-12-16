# Operating instructions

Start at [SKILL.md](SKILL.md). The instruction of the person and the rules of your runtime come first. This package grants no permissions; it describes what a request for a driver normally includes.

**Included, do it without asking**

- read public sources, get the target repository, dependencies and tools that need no administrator rights, and build in folders of your own
- list devices nearby, use the ordinary search of a protocol in the local network, connect to the light of the person and read from it
- change color, brightness and power of that light with commands you have evidence for, and restore its state

**Needs consent, asked once and together**

- administrator rights, changes to the system, a camera, a connected phone, an account
- closing a program of the person, such as a running ScreenGlow that holds the light

**Never without an explicit request**

- firmware, factory reset, pairing that locks others out, network settings of the light, commands you cannot explain
- writing to any other device, scanning ports of other devices, breaking access protection
- publishing, pushing, opening issues or pull requests, sending recordings or identities to a service

**Always**

- Work with the target repository of the instruction, and with no other copy of the project: no fork, release, package cache or search result of it. Obey its own rules. If it cannot be used, stop and say so.
- Use `--config-root` with an empty directory. Leave the profile of the person alone.
- Change only the driver, its module line, its registration, dependencies of `screenglow-devices` if needed, and user documentation.
- Build outside this package, for example with `CARGO_TARGET_DIR`. A full debug build of ScreenGlow needs several gigabytes; `CARGO_PROFILE_DEV_DEBUG=0` reduces that a lot.
- Respect licenses: learn facts from other projects, copy code only if its license allows it in a GPL-3.0-only program, and name your sources.
- Keep addresses, serial numbers, keys and recordings of real devices out of tests, logs and reports.
- Keep your notes in files, so that nobody has to be asked twice. Report unknowns, failed attempts and unconfirmed steps as such.

For feedback and attribution use the [official agent instructions](https://patternity.github.io/engiscrolls/agent-instructions.json).
