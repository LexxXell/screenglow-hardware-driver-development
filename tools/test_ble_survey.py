#!/usr/bin/env python3
"""Tests ble_survey.py against a Bluetooth service played on a private message bus. No radio and no real device is involved.

Needs dbus-daemon, bluetoothctl, busctl and the Python package gi (PyGObject).
"""
import json
import os
import pathlib
import subprocess
import sys
import threading

from gi.repository import Gio, GLib

LIGHT, BUSY = "/org/bluez/hci0/dev_02_00_00_00_00_0A", "/org/bluez/hci0/dev_02_00_00_00_00_0B"
XML = """<node>
<interface name="org.freedesktop.DBus.ObjectManager"><method name="GetManagedObjects"><arg type="a{oa{sa{sv}}}" direction="out"/></method></interface>
<interface name="org.bluez.Adapter1"><method name="StartDiscovery"/><method name="StopDiscovery"/><method name="SetDiscoveryFilter"><arg type="a{sv}" direction="in"/></method></interface>
<interface name="org.bluez.Device1"><method name="Connect"/><method name="Disconnect"/></interface>
<interface name="org.bluez.GattCharacteristic1"><method name="ReadValue"><arg type="a{sv}" direction="in"/><arg type="ay" direction="out"/></method>
<method name="WriteValue"><arg type="ay" direction="in"/><arg type="a{sv}" direction="in"/></method></interface></node>"""
state = {"connected": False, "calls": []}


def uuid(short):
    return f"0000{short}-0000-1000-8000-00805f9b34fb"


def tree():
    v = GLib.Variant
    device = lambda address, name, connected: {"Address": v("s", address), "Name": v("s", name), "AddressType": v("s", "public"), "RSSI": v("n", -48), "Connected": v("b", connected),
                                                "ServicesResolved": v("b", connected), "Adapter": v("o", "/org/bluez/hci0"), "UUIDs": v("as", [uuid("180a")]), "ManufacturerData": v("a{qv}", {0xFFFF: v("ay", b"\x01\x1e")})}
    found = {"/org/bluez/hci0": {"org.bluez.Adapter1": {"Address": v("s", "02:00:00:00:00:01"), "Powered": v("b", True), "Discovering": v("b", False)}},
             LIGHT: {"org.bluez.Device1": device("02:00:00:00:00:0A", "Test light", state["connected"])}, BUSY: {"org.bluez.Device1": device("02:00:00:00:00:0B", 'Used "Küche" \\ 1', True)}}
    if state["connected"]:
        found[LIGHT + "/service0001"] = {"org.bluez.GattService1": {"UUID": v("s", uuid("180a")), "Primary": v("b", True)}}
        for number, short, flags in ((1, "2a24", ["read"]), (2, "fff1", ["write-without-response"]), (3, "fff2", ["read", "notify"])):
            found[f"{LIGHT}/service0001/char000{number}"] = {"org.bluez.GattCharacteristic1": {"UUID": v("s", uuid(short)), "Flags": v("as", flags)}}
    return found


def handle(connection, sender, path, interface, method, parameters, invocation):
    state["calls"].append((path.rsplit("/", 1)[-1], method))
    if method == "GetManagedObjects":
        invocation.return_value(GLib.Variant("(a{oa{sa{sv}}})", (tree(),)))
    elif method in ("Connect", "Disconnect"):
        state["connected"] = method == "Connect"
        invocation.return_value(None)
    elif method == "ReadValue" and path.endswith("char0001"):
        invocation.return_value(GLib.Variant("(ay)", (b"LB-30\0",)))
    elif method == "ReadValue":
        invocation.return_dbus_error("org.bluez.Error.NotPermitted", "Read not permitted")
    else:
        invocation.return_value(None)


def serve(address):
    bus = Gio.DBusConnection.new_for_address_sync(address, Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    node = Gio.DBusNodeInfo.new_for_xml(XML)
    places = {"/": [0], "/org/bluez/hci0": [1], LIGHT: [2], BUSY: [2], **{f"{LIGHT}/service0001/char000{number}": [3] for number in (1, 2, 3)}}
    for path, interfaces in places.items():
        for index in interfaces:
            bus.register_object(path, node.interfaces[index], handle, None, None)
    Gio.bus_own_name_on_connection(bus, "org.bluez", Gio.BusNameOwnerFlags.NONE, None, None)
    threading.Thread(target=GLib.MainLoop().run, daemon=True).start()


def main():
    daemon = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address=1"], stdout=subprocess.PIPE, text=True)
    try:
        address = daemon.stdout.readline().strip()
        serve(address)
        tool = pathlib.Path(__file__).with_name("ble_survey.py")
        run = lambda *arguments: subprocess.run([sys.executable, tool, *arguments], capture_output=True, text=True, env={**os.environ, "DBUS_SYSTEM_BUS_ADDRESS": address})

        found = json.loads(run("scan", "--seconds", "1", "--json").stdout)
        assert [device["name"] for device in found] == ["Test light", 'Used "Küche" \\ 1'], found
        assert found[0]["maker's data"] == {"0xffff": "01 1e"}, found[0]

        # Names are chosen by people and contain anything; a wrong end of one would shift everything behind it.
        done = run("inspect", "02:00:00:00:00:0a")
        result = json.loads(done.stdout)
        model, command, report = result["services"][0]["characteristics"]
        assert (model["text"], model["standard"]) == ("LB-30", "model number"), model
        assert command["may"] == ["write-without-response"] and "value" not in command, command
        assert "not permitted" in report["not readable"].lower(), report
        assert done.returncode == 0 and result["released"] and not state["connected"], done

        calls = [call for call in state["calls"] if call[0].startswith("dev_02_00_00_00_00_0B")]
        refused = run("inspect", "02:00:00:00:00:0B")
        assert refused.returncode == 1 and "another program" in refused.stderr, refused
        assert calls == [call for call in state["calls"] if call[0].startswith("dev_02_00_00_00_00_0B")], "a light in use is left alone"
        assert "scan" in run("inspect", "02:00:00:00:00:0C").stderr
        assert not any(method == "WriteValue" for _, method in state["calls"]), "nothing was ever written"
        print("ok: lists, inspects without writing, releases, and leaves a light in use alone")
    finally:
        daemon.terminate()


if __name__ == "__main__":
    main()
