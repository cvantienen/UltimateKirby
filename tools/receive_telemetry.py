"""Receive read-only KBTM telemetry over a trusted LAN or inspect a local archive."""
import argparse
import gzip
import zlib
from contextlib import ExitStack
from pathlib import Path
import socket
import struct
import time
from typing import NamedTuple

from lan_network import private_ipv4, require_direct_lan_route

HEADER = struct.Struct('<4sBBHIQQQQQQ')
MAX_PAYLOAD = 524288
HELLO, FRAME, END, HEARTBEAT, SCENE, MENU = range(1, 7)
SCENE_DATA = struct.Struct('<BBBBIII')
SCENE_EXTRA = struct.Struct('<4B8II32s')
SCENE_SIZES = (SCENE_DATA.size, SCENE_DATA.size + SCENE_EXTRA.size)
SCENE_STATUS = ('current', 'mode unavailable', 'mode not initialized', 'phase stale or missing', 'manager unavailable')
MENU_DATA = struct.Struct('<BBHi')
PHASES = ('Unknown', 'Idle (not Ready-Go)', 'Playing', 'Results')
MODE_CONTEXTS = {
    0x01000000: 'Menu hub', 0x02010000: 'Smash', 0x04040000: 'Training',
    0x04010000: 'Classic Mode', 0x04020100: 'Century Smash',
    0x04020200: 'All-Star Smash', 0x04020300: 'Cruel Smash',
    0x04030100: 'Home-Run Contest (Solo)', 0x04030200: 'Home-Run Contest (Co-op)',
    0x04030300: 'Home-Run Contest (Versus)',
    # The Solo word persists on return to Solo / Co-op. Neither word identifies the page.
    0x07010100: 'Quickplay', 0x07010101: 'Quickplay', 0x07010102: 'Quickplay',
    0x07010200: 'Battle Arena', 0x07020000: 'Spectate',
}
CONTEXT_WORDS = (None, 0x01000000, 0x02010000, 0x04010000, 0x04020100, 0x04020200,
                 0x04020300, 0x04030100, 0x04030200, 0x04030300, 0x04040000, 0x07010100, 0x07010200,
                 0x07020000)
PAGES = ('Ledge', 'Buttons', 'Assists', 'Fighter', 'Style', 'TCP', 'Diagnostics')


def decode_scene(payload):
    if len(payload) not in SCENE_SIZES:
        raise ValueError('Invalid scene size')
    phase, training, initialized, melee, mode, valid, buttons = SCENE_DATA.unpack_from(payload)
    extra = {}
    if len(payload) > SCENE_DATA.size:
        version, selected, connected, status, *pads, sequence, raw = SCENE_EXTRA.unpack_from(payload, SCENE_DATA.size)
        context_id, status = divmod(status, 16)
        name = raw.rstrip(b'\0')
        if (version != 1 or selected >= 8 or status >= len(SCENE_STATUS) or context_id >= len(CONTEXT_WORDS)
                or bool(connected & (1 << selected)) != bool(valid & 2) or buttons != pads[selected]
                or any(mask and not connected & (1 << i) for i, mask in enumerate(pads))
                or bool(sequence) != bool(name) or name and not name.replace(b'_', b'a').isalnum()):
            raise ValueError('Invalid extended scene telemetry')
        extra = dict(native_context_id=context_id, selected_player=selected, controller_buttons=[mask if connected & (1 << i) else None
                     for i, mask in enumerate(pads)], observation_status=SCENE_STATUS[status],
                     last_menu_module=name.decode('ascii') or None, module_sequence=sequence)
    if phase >= len(PHASES) or training not in (0, 1, 255) or initialized not in (0, 1, 255) or valid & ~7:
        raise ValueError('Invalid scene telemetry')
    context = MODE_CONTEXTS.get(mode) if valid & 1 and initialized == 1 else None
    if phase in (2, 3) and (context in ('Menu hub', 'Quickplay') or (training != 255 and context and (context == 'Training') != bool(training))):
        context = None
    # Earlier readers emitted zero for modes added to the dictionary later.
    legacy_unknown = mode in (0x07010102, 0x07020000) and extra.get('native_context_id') == 0
    if extra and not legacy_unknown and MODE_CONTEXTS.get(CONTEXT_WORDS[context_id]) != context:
        raise ValueError('Inconsistent native scene context')
    category = ('results' if phase == 3 else 'training' if phase == 2 and training == 1 else
                'spectating' if phase == 2 and context == 'Spectate' else
                'playing' if phase == 2 else 'menu' if context and phase in (0, 1) else 'unknown')
    return dict(phase=PHASES[phase], match_class=category, context=context, training=None if training == 255 else bool(training),
                initialized=bool(initialized) if valid & 1 and initialized != 255 else None,
                melee=melee if valid & 1 else None, mode=mode if valid & 1 else None,
                valid=valid, buttons=buttons if valid & 2 else None, **extra)


