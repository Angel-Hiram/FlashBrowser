"""Check a built Flash Browser portable folder against the pinned print changes."""
import hashlib
import struct
import sys
from pathlib import Path

import pefile

root = Path(sys.argv[1])
expected = Path(__file__).resolve().parents[1] / 'assets/chrome-dll.sha256'
path = root / 'Browser/87.0.4280.141/chrome.dll'
data = path.read_bytes()
assert hashlib.sha256(data).hexdigest() == expected.read_text().strip()
with pefile.PE(str(path), fast_load=True) as pe:
    assert pe.FILE_HEADER.Machine in (0x14c, 0x8664)
    is64 = pe.FILE_HEADER.Machine == 0x8664
    pos = pe.get_offset_from_rva(0x45942a0 if is64 else 0x3d8901c)
    assert data[pos] == 0xeb
    ret = pos + 2 + data[pos+1]
    assert data.startswith(bytes.fromhex('4883c4285f5ec3' if is64 else '5e5f5dc20400'),ret)
    for modifiers, action in [(4,35003),(6,35007)]:
        assert struct.pack('<III',80,modifiers,action) not in data
    for key, modifiers, action in [(79,4,40000),(82,4,33002),(46,6,40013)]:
        assert struct.pack('<III',key,modifiers,action) in data
print('Verified both print shortcuts, adjacent commands and window.print return path')
