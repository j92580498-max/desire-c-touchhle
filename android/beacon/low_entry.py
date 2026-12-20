# SPDX-License-Identifier: MPL-2.0
"""Place a small ARM entry routine in Beacon's unused header padding.

The SDK linker rounds the first segment to 16 KiB and aligns the program
above 32 KiB even for ARMv6. The test entry performs a PC-relative load
from writable data and branches to the original start routine. Only used
when constructing our own unsigned test fixture.
"""
from pathlib import Path
from struct import pack_into, unpack_from

path = Path("Beacon.app/Beacon")
image = bytearray(path.read_bytes())
magic, cpu, subtype, kind, count, cmdsize, _ = unpack_from("<7I", image)
assert (magic, cpu, subtype, kind) == (0xfeedface, 12, 6, 2)
pos = 28
for _ in range(count):
    cmd, size = unpack_from("<II", image, pos)
    if cmd == 1:
        name, addr, extent, offset, length = unpack_from("<16s4I", image, pos + 8)
        if name.rstrip(b"\\0") == b"__TEXT":
            assert offset == 0 and addr == 0x4000
            section = pos + 56
            assert image[section:section+7] == b"__text\\0"
            code, nbytes, filepos = unpack_from("<3I", image, section+32)
            assert code == addr + filepos and code >= 0x8000
            entry = addr + 4096
            assert 28+cmdsize <= 4096 and not any(image[4096:filepos])
            pack_into("<3I", image, section+32, entry, nbytes+code-entry, 4096)
        if name.rstrip(b"\\0") == b"__DATA":
            data = addr
    if cmd == 5:  # LC_UNIXTHREAD, ARM_THREAD_STATE
        assert unpack_from("<II", image, pos+8) == (1, 17)
        pc = pos + 16 + 15*4
    pos += size
old = unpack_from("<I", image, pc)[0]
assert old == code and old % 4 == 0
# ldr ip,[pc,#8] / add ip,pc,ip / ldr ip,[ip] / b start / relative literal
pack_into("<5I", image, 4096, 0xe59fc008, 0xe08fc00c, 0xe59cc000,
          0xea000000 | ((old-entry-20)//4), data-entry-12)
pack_into("<I", image, pc, entry)
path.write_bytes(image)
print(f"Beacon test entry {entry:#x}, original start {old:#x}")