def decode_menu(payload):
    visible, page, reserved, fighter = MENU_DATA.unpack(payload)
    if visible > 1 or (page >= len(PAGES) and page != 255) or reserved or fighter < -1:
        raise ValueError('Invalid Kirby Assist menu telemetry')
    return dict(visible=bool(visible), page=None if page == 255 else PAGES[page],
                fighter_kind=None if fighter == -1 else fighter)


def validate_frame(data, generation, full):
    # Only fixed offsets are needed on the hot path. The record begins at byte 256.
    if (len(data) < 297 or data[:8] != b'KBRYREC\0'
            or struct.unpack_from('<HHB', data, 8) != (9, 256, 1)
            or data[14] != 6 or data[13] & 16 or data[120]
            or struct.unpack_from('<QQQ', data, 32) != (generation, 1, len(data))
            or struct.unpack_from('<IQ', data, 256) != (len(data) - 256, generation)
            or data[288] & 48 != 16):
        raise ValueError('Expected one v9 Continued record with a validated counter')
    if full:
        from workbench_app.workbench_battle import decode
        decode(data)


class Envelope(NamedTuple):
    header: bytes
    kind: int
    session: int
    sequence: int
    generation: int
    elapsed_us: int
    dropped: int
    failures: int
    payload: bytes


class IncompleteStream(ValueError):
    """The transport closed before the next complete envelope."""


def envelopes(stream, *, full=False, archive=None):
    """Validate a single session from a buffered TCP stream or KBTM file."""
    session = None
    sequence = dropped = failures = elapsed = 0
    while header := stream.read(HEADER.size):
        if len(header) != HEADER.size:
            raise IncompleteStream('Truncated telemetry header')
        magic, version, kind, reserved, size, sid, seq, gen, us, lost, failed = HEADER.unpack(header)
        if (magic != b'KBTM' or version != 1 or reserved or size > MAX_PAYLOAD
                or not sid or (kind in (FRAME, END) and not gen)
                or kind not in (HELLO, FRAME, END, HEARTBEAT, SCENE, MENU)
                or (kind == SCENE and (gen or size not in SCENE_SIZES))
                or (kind == MENU and (gen or size != MENU_DATA.size))
                or (kind in (HELLO, HEARTBEAT) and (size or gen))
                or (kind == END and size > 1) or (kind == FRAME and size < 297)):
            raise ValueError('Invalid telemetry header')
        if ((kind == HELLO) != (session is None) or seq != sequence
                or (session is not None and sid != session)
                or us < elapsed or lost < dropped or failed < failures):
            raise ValueError('Invalid telemetry session, sequence or counters')
        payload = stream.read(size)
        if len(payload) != size:
            raise IncompleteStream('Truncated telemetry payload')
        if kind == FRAME:
            validate_frame(payload, gen, full)
        elif kind == SCENE:
            decode_scene(payload)
        elif kind == MENU:
            decode_menu(payload)
        session, sequence, elapsed, dropped, failures = sid, seq + 1, us, lost, failed
        if archive is not None:
            archive.write(header + payload)
        yield Envelope(header, kind, sid, seq, gen, us, lost, failed, payload)
    if session is None:
        raise IncompleteStream('Missing hello')


