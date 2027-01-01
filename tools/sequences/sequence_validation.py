"""Opt-in exact mod TOML semantic validation; never builds the Switch plugin."""
from __future__ import annotations

import json
import subprocess
import tomllib
from pathlib import Path

from sequence_sources import ROOT as PROJECT_ROOT, config_files, read_config, validate_toml


def validate_semantics(data: bytes, owner: str | None, *, editor=False, catalog=False):
    """Validate frozen bytes with the runtime parser and catalog constraints."""
    flags = ['--catalog'] if catalog else [*(['--editor'] if editor else []), '--toml', '--owner', owner or 'templates']
    result = subprocess.run(
        ['cargo', '+stable', 'run', '--quiet', '--offline', '--manifest-path',
         str(PROJECT_ROOT / 'crates/kirby_assist_core/Cargo.toml'),
         '--bin', 'validate_sequences', '--', *flags],
        input=data, capture_output=True, cwd=PROJECT_ROOT,
    )
    if result.returncode:
        detail = result.stderr.decode('utf-8', errors='replace').strip()
        raise ValueError((detail or 'Runtime TOML semantic validation failed') + '\nNo configuration was overwritten.')

    if editor:
        presets, steps, settings = [], {}, []
        counter_startup = None
        for line in result.stdout.decode().splitlines():
            kind, *fields = line.split('\t')
            if kind == 'preset':
                group, name, token, ledge = fields
                presets.append(dict(group=group, name=name, token=token, ledge=ledge == 'true'))
            elif kind == 'counter_startup':
                counter_startup = int(fields[0])
            elif kind == 'setting':
                settings.append(json.loads(fields[0]))
            elif kind == 'steps':
                steps[fields[0]] = fields[1]
        return {'presets': presets, 'steps': steps, 'settings': settings, 'counter_startup': counter_startup}


def validate_document(data: bytes, owner: str | None) -> None:
    validate_toml(data, owner)
    validate_semantics(data, owner)


def validate_catalog(files) -> None:
    if not files:
        raise ValueError('No fighter or template TOML files found')
    documents = []
    for name, data in files.items():
        owner = None if name == 'templates.toml' else Path(name).stem
        if data is None:
            raise ValueError('Configuration file disappeared: ' + name)
        validate_toml(data, owner)
        documents.append((owner or 'templates', data.decode()))
    if len(documents) == 1:
        owner, text = documents[0]
        validate_semantics(text.encode(), None if owner == 'templates' else owner)
        return
    validate_semantics(json.dumps(documents, ensure_ascii=False).encode(), None, catalog=True)


def validate_folder(source: Path) -> int:
    files = config_files(source)
    validate_catalog(files)
    return len(files)


def validate_sequences(data: bytes) -> None:
    parsed = tomllib.loads(data.decode())
    owners = set(parsed) - {'template'}
    if len(owners) > 1 or owners and set(parsed) != owners:
        raise ValueError('Use independent templates.toml and fighter TOML files, not a combined document')
    validate_document(data, next(iter(owners)) if owners else None)


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('file', nargs='?', type=Path, default=PROJECT_ROOT / 'deployment/ultimate/kirby_assist')
    args = parser.parse_args()
    try:
        if args.file.is_dir():
            validate_folder(args.file / 'templates.toml')
        else:
            validate_document(read_config(args.file), None if args.file.name == 'templates.toml' else args.file.stem)
    except (OSError, ValueError) as error:
        parser.exit(1, str(error) + '\n')
    print('TOML checked with runtime parser/catalog; no Switch build or connection.')

if __name__ == '__main__':
    main()
