#!/bin/sh
# A tile can reach Pitwall only through the public SDK (and test harness).
set -eu
cd "$(dirname "$0")/.."
cargo metadata --no-deps --format-version 1 | python3 -c '
import json,sys
packages=json.load(sys.stdin)["packages"]
for package in packages:
    for dep in package["dependencies"]:
        name=dep["name"]
        if name.startswith("pitwall-") and name not in ("pitwall-extension", "pitwall-extension-test"):
            sys.exit("private Pitwall dependency: " + name)
        if name == "pitwall-extension-test" and dep["kind"] != "dev":
            sys.exit("test harness must be a dev dependency")
'
