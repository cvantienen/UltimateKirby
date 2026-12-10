"""Explicit configuration-folder or fighter transfers with immutable previews."""
from __future__ import annotations
import sys
from pathlib import Path, PurePosixPath
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
from dataclasses import dataclass
import ftplib
import hashlib
import io
import json
import os
import re
import secrets
from sequence_sources import SOURCE, MAX_BYTES, ID, validate_toml, write_generated
from sequence_validation import validate_sequences, validate_document
from upload_all_switches import TARGETS
from workbench_history import digest

ACTIVE = '/ultimate/kirby_assist'


@dataclass(frozen=True)
class Endpoint:
    kind: str
    path: str
    port: int = 5000
    address: str | None = None

    def __post_init__(self):
        if self.kind not in ('local', 'switch1', 'switch2'):
            raise ValueError('Endpoint must be local, switch1 or switch2')
        if not 1 <= self.port <= 65535:
            raise ValueError('FTP port must be 1..65535')
        if self.kind == 'local':
            requested = Path(self.path).expanduser()
            if requested.is_symlink() or requested.parent.is_symlink():
                raise ValueError('Symlink configuration paths are unsupported')
            path = requested.resolve()
            if path.suffix and path.name != 'config.toml':
                if path.suffix != '.toml' or not ID.fullmatch(path.stem) or path.stem in ('universal', 'template'):
                    raise ValueError('Use a config folder, config.toml or fighter TOML file')
            object.__setattr__(self, 'path', str(path))
        else:
            if self.path != ACTIVE and not re.fullmatch(ACTIVE + r'/fighters/[a-z][a-z0-9_]*\.toml', self.path) and self.path != ACTIVE + '/config.toml':
                raise ValueError('Only the configuration folder or TOML files may be transferred')
            from lan_network import private_ipv4
            object.__setattr__(self, 'address', private_ipv4(self.host))

    @property
    def host(self):
        if self.kind == 'local':
            raise ValueError('Local endpoint has no host')
        return self.address or next(host for host, name in TARGETS if name == self.kind)

    def label(self):
        return self.path if self.kind == 'local' else f'{self.kind} {self.host}:{self.port}{self.path}'


def connect(endpoint):
    from lan_network import require_direct_lan_route
    require_direct_lan_route(endpoint.host)
    ftp = ftplib.FTP()
    try:
        ftp.connect(endpoint.host, endpoint.port, timeout=15)
        ftp.login()
        return ftp
    except BaseException:
        ftp.close()
        raise


def remote_read(ftp, path):
    data = bytearray()
    def receive(block):
        if len(data) + len(block) > MAX_BYTES:
            raise RuntimeError('Remote configuration exceeds 512 KiB')
        data.extend(block)
    try:
        ftp.retrbinary('RETR ' + path, receive)
    except (ftplib.error_perm, ftplib.error_temp) as error:
        if str(error)[:3] not in ('450', '550'):
            raise
        names = ftp.nlst(str(PurePosixPath(path).parent))
        if any(PurePosixPath(name.rstrip('/')).name == PurePosixPath(path).name for name in names):
            raise RuntimeError('Existing destination cannot be read: ' + path) from error
        return None
    return bytes(data)


def folder(endpoint):
    return not endpoint.path.endswith('.toml') or endpoint.path.endswith('/config.toml')


def base(endpoint):
    return endpoint.path.rsplit('/', 1)[0] if endpoint.path.endswith('/config.toml') else endpoint.path


