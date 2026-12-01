"""Display copied telemetry words using the bundled Rust-generated field schema."""
import functools
import json
import math
import struct
import tool_paths


@functools.lru_cache(maxsize=1)
def schema():
    return json.loads((tool_paths.resource_root() / 'workbench_ui' / 'telemetry_schema.json').read_text())


def detail_values(group, words):
    key = ('object' if group == 0 else 'attack' if 1 <= group <= 8 else
           'input' if group == 9 else 'policy' if group == 10 else
           'feature' if 11 <= group <= 28 else 'extended_object')
    result = []
    for field, word in zip(schema()[key], words):
        if word is None:
            result.append(None)
            continue
        kind = field['kind']
        value = word
        if kind == 'Float':
            value = struct.unpack('<f', struct.pack('<I', word & 0xffffffff))[0]
            if not math.isfinite(value):
                result.append(None)
                continue
        elif kind == 'Signed':
            value = word - (1 << 64) if word & (1 << 63) else word
        display = (str(bool(word)).lower() if kind == 'Boolean' else
                   f'0x{word:016x}' if kind == 'Hex' else str(value))
        result.append({'raw': str(word), 'display': display,
                       'numeric': value if kind in {'Float', 'Signed', 'Unsigned'} and abs(value) <= (1 << 53) - 1 else None})
    return result


def detail_labels(group, words):
    def label(offset):
        values = words[offset:offset + 12]
        if len(values) != 12 or any(word is None for word in values):
            return None
        text = b''.join(word.to_bytes(8, 'little') for word in values).split(b'\0', 1)[0]
        try:
            return text.decode('utf-8') or None
        except UnicodeDecodeError:
            return None
    return {'mode': label(8), 'recipe': label(20)} if 11 <= group <= 28 else {}
