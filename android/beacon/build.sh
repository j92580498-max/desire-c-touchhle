#!/bin/bash
# SPDX-License-Identifier: MPL-2.0
set -eu
# Same free linker as tests/integration.rs, no proprietary iOS SDK.
curl -fsSL --retry 3 https://github.com/touchHLE/common-3.0-sdk/releases/download/v0.3.7/common-3.0.sdk-linux-x86_64.tar.gz | tar xz
mkdir Beacon.app
clang -target armv6-apple-ios3.0 -O1 -fno-objc-exceptions -fno-stack-protector -c android/beacon/main.m -o beacon.o
clang -target armv6-apple-ios3.0 -c n72/mediatest/start.s -o start.o
common-3.0.sdk/usr/bin/ld -arch armv6 -ios_version_min 3.0 -pagezero_size 0x10000 \
  -no_pie -undefined dynamic_lookup -o Beacon.app/Beacon start.o beacon.o
file Beacon.app/Beacon | grep -i arm
python3 - <<'PY'
import plistlib
with open("Beacon.app/Info.plist", "wb") as out:
    plistlib.dump(dict(CFBundleIdentifier="org.touchhle.beacon", CFBundleVersion="1",
                       CFBundleExecutable="Beacon", CFBundleName="Beacon",
                       CFBundleDisplayName="Beacon", CFBundlePackageType="APPL"), out)
PY
mkdir -p Payload
mv Beacon.app Payload/
zip -qr Beacon.ipa Payload
