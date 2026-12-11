"""Bounded unified UDP codecs matching core unified_udp and native lan_udp."""
import struct

SWITCH_PORT = 4244
DESKTOP_PORT = 4245
CHUNK = 1024
MAX_MESSAGE = 512 * 1024 + 8192
MAX_CHUNKS = (MAX_MESSAGE + CHUNK - 1) // CHUNK


def heartbeat(session, sequence, timestamp, ack=0, echoed=0, received=0):
    return struct.pack('!4sBBBB7Q', b'ASMS', 1, 1, 0, 0,
                       session, sequence, timestamp, ack, echoed, received, 0)


def editor_packet(kind, session, transaction, index, total, payload=b''):
    return struct.pack('!4sBBBBQQHH', b'ASRQ', 1, kind, 0, 0,
                       session, transaction, index, total) + payload


def decode(data):
    if not 8 <= len(data) <= 1200:
        raise ValueError('Invalid datagram size')
    magic = data[:4]
    if magic == b'ASRQ':
        if not 28 <= len(data) <= 28 + CHUNK or data[4] != 1 or data[6:8] != b'\0\0':
            raise ValueError('Invalid editor framing')
        kind = data[5]
        session, transaction, index, total = struct.unpack_from('!QQHH', data, 8)
        payload = data[28:]
        if not transaction or kind not in (1, 2, 3, 4) or not 0 <= index < total <= MAX_CHUNKS:
            raise ValueError('Invalid editor chunk')
        if bool(payload) != (kind in (1, 3)):
            raise ValueError('Invalid editor payload')
        result = dict(family='ASRQ', session=session, sequence=transaction, kind=kind,
                      index=index, total=total, payload=payload)
    elif magic == b'ASMS':
        if len(data) != 64 or data[4:8] != bytes((1, 2, 0, 0)):
            raise ValueError('Invalid directional framing')
        session, sequence, timestamp, ack, echoed, received, value = struct.unpack_from('!7Q', data, 8)
        result = dict(family='ASMS', session=session, sequence=sequence,
                      timestamp=timestamp, ack=ack, echoed=echoed, received=received, value=value)
    else:
        raise ValueError('Unknown datagram family')
    if not result['session'] or not result['sequence']:
        raise ValueError('Zero packet identity')
    return result
