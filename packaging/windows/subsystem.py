"""Fails unless the exe is a GUI program (PE subsystem 2), so Windows opens no console window behind it."""
import struct
import sys

data = open(sys.argv[1], "rb").read(4096)
pe = struct.unpack_from("<I", data, 0x3C)[0]
subsystem = struct.unpack_from("<H", data, pe + 24 + 68)[0]
print(f"{sys.argv[1]}: subsystem {subsystem} ({'gui' if subsystem == 2 else 'console' if subsystem == 3 else 'other'})")
sys.exit(0 if subsystem == 2 else 1)
