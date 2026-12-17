# Find out how the light works

Your work, not the person's. Climb the ladder from the top and stop as soon as you know enough. Write down facts as you find them; the document is the result, the driver follows from it.

## The ladder

| Rung | What you do | Costs the person |
| --- | --- | --- |
| 1 | **ask the light**: listen, connect, read what it offers | nothing |
| 2 | **read public sources**: manufacturer, standards, approval documents, manuals | nothing |
| 3 | **study existing implementations** of this protocol or its family | nothing |
| 4 | **capture it yourself**: your own connection, or the original software where you can run it | nothing, or one consent |
| 5 | **experiment carefully** with what rungs 1 to 4 suggest | nothing, or one glance |
| 6 | **ask for one small thing** | see [Interventions](INTERVENTIONS.md) |

### 1. Ask the light

**Bluetooth LE.** Two small programs list what is nearby and then ask one device for its services, characteristics and everything that can be read. They never write to a device, refuse one that is in use, and tell whether it is free afterwards.

```sh
python3 tools/ble_survey.py scan                  # Linux; then: inspect ADDRESS
cargo run --manifest-path WORK/ble-survey-windows/Cargo.toml -- scan     # Windows, from a copy of the folder; then: inspect ADDRESS
```

On macOS use CoreBluetooth from a small program of your own.

**Other transports,** with the tools of Linux; Windows and macOS have their own for the same questions:

| Transport | Tools | Yields |
| --- | --- | --- |
| Network | `avahi-browse -art`, an SSDP search, the ARP table, `nmap -sV` on the one address of the light | name, maker, open ports, service descriptions |
| USB | `lsusb -v -d VENDOR:PRODUCT`, `usbhid-dump` | identifiers, endpoints, report descriptors |
| Serial | `/dev/serial/by-id`, the converter's identifiers, the greeting at common speeds | type of the controller |

Standard services carry a device name, a model number and a firmware version. Compare what a light advertises before and after it changes: bytes that follow a change have a meaning.

### 2. Public sources

Search for the exact model, the advertised name, the 16-bit and 128-bit service identifiers, the company identifier, the approval number on the label (the FCC database has photographs of the inside and names the chip), and the name of the app and its publisher. Lights of many brands share a few
controllers: what matters is the controller, not the label.

### 3. Existing implementations

Home automation projects, libraries and research notes cover many families. Read them to learn *facts* about the protocol, compare at least two if you can, and write your own code from your document.

- Note address, revision and license of everything you used. ScreenGlow is GPL-3.0-only: code under an incompatible or missing license must not be copied into it. Facts may be used; expression may not.
- A similar light is a hypothesis, not a source. Confirm on this light before you rely on it.
- Drivers that the target repository contains are a source for the *transport*: how to connect, transfer and release on each system. Their packets belong to their own lights.
- Other copies of the project are no source, see [SKILL.md](../SKILL.md). If a search leads you there, leave, and note it in `sources.md`. The same goes for sources that the target repository excludes.

### 4. Capture it yourself

Automate the whole recording: start, trigger, time stamps, stop, analysis. Nobody should have to write down when something happened.

- **Your own traffic:** `btmon -w FILE` on Linux (needs rights for the adapter), the Bluetooth trace of `wpr` or `logman` on Windows (needs an administrator), `tcpdump -w FILE host LIGHT`, `usbmon`. Useful to see what the system really sends and what the light answers.
- **The original software on this computer:** a desktop or web version, or the vendor's development kit, beside a capture on the same machine. Android emulators normally reach no real Bluetooth.
- **The original app on a phone that is already connected for development** (`adb devices` lists it). With consent you can run everything from here: switch the Bluetooth log on, start the app, press its buttons with `adb shell input`, read its screen with `uiautomator dump`, take your own time stamps, and fetch the log with
  `adb bugreport`. The commands differ between versions and makers. If no phone is connected, this rung is not available; it is not a task for the person.
- **The app's files,** if the person consents and the law where they live allows it for compatibility: constants and identifiers show up in strings. Do not redistribute anything from it.

