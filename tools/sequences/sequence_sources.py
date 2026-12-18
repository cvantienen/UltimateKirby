"""Explicit local legacy import and independent TOML configuration files."""
from __future__ import annotations
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import argparse
import json
import os
import re
import secrets
import tomllib

ROOT = Path(os.environ.get('KIRBY_ASSIST_PROJECT_ROOT', Path(__file__).resolve().parents[2])).expanduser().resolve()
SOURCE = ROOT / 'deployment/ultimate/kirby_assist/configs.toml'
MAX_BYTES = 512 * 1024
ID = re.compile(r'[a-z][a-z0-9_]*\Z')
NUMBER = re.compile(r'[+-]?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?\Z')


def validate_toml(data: bytes, owner: str | None = None) -> dict:
    if not data.strip() or len(data) > MAX_BYTES:
        raise ValueError('TOML file must be nonempty and at most 512 KiB')
    parsed = tomllib.loads(data.decode('utf-8'))
    if owner in ('universal', 'settings', 'menu', 'template', 'config', 'configs'):
        raise ValueError('Invalid fighter owner')
    allowed = {'settings', 'menu', 'template'} if owner is None else {owner}
    if not parsed or not set(parsed) <= allowed or any(not isinstance(value, dict) for value in parsed.values()):
        raise ValueError('Tables must belong only to ' + ', '.join(sorted(allowed)))
    def fields(value):
        if isinstance(value, list):
            for item in value:
                fields(item)
            return
        if not isinstance(value, dict):
            if type(value) not in (str, int, float, bool):
                raise ValueError('Configuration values must be strings, numbers or booleans')
            return
        for item in value.values():
            fields(item)
    fields(parsed)
    return parsed


def local_templates():
    """Optional local starters never block opening a Switch fighter."""
    try:
        parsed = validate_toml(SOURCE.read_bytes())
    except (OSError, ValueError):
        return {}
    templates = parsed.get('template', {})
    return {key: table['actions'] for key, table in templates.items()
            if isinstance(table, dict) and isinstance(table.get('actions'), str)}


def legacy_to_toml(data: bytes | str) -> bytes:
    """Quote legacy text values; retain numeric/bool types and comments."""
    text = data.decode('utf-8') if isinstance(data, bytes) else data
    lines = []
    for line in text.splitlines():
        content, marker, comment = line.partition('#')
        stripped = content.strip()
        if stripped and not stripped.startswith('['):
            if '=' not in content:
                raise ValueError('Legacy field requires key=value')
            key, value = content.split('=', 1)
            value = value.strip()
            encoded = value if value in ('true', 'false') or NUMBER.fullmatch(value) else json.dumps(value, ensure_ascii=False)
            line = key.rstrip() + ' = ' + encoded + (' #' + comment if marker else '')
        lines.append(line)
    result = ('\n'.join(lines) + '\n').encode()
    tomllib.loads(result.decode())
    return result


def split_bundle(data: bytes) -> dict[str, bytes]:
    """Split already-converted TOML into independently owned documents."""
    tomllib.loads(data.decode())
    starts, offset = [], 0
    for line in data.splitlines(keepends=True):
        header = line.split(b'#', 1)[0].strip()
        if header.startswith(b'[') and header.endswith(b']'):
            owner = header[1:-1].split(b'.', 1)[0].decode().strip()
            if not ID.fullmatch(owner):
                raise ValueError('Invalid table owner')
            starts.append(('configs' if owner in ('settings', 'menu', 'template') else owner, offset))
        offset += len(line)
    blocks = {}
    for index, (owner, start) in enumerate(starts):
        end = starts[index + 1][1] if index + 1 < len(starts) else len(data)
        blocks[owner] = blocks.get(owner, b'') + data[0 if index == 0 else start:end]
    return blocks


def assemble(path: Path | None = None) -> bytes:
    """Read ONE TOML file; never discovers or combines fighters."""
    path = Path(path or SOURCE)
    data = path.read_bytes()
    validate_toml(data, None if path.name == 'configs.toml' else path.stem)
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
    if source.name != 'configs.toml':
        raise ValueError('Configuration folder root must be configs.toml')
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
        owner = None if name == 'configs.toml' else path.stem
        if owner is not None and (not ID.fullmatch(owner) or owner in ('universal', 'settings', 'menu', 'template', 'config', 'configs')):
            raise ValueError('Invalid fighter filename')
        data = path.read_bytes()
        validate_toml(data, owner)
        result[name] = data
    return result


