"""Generate synthetic Win32 LE fixtures with the Python standard library."""
from pathlib import Path
from struct import pack
import lzma

root = Path(__file__).parent / "data"
region = b"RGN0" + pack("<I6f", 3, 0, 0, 2, 0, 0, 3)
stream = lzma.compress(region, format=lzma.FORMAT_ALONE, preset=6)
compressed = b"\0" + stream[:5] + stream[13:]
toc = pack("<4I", 1, 1, 0xb34100d8, 2)
for frame, size, offset in [(1, len(compressed), 3), (2, len(region), 3+len(compressed))]:
    toc += pack("<6I28x", 4, frame, 1, len(region), size, offset)
(root / "Resource.toc").write_bytes(toc)
(root / "Resource1.pak").write_bytes(b"pad"+compressed+region)
dds = bytearray(128)
dds[:24] = pack("<4s5I", b"DDS ", 124, 0x81007, 4, 4, 16)
dds[36:40] = pack("<HH", 3, 2)
dds[76:88] = pack("<II4s", 32, 4, b"DXT3")
dds[108:112] = pack("<I", 0x1000)
(root / "red.dds").write_bytes(dds + b"\xff"*8 + pack("<HHI", 0xf800, 0, 0))
