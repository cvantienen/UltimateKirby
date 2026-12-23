"""Opt-in exact mod TOML semantic validation; never builds the Switch plugin."""
from __future__ import annotations
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import os
import tomllib
import subprocess
from sequence_sources import MAX_BYTES, config_files, read_config, validate_toml
PROJECT_ROOT = Path(os.environ.get('KIRBY_ASSIST_PROJECT_ROOT', Path(__file__).resolve().parents[2])).resolve()


def validate_semantics(data: bytes, owner: str | None, *, editor=False):
    """Validate frozen bytes with the runtime parser and catalog constraints."""
    result = subprocess.run(
        ['cargo', '+stable', 'run', '--quiet', '--offline', '--manifest-path',
         str(PROJECT_ROOT / 'crates/kirby_assist_core/Cargo.toml'),
         '--bin', 'validate_sequences', '--', *(['--editor'] if editor else []), '--toml', '--owner', owner or 'config'],
        input=data, capture_output=True, cwd=PROJECT_ROOT,
    )
    if result.returncode:
        detail = result.stderr.decode('utf-8', errors='replace').strip()
        raise ValueError((detail or 'Runtime TOML semantic validation failed') + '\nNo configuration was overwritten.')

    if editor:
        presets, steps = [], {}
        for line in result.stdout.decode().splitlines():
            kind, *fields = line.split('\t')
            if kind == 'preset':
                group, name, token, ledge = fields
                presets.append(dict(group=group, name=name, token=token, ledge=ledge == 'true'))
            elif kind == 'steps':
                steps[fields[0]] = fields[1]
        return {'presets': presets, 'steps': steps}


def validate_document(data: bytes, owner: str | None) -> None:
    validate_toml(data, owner)
    validate_semantics(data, owner)


def validate_folder(source: Path) -> int:
    files = config_files(source)
    if 'configs.toml' not in files:
        raise ValueError('configs.toml is missing')
    for name, data in files.items():
        # config_files already checked TOML structure and ownership.
        validate_semantics(data, None if name == 'configs.toml' else Path(name).stem)
    return len(files)


def validate_sequences(data: bytes) -> None:
    parsed = tomllib.loads(data.decode())
    owners = set(parsed) - {'settings', 'menu', 'template'}
    if len(owners) > 1 or owners and set(parsed) != owners:
        raise ValueError('Use independent configs.toml and fighter TOML files, not a combined document')
    validate_document(data, next(iter(owners)) if owners else None)


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('file', nargs='?', type=Path, default=PROJECT_ROOT / 'deployment/ultimate/kirby_assist/configs.toml')
    args = parser.parse_args()
    try:
        if args.file.is_dir():
            validate_folder(args.file / 'configs.toml')
        else:
            validate_document(read_config(args.file), None if args.file.name == 'configs.toml' else args.file.stem)
    except (OSError, ValueError) as error:
        parser.exit(1, str(error) + '\n')
    print('TOML checked with runtime parser/catalog; no Switch build or connection.')

if __name__ == '__main__':
    main()