def plan_breakdown(source: Path, data: bytes) -> dict:
    source = Path(source)
    if source.name != 'configs.toml':
        raise ValueError('Import destination must be configs.toml beside fighters/')
    blocks = split_bundle(legacy_to_toml(data))
    if 'configs' not in blocks:
        raise ValueError('Import requires settings, menu or shared templates')
    files = {'configs.toml': blocks.pop('configs')}
    files.update({'fighters/' + owner + '.toml': raw for owner, raw in blocks.items()})
    from sequence_validation import validate_document
    for name, raw in files.items():
        validate_document(raw, None if name == 'configs.toml' else Path(name).stem)
    old = config_files(source)
    entries = {'created': [], 'updated': [], 'unchanged': [], 'removed': []}
    for name in sorted(set(old) | set(files)):
        key = 'removed' if name not in files else 'created' if name not in old else 'unchanged' if old[name] == files[name] else 'updated'
        raw = files.get(name, old.get(name))
        entries[key].append({'fighter': Path(name).stem, 'path': str(source.parent / name), 'bytes': len(raw), 'sections': len(re.findall(rb'^\[', raw, re.M))})
    return {'source': str(source), 'data': files, 'original_files': old, 'bytes': sum(map(len, files.values())), 'sections': sum(len(re.findall(rb'^\[', raw, re.M)) for raw in files.values()), 'fighters': len(files) - 1, **entries}


def describe_breakdown(plan: dict) -> str:
    return f"Import {plan['sections']} tables into configs.toml and {plan['fighters']} fighter TOML files; " + ', '.join(f'{len(plan[key])} {key}' for key in ('created', 'updated', 'removed', 'unchanged'))


def replace_sources(source: Path, data: dict[str, bytes], backup: Path, expected=None, expected_files=None) -> None:
    source = Path(source)
    old = config_files(source)
    baseline = expected_files if expected_files is not None else expected
    if baseline is not None and old != baseline:
        raise RuntimeError('TOML sources changed after preview; nothing overwritten')
    for name, raw in data.items():
        if name != 'configs.toml' and not re.fullmatch(r'fighters/[a-z][a-z0-9_]*\.toml', name):
            raise ValueError('Invalid configuration path')
        from sequence_validation import validate_document
        validate_document(raw, None if name == 'configs.toml' else Path(name).stem)
    backup.mkdir(parents=True, exist_ok=True)
    for name, raw in old.items():
        write_generated(raw, backup / name)
        if (backup / name).read_bytes() != raw:
            raise RuntimeError('Backup verification failed')
    if config_files(source) != old:
        raise RuntimeError('TOML sources changed during backup; nothing overwritten')
    try:
        for name, raw in data.items():
            write_generated(raw, source.parent / name)
        for name in old.keys() - data.keys():
            (source.parent / name).unlink()
        if config_files(source) != data:
            raise RuntimeError('TOML source verification failed')
    except BaseException:
        for name in old:
            write_generated(old[name], source.parent / name)
        for name in data.keys() - old.keys():
            (source.parent / name).unlink(missing_ok=True)
        raise


def main():
    parser = argparse.ArgumentParser(description='Explicit local recipe text import using settings/menu/template tables; no old general config migration, assembly, build or Switch connection.')
    parser.add_argument('--source', type=Path, default=SOURCE)
    parser.add_argument('--import-file', type=Path)
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    try:
        if args.dry_run and not args.import_file:
            raise ValueError('--dry-run requires --import-file')
        if args.check and args.import_file:
            raise ValueError('--check cannot be combined with --import-file')
        if args.import_file:
            if args.import_file.resolve() == args.source.resolve():
                raise ValueError('Legacy import must not read its destination')
            plan = plan_breakdown(args.source, args.import_file.read_bytes())
            print(describe_breakdown(plan))
            if not args.dry_run:
                backup = ROOT.parent / (ROOT.name + '-workbench-state') / 'source-imports' / secrets.token_hex(8)
                replace_sources(args.source, plan['data'], backup, expected_files=plan['original_files'])
                print(f'Imported TOML; backup: {backup}')
        else:
            files = config_files(args.source)
            if 'configs.toml' not in files:
                raise ValueError('configs.toml is missing')
            from sequence_validation import validate_document
            for name, raw in files.items():
                validate_document(raw, None if name == 'configs.toml' else Path(name).stem)
            print(f'Checked {len(files)} independent TOML files; no assembled file generated.')
    except (OSError, ValueError, RuntimeError) as error:
        parser.exit(1, str(error) + '\n')

if __name__ == '__main__':
    main()
