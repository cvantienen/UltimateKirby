"""Named, JSON-compatible views of validated KBTM envelopes."""
from pathlib import Path

from workbench_app.workbench_battle import QUERY_SCHEMA, decode, vocabulary

KINDS = (None, 'hello', 'frame', 'end', 'heartbeat', 'scene', 'overlay')
TYPES = (None, 'bool', 'i32', 'u64', 'f32')


def field_map():
    from receive_telemetry import MODE_CONTEXTS, PAGES, PHASES, SCENE_STATUS, SCENE_SIZES
    return dict(version=1, phases=PHASES, overlay_pages=PAGES, mode_contexts=MODE_CONTEXTS,
                scene_sizes=SCENE_SIZES, scene_status=SCENE_STATUS,
                queries={str(key): dict(name=name, type=TYPES[kind], since=version, arguments=args)
                         for key, (name, kind, version, args) in QUERY_SCHEMA.items()})


def named_events(packets):
    """Yield one event per envelope, without merging observations from different ticks."""
    from receive_telemetry import HELLO, FRAME, END, SCENE, MENU, decode_scene, decode_menu
    words = vocabulary(Path(__file__).resolve().parents[1])
    for packet in packets:
        event = dict(kind=KINDS[packet.kind], session=str(packet.session), sequence=str(packet.sequence),
                     generation=str(packet.generation), elapsed_us=packet.elapsed_us,
                     dropped=str(packet.dropped), failures=str(packet.failures))
        if packet.kind == HELLO:
            event['fields'] = field_map()
        elif packet.kind == FRAME:
            decoded = decode(packet.payload, words)
            event['frame'] = decoded['records'][0]
            event['quality'] = decoded['summary']['quality']
            event['quality_report'] = decoded['summary']['quality_report']
        elif packet.kind == SCENE:
            event['scene'] = dict(decode_scene(packet.payload), raw_hex=packet.payload.hex())
        elif packet.kind == MENU:
            event['overlay'] = dict(decode_menu(packet.payload), raw_hex=packet.payload.hex())
        elif packet.kind == END:
            event['winner_mask'] = packet.payload[0] if packet.payload else None
        yield event
