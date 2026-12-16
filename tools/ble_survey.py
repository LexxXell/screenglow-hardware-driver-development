#!/usr/bin/env python3
"""Asks Bluetooth LE devices what they are, without writing to them (Linux with BlueZ, standard library only).

Usage: ble_survey.py scan [--seconds 8] [--json]        devices nearby, nearest first
       ble_survey.py inspect ADDRESS [--seconds 20]      services, characteristics and everything that can be read, as JSON

`scan` only listens. `inspect` connects to one device, reads, disconnects, and checks that it is free again. It refuses a device that is
connected already: another program uses it, and reading could disturb that. Needs `bluetoothctl` and `busctl`, and no special rights on
most desktops. The output contains addresses; remove them before you share it.
"""
import argparse
import json
import re
import subprocess
import sys
import time

DEVICE, SERVICE, CHARACTERISTIC = "org.bluez.Device1", "org.bluez.GattService1", "org.bluez.GattCharacteristic1"
KNOWN = {"00002a00": "device name", "00002a01": "appearance", "00002a19": "battery", "00002a24": "model number", "00002a25": "serial number",
         "00002a26": "firmware", "00002a27": "hardware", "00002a28": "software", "00002a29": "manufacturer"}
ESCAPES = {b"n": b"\n", b"t": b"\t", b"r": b"\r"}


def split_type(signature):
    """The first complete type of a D-Bus signature, and the rest."""
    if signature[0] == "a":
        element, rest = split_type(signature[1:])
        return "a" + element, rest
    if signature[0] in "({":
        depth = 0
        for at, sign in enumerate(signature):
            depth += (sign in "({") - (sign in ")}")
            if depth == 0:
                return signature[:at + 1], signature[at + 1:]
    return signature[0], signature[1:]


def parse(signature, words):
    """One value from the output of busctl. Its JSON output fails without a message for keys that are numbers, as in the maker's data."""
    if signature[0] == "a":
        element, count = signature[1:], int(next(words))
        if element == "y":
            return bytes(int(next(words)) for _ in range(count)).hex(" ")
        if element[0] == "{":
            key, value = split_type(element[1:-1])
            return {parse(key, words): parse(value, words) for _ in range(count)}
        return [parse(element, words) for _ in range(count)]
    if signature[0] == "(":
        members, rest = [], signature[1:-1]
        while rest:
            member, rest = split_type(rest)
            members.append(parse(member, words))
        return members
    word = next(words)
    if signature == "v":
        return parse(word, words)
    if signature in "sog":
        return re.sub(rb"\\([0-7]{3}|.)", lambda found: bytes([int(found[1], 8)]) if len(found[1]) == 3 else ESCAPES.get(found[1], found[1]), word[1:-1].encode()).decode("utf-8", "replace")
    return word == "true" if signature == "b" else float(word) if signature == "d" else int(word)


def call(path, interface, method, *arguments, timeout=25):
    done = subprocess.run(["busctl", "--system", f"--timeout={timeout}", "call", "org.bluez", path, interface, method, *arguments], capture_output=True, text=True)
    if done.returncode:
        raise RuntimeError(done.stderr.strip() or f"{method} failed")
    words = iter(re.findall(r'"(?:[^"\\]|\\.)*"|\S+', done.stdout))
    signature = next(words, None)
    return parse(signature, words) if signature else None


def objects():
    return call("/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects")


def summary(device):
    known = {"address": device["Address"], "name": device.get("Name"), "signal": device.get("RSSI"), "connected": device.get("Connected", False),
             "address type": device.get("AddressType"), "services": device.get("UUIDs", []),
             "maker's data": {f"{company:#06x}": data for company, data in device.get("ManufacturerData", {}).items()},
             "service data": device.get("ServiceData", {})}
    return {key: value for key, value in known.items() if value not in (None, [], {})}


def scan(options):
    # The search ends with the program that started it, so this one has to stay as long.
    subprocess.run(["bluetoothctl", "--timeout", str(options.seconds), "scan", "le"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
    found = [summary(entry[DEVICE]) for entry in objects().values() if DEVICE in entry]
    # Only devices that were heard now have a signal strength; a connected one is silent but present.
    found = sorted((device for device in found if "signal" in device or device["connected"]), key=lambda device: -device.get("signal", 0))
    if options.json:
        print(json.dumps(found, indent=2))
        return
    for device in found:
        print(f"{device['address']}  {device.get('signal', '?'):>4} dBm  {device.get('name', '(no name)')}{'  IN USE' if device['connected'] else ''}")
        for label in ("maker's data", "services"):
            if label in device:
                print(f"    {label}: {device[label]}")
    print(f"{len(found)} devices", file=sys.stderr)


def wait(path, name, wanted, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if objects().get(path, {}).get(DEVICE, {}).get(name, False) == wanted:
            return True
        time.sleep(0.3)
    return False


def inspect(options):
    address = options.address.upper()
    matching = [path for path, entry in objects().items() if entry.get(DEVICE, {}).get("Address") == address]
    if not matching:
        sys.exit(f"{address} is not known; run `scan` first, and keep the light switched on")
    path = matching[0]
    before = objects()[path][DEVICE]
    if before.get("Connected"):
        sys.exit(f"{address} is connected: another program uses it. Nothing was changed")
    result = {"device": summary(before), "services": []}
    try:
        call(path, DEVICE, "Connect", timeout=options.seconds)
        if not wait(path, "ServicesResolved", True, options.seconds):
            sys.exit("the device connected, but did not tell its services")
        tree = objects()
        for service in sorted(key for key, entry in tree.items() if key.startswith(path) and SERVICE in entry):
            characteristics = []
            for key in sorted(key for key, entry in tree.items() if key.startswith(service + "/") and CHARACTERISTIC in entry):
                about = tree[key][CHARACTERISTIC]
                entry = {"uuid": about["UUID"], "may": about.get("Flags", [])}
                if about.get("MTU"):
                    entry["mtu"] = about["MTU"]
                if "read" in entry["may"]:
                    try:
                        value = bytes.fromhex(call(key, CHARACTERISTIC, "ReadValue", "a{sv}", "0"))
                        entry["value"] = value.hex(" ")
                        if value and all(32 <= byte < 127 for byte in value.rstrip(b"\0")):
                            entry["text"] = value.rstrip(b"\0").decode()
                    except RuntimeError as error:
                        entry["not readable"] = str(error)
                if about["UUID"][:8] in KNOWN:
                    entry["standard"] = KNOWN[about["UUID"][:8]]
                characteristics.append(entry)
            result["services"].append({"uuid": tree[service][SERVICE]["UUID"], "characteristics": characteristics})
    except RuntimeError as error:
        result["problem"] = str(error)
    finally:
        # The connection belongs to the system service and would outlive this program.
        try:
            call(path, DEVICE, "Disconnect")
        except RuntimeError:
            pass
        result["released"] = wait(path, "Connected", False, 10)
    print(json.dumps(result, indent=2))
    sys.exit(0 if result["released"] and "problem" not in result else 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    scanning = commands.add_parser("scan")
    scanning.add_argument("--seconds", type=int, default=8)
    scanning.add_argument("--json", action="store_true")
    inspecting = commands.add_parser("inspect")
    inspecting.add_argument("address")
    inspecting.add_argument("--seconds", type=int, default=20)
    options = parser.parse_args()
    try:
        {"scan": scan, "inspect": inspect}[options.command](options)
    except RuntimeError as error:
        sys.exit(f"Bluetooth is not available: {error}")


if __name__ == "__main__":
    main()