def receive(stream, archive=None, *, full=False, extract=None):
    """Read a blocking buffered stream; retain only the current envelope."""
    previous_scene = None
    frames = total = dropped = failures = 0
    start = last = time.monotonic()
    for _, kind, sid, seq, gen, us, lost, failed, payload in envelopes(stream, full=full, archive=archive):
        if kind == FRAME:
            frames += 1
            if frames == 1:
                print(f'First frame: seq={seq} generation={gen}', flush=True)
            if seq == extract:
                return payload
        elif kind == SCENE and payload != previous_scene:
            previous_scene = payload
            print(f'seq={seq} elapsed_us={us} scene={decode_scene(payload)}', flush=True)
        elif kind == MENU:
            menu = decode_menu(payload)
            page = (menu['page'] or 'unknown page') if menu['visible'] else 'hidden'
            fighter = menu['fighter_kind'] if menu['fighter_kind'] is not None else 'unknown'
            print(f'seq={seq} elapsed_us={us} Kirby Assist overlay={page} fighter_kind={fighter}', flush=True)
        dropped, failures = lost, failed
        total += HEADER.size + len(payload)
        now = time.monotonic()
        if kind in (HELLO, END) or now - last >= 1:
            winner = f' end winner_mask={payload.hex() or "unknown"}' if kind == END else ''
            print(f'session={sid} seq={seq} generation={gen} elapsed_us={us} frames={frames} '
                  f'fps={frames / max(now - start, 1e-6):.1f} bytes={total} dropped={lost} '
                  f'native_failures={failed}{winner}', flush=True)
            last = now
    if extract is not None:
        raise ValueError('Missing hello or requested frame')
    print(f'Closed: frames={frames} bytes={total} dropped={dropped} native_failures={failures}')


def open_recording(path, mode):
    """Keep the envelope bytes intact, including repeated samples and timing."""
    if path.suffix.lower() == '.gz':
        return gzip.open(path, mode, compresslevel=1)
    return path.open(mode)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('host', nargs='?', type=private_ipv4, help='Switch LAN IPv4 address')
    source.add_argument('--replay', type=Path, help='Read a local KBTM archive instead')
    parser.add_argument('--archive', type=Path, help='Create a new local KBTM archive')
    parser.add_argument('--validate', action='store_true', help='Fully decode each frame (slower)')
    parser.add_argument('--extract', type=int, metavar='SEQ', help='Replay to frame SEQ and create frame-SEQ.bin')
    parser.add_argument('--jsonl', action='store_true', help='Stream named events to stdout instead of statistics')
    args = parser.parse_args()
    if args.jsonl and args.extract is not None:
        parser.error('--jsonl cannot be combined with --extract')
    if (args.archive and args.replay) or (args.extract is not None and not args.replay):
        parser.error('Use --archive with a host or --extract with --replay')
    try:
        with ExitStack() as stack:
            if args.replay:
                stream = stack.enter_context(open_recording(args.replay, 'rb'))
            else:
                require_direct_lan_route(args.host)
                sock = stack.enter_context(socket.create_connection((args.host, 42420), timeout=10))
                stream = stack.enter_context(sock.makefile('rb', buffering=65536))
            archive = stack.enter_context(open_recording(args.archive, 'xb')) if args.archive else None
            if args.jsonl:
                import json
                from telemetry_fields import named_events
                for event in named_events(envelopes(stream, archive=archive)):
                    print(json.dumps(event, allow_nan=False, separators=(',', ':')), flush=True)
                return
            frame = receive(stream, archive, full=args.validate, extract=args.extract)
            if frame is not None:
                with Path(f'frame-{args.extract}.bin').open('xb') as out:
                    out.write(frame)
    except KeyboardInterrupt:
        parser.exit(130, 'Stopped.\n')
    except (OSError, EOFError, zlib.error, ValueError, RuntimeError, struct.error) as error:
        parser.exit(1, f'Telemetry: {error}\n')


if __name__ == '__main__':
    main()