Analyze with a script: group packets by characteristic or port, align repeated actions, mark bytes that stay, count, follow the color, or look like a length or checksum. Test each guess on packets you did not use to form it. Remove foreign devices, addresses and keys before you keep anything.

### 5. Careful experiments

- Start from a command that two sources describe, or that you recorded. Change one thing.
- Choose commands whose effect the light reports itself, such as power or brightness. Then you need no eyes.
- With a camera you were allowed to use, take one picture before and one after, at reduced light, and compare the mean color of the area that changed. Show the light plain red, green, blue and one lit point at a time.
- **Never** try command bytes one after another, never write to a characteristic whose purpose you do not know, and stay away from anything about updates, names, networks or keys. Some lights cannot be repaired afterwards.
- Restore the state you found.

## Ten questions

1. How is the light found, and what in the answer is stable and unique?
2. What is the first packet that changes its state, or reserves it?
3. How long may a packet be, and how is a longer message split?
4. What protects a message: length, counter, checksum? What happens after a wrong one?
5. In which order are the points, and the colors inside a point? Is brightness linear?
6. How many points are there, and *who says so*?
7. Which messages are answered, after what time, and what identifies the question?
8. How many frames per second does it take before it drops, delays or queues them?
9. What does it do without fresh frames, after a lost connection, and after its power returned?
10. How does it become free: by a message, by a timeout, or only by disconnecting?

## How sure is sure enough

| Level | Meaning | May the driver rely on it? |
| --- | --- | --- |
| **confirmed** | seen on this light, and repeated | yes |
| **documented** | official specification for this model | yes; confirm it in step 13 |
| **corroborated** | two independent sources agree | to try it on the light, yes |
| **single** | one source, or a relative of this light | only for a first harmless test |
| **unknown** | no evidence | **no.** The driver avoids it, refuses it, or treats its outcome as unknown |

Two projects that copied from each other are one source. Your own emulator is none.

## From facts to tests

Keep a few real packets as bytes in your tests, each with a sentence: which light, which firmware, where from, what it did. Packets from a documented source count as well, with the source. Bytes that your own encoder produced prove only that it did not change.

## When it is not enough

Report it like this, and go on with everything that does not depend on it:

> **Blocked:** how the light expects more than one color per packet.
> **Known:** finding, connecting, power and a single color, all confirmed on the light.
> **Tried:** 2 libraries for related models (both single color), the manual, the FCC file; varied the length of a confirmed packet, ignored by the light.
> **Smallest step:** let me use the phone that runs the app, connected by cable for about two minutes. I do the rest.
> **Until then:** the driver works with one color for the whole light and says so.

A driver that does less than hoped and says so is a result. An invented packet is not.


## Mandatory independent evidence before implementation

Record model/firmware and transport alongside each fact. For geometry verify native point count and ordering from independent readback, trusted specification with matching revision, or observed per-point addressing. Compare against the driver only after establishing the expected result. Distinguish application layout from addressable hardware and infer neither from a guessed profile or another device.

| Topic | What to reproduce |
| --- | --- |
| Transient streaming vs persistent settings | Compare commands, flags, modes, latching and commit boundaries. Observe whether a transient frame reaches output before/without a persistent write. Preserve unrelated settings and avoid flash writes during streaming. |
| Acknowledgment and synchronization | Establish what each response proves. Measure command submission, acknowledgment and observed color separately. Compare safe alternatives in the same scene and transport at equivalent rates. |
| Buffering and pacing | Identify each queue and what happens under pressure. Test abrupt changes, changes after idle, burst followed by steady input, and sustained activity. Demonstrate finite admission and convergence to the latest color, including where a library queues internally. |
| Rate, count and packet fields | Every constant needs a source or a reproducible measurement in the declared environment. A conservative diagnostic limit is experimental until verified against the device and user-facing response. |
| Power and restoration | Independently observe both directions from the opposite initial state. Separate missing reporting from a missing command. Record reversible data, cleanup guarantees and restoration limits. |

Keep both positive and negative observations and a reasoned alternative for unknowns. A successful socket write, emulator pass or state ACK cannot substitute for physical optical evidence. Treat protocol behavior as specific to a model and firmware; never reuse an undocumented constant based only on family resemblance.
