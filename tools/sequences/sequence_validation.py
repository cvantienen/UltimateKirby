"""Opt-in exact mod TOML semantic validation; never builds the Switch plugin."""
from __future__ import annotations
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import os
import tomllib
import subprocess
from sequence_sources import MAX_BYTES, validate_toml, config_files
PROJECT_ROOT = Path(os.environ.get('KIRBY_ASSIST_PROJECT_ROOT', Path(__file__).resolve().parents[2])).resolve()


def validate_semantics(data: bytes, owner: str | None) -> None:
    """Validate frozen bytes with the runtime parser and catalog constraints."""
    result = subprocess.run(
        ['cargo', '+stable', 'run', '--quiet', '--offline', '--manifest-path',
         str(PROJECT_ROOT / 'crates/kirby_assist_core/Cargo.toml'),
         '--example', 'validate_sequences', '--', '--toml', '--owner', owner or 'config'],
        input=data, capture_output=True, cwd=PROJECT_ROOT,
    )
    if result.returncode:
        detail = result.stderr.decode('utf-8', errors='replace').strip()
        raise ValueError((detail or 'Runtime TOML semantic validation failed') + '\nNo configuration was overwritten.')


def validate_document(data: bytes, owner: str | None) -> None:
    validate_toml(data, owner)
    validate_semantics(data, owner)


def validate_sequences(data: bytes) -> None:
    parsed = tomllib.loads(data.decode())
    owners = set(parsed) - {'universal', 'template'}
    if len(owners) > 1 or owners and set(parsed) != owners:
        raise ValueError('Use independent config.toml and fighter TOML files, not a combined document')
    validate_document(data, next(iter(owners)) if owners else None)


def organize_sequences(data: bytes) -> bytes:
    validate_sequences(data)
    return data


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('file', nargs='?', type=Path, default=PROJECT_ROOT / 'deployment/ultimate/kirby_assist/config.toml')
    args = parser.parse_args()
    try:
        if args.file.is_dir():
            files = config_files(args.file / 'config.toml')
            if 'config.toml' not in files:
                raise ValueError('config.toml is missing')
            for name, data in files.items():
                validate_document(data, None if name == 'config.toml' else Path(name).stem)
        else:
            validate_document(args.file.read_bytes(), None if args.file.name == 'config.toml' else args.file.stem)
    except (OSError, ValueError) as error:
        parser.exit(1, str(error) + '\n')
    print('TOML checked with runtime parser/catalog; no Switch build or connection.')

if __name__ == '__main__':
    main()
