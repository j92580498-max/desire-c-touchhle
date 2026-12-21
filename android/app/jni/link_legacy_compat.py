# SPDX-License-Identifier: MPL-2.0
"""Declare the compatibility library as a direct dependency for Android 2.3."""
from pathlib import Path
import sys

try:
    import lief
except ImportError:
    sys.exit("Install LIEF for the ARMv7 build: python -m pip install lief==0.15.1")


def add_compat_dependency(path):
    binary = lief.ELF.parse(str(path))
    if binary is None:
        raise ValueError(f"Unable to read ELF library: {path}")
    compat = "libtouchhle_legacy_compat.so"
    if compat not in binary.libraries:
        binary.add_library(compat)
        temporary = path.with_suffix(".so.tmp")
        binary.write(str(temporary))
        temporary.replace(path)


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    for library in ("libc++_shared.so", "libSDL2.so", "libtouchHLE.so"):
        add_compat_dependency(directory / library)
