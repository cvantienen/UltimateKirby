import struct


def nro_fixture(payload: bytes = b"fixture") -> bytes:
    header = bytearray(0x80)
    struct.pack_into("<4sIII", header, 0x10, b"NRO0", 0, 0x82 + len(payload), 0)
    struct.pack_into("<6I", header, 0x20, 0, 0x80, 0x80, 2, 0x82, len(payload))
    return bytes(header) + b"RO" + payload
