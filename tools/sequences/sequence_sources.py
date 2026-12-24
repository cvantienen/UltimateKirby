"""Read, validate and edit independent TOML configuration files."""
from __future__ import annotations
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import argparse
import os
import re
import secrets
import tomllib

ROOT = Path(os.environ.get('KIRBY_ASSIST_PROJECT_ROOT', Path(__file__).resolve().parents[2])).expanduser().resolve()
SOURCE = ROOT / 'deployment/ultimate/kirby_assist/templates.toml'
MAX_BYTES = 512 * 1024
RESERVED_FIGHTER_IDS = ('universal', 'settings', 'menu', 'template', 'config', 'configs', 'templates')
ID = re.compile(r'[a-z][a-z0-9_]*\Z')


def valid_fighter_id(name: str) -> bool:
    return name not in RESERVED_FIGHTER_IDS and ID.fullmatch(name) is not None


def fighter_id(value: str) -> str:
    normalized = re.sub(r'[\s-]+', '_', value.strip().lower())
    if not valid_fighter_id(normalized):
        raise ValueError('Use an exact fighter ID')
    return normalized


def read_config(path: Path) -> bytes:
    with path.open('rb') as handle:
        data = handle.read(MAX_BYTES + 1)
    if len(data) > MAX_BYTES:
        raise ValueError('Configuration exceeds 512 KiB')
    return data


def validate_toml(data: bytes, owner: str | None = None) -> dict:
    if not data.strip() or len(data) > MAX_BYTES:
        raise ValueError('TOML file must be nonempty and at most 512 KiB')
    parsed = tomllib.loads(data.decode('utf-8'))
    if owner in RESERVED_FIGHTER_IDS:
        raise ValueError('Invalid fighter owner')
    allowed = {'template'} if owner is None else {owner}
    if not parsed or not set(parsed) <= allowed or any(not isinstance(value, dict) for value in parsed.values()):
        raise ValueError('Tables must belong only to ' + ', '.join(sorted(allowed)))
    def fields(value):
        if isinstance(value, dict):
            value = value.values()
        elif not isinstance(value, list):
            if type(value) not in (str, int, float, bool):
                raise ValueError('Configuration values must be strings, numbers or booleans')
            return
        for item in value:
            fields(item)

    fields(parsed)
    return parsed


def local_templates():
    """Optional local starters never block opening a Switch fighter."""
    try:
        parsed = validate_toml(read_config(SOURCE))
    except (OSError, ValueError):
        return {}
    templates = parsed.get('template', {})
    return {key: table['actions'] for key, table in templates.items()
            if isinstance(table, dict) and isinstance(table.get('actions'), str)}


def sections(data: bytes):
    """Locate byte ranges without reformatting the original section text."""
    starts = []
    offset = 0
    for line in data.splitlines(keepends=True):
        header = line.split(b'#', 1)[0].strip()
        if header.startswith(b'[') and header.endswith(b']'):
            owner = header[1:-1].split(b'.', 1)[0].decode().strip()
            if owner == 'template':
                owner = 'templates'
            else:
                owner = fighter_id(owner)
            starts.append((owner, offset))
        offset += len(line)
    ends = [start for _, start in starts[1:]] + [len(data)]
    return [(owner, start, end) for (owner, start), end in zip(starts, ends)]


def assemble(path: Path | None = None) -> bytes:
    """Read ONE TOML file; never discovers or combines fighters."""
    path = Path(path or SOURCE)
    data = read_config(path)
    validate_toml(data, None if path.name == 'templates.toml' else path.stem)
    return data


def write_generated(data: bytes, output: Path | None = None) -> None:
    if output is None:
        raise ValueError('Choose an explicit TOML destination; assembled files are unsupported')
    output = Path(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    temporary = output.with_name(output.name + '.' + secrets.token_hex(8) + '.pending')
    try:
        with temporary.open('xb') as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary, output)
    finally:
        temporary.unlink(missing_ok=True)


def config_files(source: Path) -> dict[str, bytes]:
    source = Path(source)
    if source.is_dir():
        source = source / 'templates.toml'
    if source.name != 'templates.toml':
        raise ValueError('Configuration folder root must be templates.toml')
    if source.parent.is_symlink() or (source.parent / 'fighters').is_symlink():
        raise ValueError('Symlink configuration folders are unsupported')
    paths = [source, *sorted((source.parent / 'fighters').glob('*.toml'))]
    result = {}
    for path in paths:
        if path.is_symlink():
            raise ValueError('Symlink configuration sources are not supported')
        if not path.exists():
            continue
        name = path.relative_to(source.parent).as_posix()
        owner = None if name == 'templates.toml' else path.stem
        if owner is not None and not valid_fighter_id(owner):
            raise ValueError('Invalid fighter filename')
        result[name] = assemble(path)
    return result


def main():
    parser = argparse.ArgumentParser(description='Check independent TOML configuration files.')
    parser.add_argument('--source', type=Path, default=SOURCE)
    parser.add_argument('--check', action='store_true', help='Validate the configuration folder (default)')
    args = parser.parse_args()
    try:
        from sequence_validation import validate_folder
        count = validate_folder(args.source)
        print(f'Checked {count} independent TOML files; no assembled file generated.')
    except (OSError, ValueError, RuntimeError) as error:
        parser.exit(1, str(error) + '\n')


if __name__ == '__main__':
    main()