def file_names(endpoint, fighter=None, include_menu=False, parts=None):
    if parts is not None:
        if not parts or not set(parts) <= {'fighters', 'config', 'menu'} or fighter or not folder(endpoint):
            raise ValueError('Choose configuration parts for a folder transfer')
        names = []
        if 'config' in parts:
            names.append('config.toml')
        if 'fighters' in parts:
            names += [name for name in file_names(endpoint) if name.startswith('fighters/')]
            if not any(name.startswith('fighters/') for name in names):
                raise ValueError('No fighter TOML files found in source')
        if 'menu' in parts:
            names.append('menu.json')
        return sorted(names)
    if fighter:
        if not ID.fullmatch(fighter) or fighter in ('universal', 'template'):
            raise ValueError('Invalid fighter ID')
        return ['fighters/' + fighter + '.toml'] if folder(endpoint) else [PurePosixPath(endpoint.path).name]
    if not folder(endpoint):
        name = PurePosixPath(endpoint.path).name
        if name[:-5] in ('universal', 'template'):
            raise ValueError('Invalid fighter filename')
        return [name]
    names = ['config.toml']
    if endpoint.kind == 'local':
        root = Path(base(endpoint))
        if root.is_symlink() or (root / 'fighters').is_symlink():
            raise ValueError('Symlink configuration folders are unsupported')
        names += ['fighters/' + path.name for path in sorted((root / 'fighters').glob('*.toml'))]
        if include_menu and (root / 'menu.json').exists():
            names.append('menu.json')
    else:
        with connect(endpoint) as ftp:
            directory = base(endpoint) + '/fighters'
            # Listing failure is not interpreted as an empty configuration folder.
            entries = ftp.nlst(directory)
            for entry in entries:
                name = PurePosixPath(entry.rstrip('/')).name
                if name.endswith('.toml'):
                    if not ID.fullmatch(name[:-5]) or name[:-5] in ('universal', 'template'):
                        raise ValueError('Invalid remote fighter filename')
                    names.append('fighters/' + name)
            if include_menu:
                names.append('menu.json')
    return sorted(set(names))


def path_for(endpoint, name):
    return str(PurePosixPath(base(endpoint)) / name) if folder(endpoint) else endpoint.path


def read_file(endpoint, name):
    path = path_for(endpoint, name)
    if endpoint.kind != 'local':
        with connect(endpoint) as ftp:
            return remote_read(ftp, path)
    path = Path(path)
    root = Path(base(endpoint)) if folder(endpoint) else path.parent
    if path.is_symlink() or root.is_symlink() or path.parent.is_symlink():
        raise ValueError('Symlink configuration files are unsupported')
    try:
        with path.open('rb') as handle:
            data = handle.read(MAX_BYTES + 1)
    except FileNotFoundError:
        return None
    if len(data) > MAX_BYTES:
        raise ValueError('Configuration exceeds 512 KiB')
    return data


def validate_file(name, data):
    if name == 'menu.json':
        json.loads(data)
    else:
        owner = None if name == 'config.toml' else PurePosixPath(name).stem
        if owner in ('universal', 'template') or owner is not None and not ID.fullmatch(owner):
            raise ValueError('Invalid fighter filename')
        validate_document(data, owner)


def read(endpoint):
    """Single-document editor read; folder transfers use per-file snapshots."""
    name = 'config.toml' if folder(endpoint) else PurePosixPath(endpoint.path).name
    return read_file(endpoint, name)


@dataclass(frozen=True)
class Plan:
    source: Endpoint
    destination: Endpoint
    fighter: str | None
    source_data: bytes
    original: bytes | None
    updated: bytes
    description: str

    def details(self):
        return {'source': self.source.label(), 'destination': self.destination.label(), 'fighter': self.fighter,
                'sha256': digest(self.updated), 'bytes': len(self.updated), 'original_sha256': digest(self.original) if self.original is not None else None}


@dataclass(frozen=True)
class FolderPlan:
    source: Endpoint
    destination: Endpoint
    fighter: str | None
    source_files: dict
    originals: dict
    description: str
    include_menu: bool = False
    parts: tuple[str, ...] | None = None

    def details(self):
        return {'source': self.source.label(), 'destination': self.destination.label(), 'fighter': self.fighter,
                'bytes': sum(map(len, self.source_files.values())), 'files': [
                    {'path': name, 'bytes': len(data), 'sha256': digest(data), 'original_sha256': digest(self.originals[name]) if self.originals[name] is not None else None}
                    for name, data in self.source_files.items()]}


