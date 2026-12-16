#!/usr/bin/env python3
"""Puts the example driver into a ScreenGlow source tree, the way a contribution would do it.

Usage: install.py TREE

Use a scratch copy of ScreenGlow. The script shows that a driver needs its own files and three small changes:
the module, the registration, and here one feature of a library. It stops if the tree looks different.
"""
import pathlib
import re
import sys


def replace(path, old, new):
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: expected exactly one {old.strip()!r}; this tree differs from the reviewed revision")
    path.write_text(text.replace(old, new))
    print(f"changed {path}")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    here, crate = pathlib.Path(__file__).resolve().parent, pathlib.Path(sys.argv[1]) / "crates/screenglow-devices"
    if (crate / "src/candela").exists():
        sys.exit("the example is already installed")

    # 1. The driver. Inside the crate its interface is `crate`, and its modules are its own.
    (crate / "src/candela").mkdir()
    driver = (here / "src/driver.rs").read_text()
    driver = driver.replace("use screenglow_devices::{", "use crate::{").replace("use crate::protocol::", "use self::protocol::")
    driver = driver.replace("\nuse std::collections::HashMap;", "\nmod protocol;\n\nuse std::collections::HashMap;", 1)
    (crate / "src/candela/mod.rs").write_text(driver)
    # ScreenGlow refuses items that are public without being reachable.
    protocol = re.sub(r"(?m)^( *)pub (?=const|enum|fn|struct)", r"\1pub(super) ", (here / "src/protocol.rs").read_text())
    (crate / "src/candela/protocol.rs").write_text(protocol)
    print(f"added {crate / 'src/candela'}")

    # 2. The module.
    replace(crate / "src/lib.rs", "mod api;\n", "mod api;\npub mod candela;\n")

    # 3. The registration: the only place that lists drivers.
    replace(crate / "src/registry.rs", "    let mut registry = DriverRegistry::new();\n    registry\n",
            "    let mut registry = DriverRegistry::new();\n"
            "    registry\n        .register(crate::candela::CandelaDriver::default())\n"
            '        .expect("built-in driver identifiers are valid and unique");\n    registry\n')

    # 4. Only because this driver needs sockets of Tokio.
    replace(crate / "Cargo.toml", "tokio.workspace = true\n", 'tokio = { workspace = true, features = ["net"] }\n')


if __name__ == "__main__":
    main()
