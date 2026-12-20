#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
set -eu
# Same free linker as tests/integration.rs, no proprietary iOS SDK.
curl -fsSL --retry 3 https://github.com/touchHLE/common-3.0-sdk/releases/download/v0.3.7/common-3.0.sdk-linux-x86_64.tar.gz | tar xz
mkdir Green.app
clang -target armv6-apple-ios3.0 -fno-stack-protector -c android/smoke/green.m -o green.o
clang -target armv6-apple-ios3.0 -c n72/mediatest/start.s -o start.o
common-3.0.sdk/usr/bin/ld -arch armv6 -ios_version_min 3.0 -pagezero_size 0x4000000 \
  -no_pie -undefined dynamic_lookup -o Green.app/Green start.o green.o
file Green.app/Green | grep -i arm
python3 - <<'PY'
import plistlib
with open("Green.app/Info.plist", "wb") as out:
    plistlib.dump(dict(CFBundleIdentifier="org.touchhle.green", CFBundleVersion="1",
                       CFBundleExecutable="Green", CFBundleName="Green",
                       CFBundleDisplayName="Green", CFBundlePackageType="APPL"), out)
PY