def prepare(source, destination, fighter=None, *, include_menu=False, parts=None):
    if source == destination:
        raise ValueError('Source and destination are identical')
    if folder(source) != folder(destination):
        raise ValueError('Choose two configuration folders or two fighter TOML files')
    if fighter and not folder(source) and PurePosixPath(source.path).stem != fighter:
        raise ValueError('Selected fighter does not match the source file')
    names = file_names(source, fighter, include_menu, parts)
    files, originals = {}, {}
    for name in names:
        data = read_file(source, name)
        if data is None:
            raise ValueError('Source file is missing: ' + name)
        validate_file(name, data)
        if not folder(destination) and PurePosixPath(destination.path).name != name:
            raise ValueError('Fighter filenames must match')
        files[name] = data
        originals[name] = read_file(destination, name)
    return FolderPlan(source, destination, fighter, files, originals,
                      f'Copy {len(files)} selected files; all unselected files are preserved. No timestamp authority selection.',
                      include_menu, tuple(parts) if parts is not None else None)


def store_verified(ftp, path, data):
    ftp.storbinary('STOR ' + path, io.BytesIO(data))
    if remote_read(ftp, path) != data:
        raise RuntimeError('Read-back verification failed: ' + path)


def ensure_parent(ftp, path):
    parent = str(PurePosixPath(path).parent)
    try:
        ftp.cwd(parent)
    except ftplib.error_perm as error:
        if str(error)[:3] != '550':
            raise
        ftp.mkd(parent)


def commit(plan, backup_root):
    if isinstance(plan, Plan):
        if read(plan.source) != plan.source_data:
            raise RuntimeError('Source changed after preview')
        name = 'config.toml' if folder(plan.destination) else PurePosixPath(plan.destination.path).name
        validate_file(name, plan.updated)
        plan = FolderPlan(plan.source, plan.destination, plan.fighter, {name: plan.updated}, {name: plan.original}, plan.description)
    else:
        if file_names(plan.source, plan.fighter, plan.include_menu, plan.parts) != sorted(plan.source_files):
            raise RuntimeError('Source file selection changed after preview')
        for name, raw in plan.source_files.items():
            if read_file(plan.source, name) != raw:
                raise RuntimeError('Source changed after preview: ' + name)
    for name, raw in plan.source_files.items():
        validate_file(name, raw)
    for name, original in plan.originals.items():
        if read_file(plan.destination, name) != original:
            raise RuntimeError('Destination changed after preview: ' + name)
    if all(plan.source_files[name] == original for name, original in plan.originals.items()):
        return {'unchanged': True, **plan.details()}
    snapshot = Path(backup_root) / secrets.token_hex(12)
    snapshot.mkdir(parents=True)
    for name, raw in plan.source_files.items():
        write_generated(raw, snapshot / 'source' / name)
    for name, original in plan.originals.items():
        if original is not None:
            write_generated(original, snapshot / 'before' / name)
            if (snapshot / 'before' / name).read_bytes() != original:
                raise RuntimeError('Local backup verification failed')
    endpoint = plan.destination
    if endpoint.kind != 'local':
        with connect(endpoint) as ftp:
            # Back up EVERY selected existing file before the first config overwrite.
            for name, original in plan.originals.items():
                path = path_for(endpoint, name)
                if remote_read(ftp, path) != original:
                    raise RuntimeError('Destination changed before backup: ' + name)
                if original is not None:
                    store_verified(ftp, path + '.workbench.bak', original)
            for name, original in plan.originals.items():
                if remote_read(ftp, path_for(endpoint, name)) != original:
                    raise RuntimeError('Destination changed during backup: ' + name)
            for name, raw in plan.source_files.items():
                path = path_for(endpoint, name)
                if remote_read(ftp, path) != plan.originals[name]:
                    raise RuntimeError('Destination changed before overwrite: ' + name + '; recovery: ' + str(snapshot))
                ensure_parent(ftp, path)
                store_verified(ftp, path, raw)
    else:
        for name, original in plan.originals.items():
            if read_file(endpoint, name) != original:
                raise RuntimeError('Destination changed during backup: ' + name)
        for name, raw in plan.source_files.items():
            path = Path(path_for(endpoint, name))
            if read_file(endpoint, name) != plan.originals[name]:
                raise RuntimeError('Destination changed before overwrite: ' + name + '; recovery: ' + str(snapshot))
            write_generated(raw, path)
            if path.read_bytes() != raw:
                raise RuntimeError('Local read-back failed; recovery copy: ' + str(snapshot))
    return {'verified': True, 'backup': str(snapshot), **plan.details()}
