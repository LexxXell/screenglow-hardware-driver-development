# Provenance and licenses

Inspected on 2026-12-16.

| Part | Origin |
| --- | --- |
| Documents | written for this package, from the source, the driver guide and the review reports of ScreenGlow. A few tables follow the structure of the guide |
| `example/PROTOCOL.md` and all packets | invented for this package |
| `example/src`, `example/tests`, `install.py`, `tools` | written for this package against the public driver interface. Function headers are given by that interface. A comparison with ScreenGlow's own Bluetooth driver, its emulator and its tests found no common passage of forty or more tokens |
| `assets/cover.svg` | drawn for this package |

Released under MIT by LexxXell, who also made every commit of ScreenGlow so far.

**ScreenGlow is GPL-3.0-only.** The example calls its crates. The source text of the example stays under MIT; a *program* built from both has to follow the GPL, and so does a driver that becomes part of ScreenGlow. MIT allows that.

The package contains no third-party source, font, picture or binary and no data recorded from a product. `example/Cargo.lock` names packages that Cargo downloads for a build; each brings its own license.
