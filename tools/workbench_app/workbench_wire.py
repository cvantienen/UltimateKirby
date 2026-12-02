"""Bounded unified UDP codecs matching core unified_udp and native lan_udp."""
import math
import struct

SWITCH_PORT = 4244
DESKTOP_PORT = 4245
CHUNK = 1024
MAX_MESSAGE = 512 * 1024 + 8192
MAX_CHUNKS = (MAX_MESSAGE + CHUNK - 1) // CHUNK
TEXT_MAX = 256 * 1024


def text_ack(session, report, part):
    return struct.pack('<4sBBBBQQHH', b'ASLA', 2, 0, 0, 0, session, report, part, 0)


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
    if magic == b'ASLG':
        if len(data) < 36:
            raise ValueError('Short log header')
        version, flags, length, text_length, session, sequence, dropped = struct.unpack_from('<4H3Q', data, 4)
        if version == 2:
            if len(data) < 56 or flags or any(data[52:56]):
                raise ValueError('Invalid reliable text header')
            report_length, part, parts, recording = struct.unpack_from('<IHHQ', data, 36)
            if (report_length > TEXT_MAX or parts != max(1, (report_length + CHUNK - 1) // CHUNK)
                    or not 0 <= part < parts or text_length != min(CHUNK, report_length - part * CHUNK)
                    or length != len(data) or length != 56 + text_length or not recording):
                raise ValueError('Invalid reliable text chunk')
            result = dict(family='ASLG', session=session, sequence=sequence, dropped=dropped,
                          version=2, report_length=report_length, part=part, parts=parts,
                          recording=recording, payload=data[56:])
        else:
            if version != 1 or flags & ~1 or length != len(data) or text_length > 1024 or length != 36 + text_length:
                raise ValueError('Invalid log framing')
            result = dict(family='ASLG', session=session, sequence=sequence, dropped=dropped,
                          truncated=bool(flags), text=data[36:].decode('utf-8'))
    elif magic == b'ASRQ':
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
    elif magic == b'ASDT':
        if len(data) < 112 or data[4:6] not in (b'\x01\0', b'\x02\0') or struct.unpack_from('!H', data, 6)[0] != len(data) - 24:
            raise ValueError('Invalid detail envelope')
        session, sequence = struct.unpack_from('!QQ', data, 8)
        version, group, inner_session, inner_sequence, sample_us, object_id, category, kind, dropped, valid = struct.unpack_from('<HHQQQIIiQQ', data, 24)
        if version != 2 or group > 29 or (session, sequence) != (inner_session, inner_sequence):
            raise ValueError('Invalid detail identity')
        if len(data) != 112 + valid.bit_count() * 8 or any(data[-32:]):
            raise ValueError('Invalid sparse detail framing')
        words = iter(struct.unpack_from('<' + 'Q' * valid.bit_count(), data, 80))
        raw = [next(words) if valid & (1 << index) else None for index in range(64)]
        result = dict(family='ASDT', session=session, sequence=sequence, sample_us=sample_us,
                      object_id=str(object_id), category=category, kind=kind, group=group,
                      dropped=dropped, raw_values=raw, values={},
                      sequence_scope='dedicated' if data[4] == 2 else 'legacy_shared')
    elif magic in (b'ASMS', b'ASCT', b'ASOB'):
        version = 2 if magic == b'ASOB' else 1
        size = 104 if magic == b'ASOB' else 64
        if len(data) != size or data[4:8] != bytes((version, 2, 0, 0)):
            raise ValueError('Invalid directional framing')
        session, sequence = struct.unpack_from('!QQ', data, 8)
        result = dict(family=magic.decode('ascii'), session=session, sequence=sequence)
        if magic == b'ASMS':
            timestamp, ack, echoed, received, value = struct.unpack_from('!5Q', data, 24)
            result.update(timestamp=timestamp, ack=ack, echoed=echoed, received=received, value=value)
        elif magic == b'ASCT':
            age_us, available, ready_go, result_mode, count, stage = struct.unpack_from('!QIIIIi', data, 24)
            if available > 1 or ready_go > 1 or result_mode > 1 or count > 8 or any(data[52:]):
                raise ValueError('Invalid context')
            result.update(object_id='context', group='context', category='context', kind=stage,
                          age_us=age_us, values=dict(available=bool(available), ready_go=bool(ready_go),
                          result_mode=bool(result_mode), fighter_entry_count=count, stage_identifier=stage))
        else:
            age_us, entry, object_id, kind, status, situation = struct.unpack_from('!QIIiii', data, 24)
            x, y, facing, damage, frame = struct.unpack_from('!5f', data, 52)
            motion, stocks, vx, vy = struct.unpack_from('!QIff', data, 72)
            if entry >= 8 or not all(math.isfinite(v) for v in (x, y, facing, damage, frame, vx, vy)) or damage < 0 or frame < 0 or any(data[92:]):
                raise ValueError('Invalid fighter observation')
            result.update(object_id=str(object_id), group='fighter', category='fighter', kind=kind,
                          age_us=age_us, values=dict(player_entry_identifier=entry, status=status,
                          situation=situation, position_x=x, position_y=y, facing=facing,
                          damage_percent=damage, motion_frame=frame, motion=str(motion),
                          remaining_stocks=None if stocks == 0xffffffff else stocks, velocity_x=vx, velocity_y=vy))
    else:
        raise ValueError('Unknown datagram family')
    if not result['session'] or not result['sequence']:
        raise ValueError('Zero packet identity')
    return result
