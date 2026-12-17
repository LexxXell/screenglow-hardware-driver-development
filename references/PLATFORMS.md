# Operating systems

Properties of platforms, not of a product. Marks as in [Contract](CONTRACT.md). The statements about Bluetooth come from the documentation of the systems and from the development of the
Bluetooth driver that ScreenGlow has; only Linux was verified with a real light by the project itself, and Windows by its owner.

| | Linux | Windows | macOS |
| --- | --- | --- | --- |
| ScreenGlow | supported, X11, x86-64 | supported, x86-64 | **E**: Apple silicon, starts on a virtual Mac, never used with a light |
| Continuous integration | all tests | all tests | all tests, no devices |
| Bluetooth LE through | BlueZ, over D-Bus | WinRT | CoreBluetooth |

## Preparing the computer

Look first, install second. Prefer what needs no administrator. If rights are needed, put everything into one question.

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| look | `rustc -vV`, `git --version`, `vswhere`, `winget --version`, `Get-PnpDevice -Class Bluetooth` | `rustc -vV`, `cc --version`, `bluetoothctl show` | `rustc -vV`, `xcode-select -p`, `system_profiler SPBluetoothDataType` |
| Rust | `winget install Rustlang.Rustup`, or rustup-init from rustup.rs; per user | rustup; per user | rustup; per user |
| linker | **C++ build tools** of Visual Studio with a Windows SDK; several gigabytes, **needs an administrator** | a C compiler, usually present | command line tools, a dialog asks |

On Windows, `winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` installs the linker. The continuous integration of the project uses this toolchain; other Windows toolchains were not tried. Open a new shell afterwards, because paths change.

A sandbox of your runtime can block the network, Bluetooth or the installation of tools. An error such as "access denied" from the Bluetooth interface may come from there and not from the light. Ask for the permission once, with the reason.

Use short paths on Windows, a target directory outside synchronized folders, and `--config-root` for every run of the application. An installed ScreenGlow may sit in the tray and hold the light; ask before you close it.

## Bluetooth LE

Dependencies at the pinned revision: `zbus` on Linux, `windows` on Windows, `objc2-core-bluetooth` on macOS. There is no shared transport layer to build on. If the target contains a driver for the same transport, learn from how it connects and releases; its license is that of your contribution, so parts may be adapted. If it does not, add the dependency to `crates/screenglow-devices/Cargo.toml` for the system it is needed on.

**Identity.** Linux and Windows show the address of a light. Use `Endpoint::bluetooth`, also if you share nothing else with other drivers. macOS hides addresses and assigns a UUID
that only this Mac knows (L). Some lights repeat their address or a serial number in their advertisement; find out whether yours does. Random addresses
change; then only the content of the advertisement can identify the light.

**Linux, BlueZ.**
- BlueZ, not your process, holds the connection. It survives dropped objects and even the end of your program.
- `Connect` can succeed after your D-Bus library gave up waiting. "Not connected" before that proves nothing. The answer to the request, or the disappearance of the device object or
  of this run of the service, does.
- The answer to `Disconnect` is not the state either. Read the state afterwards.
- A search belongs to the D-Bus connection that started it and ends with it. Searches of other programs overlap with yours.
- The usable length of a write follows from the negotiated MTU. Read it; do not assume it.

**Windows, WinRT.**
- Interfaces are bound to a thread model. Prepare the thread in `enter_thread`.
- Closing your objects is all you can do; Windows gives no confirmation that the radio link ended (L). Describe this limit instead of claiming a release you cannot see.
- The MTU is negotiated by the system and may change shortly after connecting.

**macOS, CoreBluetooth (E).**
- Callbacks arrive on a dispatch queue. Keep all objects on one serial queue and exchange plain data with it.
- A connection attempt has no time limit of its own.
- The user has to grant permission, and the program needs a text that explains why. Without permission searches find nothing. Report that as the reason.
- The state of a device is stale while Bluetooth is off.

## Network

Only loopback traffic was tested here. The rest of this section is general knowledge to check on your network.

- Searches by broadcast or multicast reach one subnet, leave through the interface the system chooses, and are often blocked by firewalls: on Windows a dialog asks, on Linux
  nobody does. Recent macOS asks for permission to use the local network. Offer an identity that can be typed in.
- Addresses change. Store a serial number and search for it when connecting, or document that the light needs a fixed address.
- An error of an earlier packet can appear at a later receive. It says nothing about the light.
- `tokio` is built without its feature `net` in ScreenGlow. Add it in the `Cargo.toml` of the crate if you need asynchronous sockets. On Linux `--locked` still succeeds, because the lock file
  already contains what it needs (O).

## USB and serial ports

No driver of ScreenGlow uses them yet, so this is general knowledge and not experience.

- Name the hardware by its serial number or a stable path (`/dev/serial/by-id/…`), not by `COM3` or `/dev/ttyUSB0`.
- Access needs rights: a group or an udev rule on Linux, a driver on Windows. Report a missing right as a reason the user can act on.
- Most libraries block. Use read and write limits of a second or less, and see "Threads" in [Contract](CONTRACT.md).
- Opening a serial port can reset the controller behind it. Plan for the pause.

## Building for all three

Put platform code behind `#[cfg(target_os = …)]` and platform crates under `[target.'cfg(…)'.dependencies]`. On a system your light does not support, let `endpoint` answer `Configuration` with a
sentence that says so, and `discover` return `None`. Clippy with warnings as errors runs on all three systems in the continuous integration of the project.


## Platform acceptance

For each claimed platform, pin the implementation revision, OS/transport stack, adapter path, firmware, permissions and confirmed I/O behavior. Build, run the protocol fixture, test shutdown/cancellation, then run native direct and real-application transitions on that stack. Cross compilation proves compilation only. Test which APIs own connection lifetime, whether submissions are buffered or acknowledged, which reporting path is independent of commanded state, and what remains after cancellation. A timed-out local future does not settle a system service's connection request. Document limits separately for each platform and use only already granted authority for privileged diagnostics.
