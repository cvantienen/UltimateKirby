"""Explicit configuration-folder or fighter transfers with immutable previews."""
from __future__ import annotations
import sys
from pathlib import Path, PurePosixPath
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
from dataclasses import dataclass
import ftplib
import io
import re
import secrets
from sequence_sources import MAX_BYTES, ID, write_generated
from sequence_validation import validate_document
from lan_network import TARGETS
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
            if path.suffix and path.name != 'configs.toml':
                if path.suffix != '.toml' or not ID.fullmatch(path.stem) or path.stem in ('universal', 'settings', 'menu', 'template', 'config', 'configs'):
                    raise ValueError('Use a config folder, configs.toml or fighter TOML file')
            object.__setattr__(self, 'path', str(path))
        else:
            if self.path != ACTIVE and not re.fullmatch(ACTIVE + r'/fighters/[a-z][a-z0-9_]*\.toml', self.path) and self.path != ACTIVE + '/configs.toml':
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
    from lan_network import read_ftp_file
    return read_ftp_file(ftp, path, limit=MAX_BYTES,
                         limit_error='Remote configuration exceeds 512 KiB')


def folder(endpoint):
    return not endpoint.path.endswith('.toml') or endpoint.path.endswith('/configs.toml')


def base(endpoint):
    return endpoint.path.rsplit('/', 1)[0] if endpoint.path.endswith('/configs.toml') else endpoint.path


def file_names(endpoint, fighter=None, parts=None):
    if parts is not None:
        if not parts or not set(parts) <= {'fighters', 'config'} or fighter or not folder(endpoint):
            raise ValueError('Choose configuration parts for a folder transfer')
        names = []
        if 'config' in parts:
            names.append('configs.toml')
        if 'fighters' in parts:
            names += [name for name in file_names(endpoint) if name.startswith('fighters/')]
            if not any(name.startswith('fighters/') for name in names):
                raise ValueError('No fighter TOML files found in source')
        return sorted(names)
    if fighter:
        if not ID.fullmatch(fighter) or fighter in ('universal', 'settings', 'menu', 'template', 'config', 'configs'):
            raise ValueError('Invalid fighter ID')
        return ['fighters/' + fighter + '.toml'] if folder(endpoint) else [PurePosixPath(endpoint.path).name]
    if not folder(endpoint):
        name = PurePosixPath(endpoint.path).name
        if name[:-5] in ('universal', 'settings', 'menu', 'template', 'config', 'configs'):
            raise ValueError('Invalid fighter filename')
        return [name]
    names = ['configs.toml']
    if endpoint.kind == 'local':
        root = Path(base(endpoint))
        if root.is_symlink() or (root / 'fighters').is_symlink():
            raise ValueError('Symlink configuration folders are unsupported')
        names += ['fighters/' + path.name for path in sorted((root / 'fighters').glob('*.toml'))]
    else:
        with connect(endpoint) as ftp:
            directory = base(endpoint) + '/fighters'
            # Listing failure is not interpreted as an empty configuration folder.
            entries = ftp.nlst(directory)
            for entry in entries:
                name = PurePosixPath(entry.rstrip('/')).name
                if name.endswith('.toml'):
                    if not ID.fullmatch(name[:-5]) or name[:-5] in ('universal', 'settings', 'menu', 'template', 'config', 'configs'):
                        raise ValueError('Invalid remote fighter filename')
                    names.append('fighters/' + name)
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
    owner = None if name == 'configs.toml' else PurePosixPath(name).stem
    if owner in ('universal', 'settings', 'menu', 'template', 'config', 'configs') or owner is not None and not ID.fullmatch(owner):
        raise ValueError('Invalid fighter filename')
    validate_document(data, owner)


def read(endpoint):
    """Single-document editor read; folder transfers use per-file snapshots."""
    name = 'configs.toml' if folder(endpoint) else PurePosixPath(endpoint.path).name
    return read_file(endpoint, name)


@dataclass(frozen=True)
class FolderPlan:
    source: Endpoint
    destination: Endpoint
    fighter: str | None
    source_files: dict
    originals: dict
    description: str
    parts: tuple[str, ...] | None = None

    def details(self):
        files = []
        for name, data in self.source_files.items():
            old = self.originals[name]
            status = 'new' if old is None else 'unchanged' if old == data else 'replace'
            files.append({'path': name, 'bytes': len(data), 'status': status,
                          'sha256': digest(data), 'original_sha256': digest(old) if old is not None else None})
        return {'source': self.source.label(), 'destination': self.destination.label(), 'fighter': self.fighter,
                'bytes': sum(map(len, self.source_files.values())), 'files': files,
                'changed_bytes': sum(f['bytes'] for f in files if f['status'] != 'unchanged')}


@dataclass(frozen=True)
class SwitchPair:
    plans: list

    @property
    def description(self):
        return ' / '.join(f'{p.destination.kind}: {p.description}' for p in self.plans)

    def details(self):
        files = [dict(file, device=p.destination.kind)
                 for p in self.plans for file in p.details()['files']]
        return {'source': self.plans[0].source.label(),
                'destination': ' + '.join(p.destination.label() for p in self.plans),
                'files': files, 'bytes': sum(f['bytes'] for f in files),
                'changed_bytes': sum(f['bytes'] for f in files if f['status'] != 'unchanged')}


def read_files(endpoint, names):
    if endpoint.kind == 'local':
        return {name: read_file(endpoint, name) for name in names}
    with connect(endpoint) as ftp:
        return {name: remote_read(ftp, path_for(endpoint, name)) for name in names}


def prepare(source, destination, fighter=None, *, parts=None):
    return prepare_many(source, [destination], fighter, parts=parts)[0]


def prepare_many(source, destinations, fighter=None, *, parts=None):
    seen = set()
    for endpoint in [source, *destinations]:
        device = None if endpoint.kind == 'local' else (endpoint.host, endpoint.port)
        key = (device, base(endpoint))
        if key in seen:
            raise ValueError('Select distinct source and destination devices or folders')
        seen.add(key)
        if folder(source) != folder(endpoint):
            raise ValueError('Choose two configuration folders or two fighter TOML files')
        if not folder(source) and PurePosixPath(endpoint.path).name != PurePosixPath(source.path).name:
            raise ValueError('Fighter filenames must match')
    if fighter and not folder(source) and PurePosixPath(source.path).stem != fighter:
        raise ValueError('Selected fighter does not match the source file')
    files = read_files(source, file_names(source, fighter, parts))
    for name, data in files.items():
        if data is None:
            raise ValueError('Source file is missing: ' + name)
        validate_file(name, data)
    plans = []
    for destination in destinations:
        originals = read_files(destination, files)
        changed = sum(raw != originals[name] for name, raw in files.items())
        plans.append(FolderPlan(source, destination, fighter, files, originals,
                                f'{changed} changed, {len(files) - changed} identical. Unselected files stay untouched.',
                                tuple(parts) if parts is not None else None))
    return plans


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
    if isinstance(plan, SwitchPair):
        results = commit_many(plan.plans, backup_root)
        return {'destinations': results, 'unchanged': all(r.get('unchanged') for r in results)}
    return commit_many([plan], backup_root)[0]


def commit_many(plans, backup_root):
    # Freeze one source and preflight every destination before writing to any device.
    first = plans[0]
    if file_names(first.source, first.fighter, first.parts) != sorted(first.source_files):
        raise RuntimeError('Source file selection changed after preview')
    current = read_files(first.source, first.source_files)
    for name, raw in first.source_files.items():
        if current[name] != raw:
            raise RuntimeError('Source changed after preview: ' + name)
        validate_file(name, raw)
    for plan in plans:
        if plan.source != first.source or plan.source_files != first.source_files:
            raise ValueError('All destinations must share the same previewed source')
        latest = read_files(plan.destination, plan.originals)
        for name, original in plan.originals.items():
            if latest[name] != original:
                raise RuntimeError('Destination changed after preview: ' + plan.destination.label() + ' / ' + name)
    results = []
    for plan in plans:
        try:
            results.append(write_changes(plan, backup_root))
        except Exception as error:
            if len(plans) == 1:
                raise
            done = ', '.join(item['destination'] for item in results) or 'none'
            raise RuntimeError(f'Completed: {done}. Failed at {plan.destination.label()}: {error}. '
                               f'Inspect backups in {backup_root} and preview again.') from error
    return results


def write_changes(plan, backup_root):
    files = {name: raw for name, raw in plan.source_files.items() if raw != plan.originals[name]}
    if not files:
        return {'unchanged': True, **plan.details()}
    originals = {name: plan.originals[name] for name in files}
    snapshot = Path(backup_root) / secrets.token_hex(12)
    snapshot.mkdir(parents=True)
    for name, raw in files.items():
        write_generated(raw, snapshot / 'source' / name)
    for name, original in originals.items():
        if original is not None:
            write_generated(original, snapshot / 'before' / name)
            if (snapshot / 'before' / name).read_bytes() != original:
                raise RuntimeError('Local backup verification failed')
    endpoint = plan.destination
    if endpoint.kind != 'local':
        with connect(endpoint) as ftp:
            # Back up EVERY selected existing file before the first config overwrite.
            for name, original in originals.items():
                path = path_for(endpoint, name)
                if remote_read(ftp, path) != original:
                    raise RuntimeError('Destination changed before backup: ' + name)
                if original is not None:
                    store_verified(ftp, path + '.workbench.bak', original)
            for name, original in originals.items():
                if remote_read(ftp, path_for(endpoint, name)) != original:
                    raise RuntimeError('Destination changed during backup: ' + name)
            for name, raw in files.items():
                path = path_for(endpoint, name)
                if remote_read(ftp, path) != plan.originals[name]:
                    raise RuntimeError('Destination changed before overwrite: ' + name + '; recovery: ' + str(snapshot))
                ensure_parent(ftp, path)
                store_verified(ftp, path, raw)
    else:
        for name, original in originals.items():
            if read_file(endpoint, name) != original:
                raise RuntimeError('Destination changed during backup: ' + name)
        for name, raw in files.items():
            path = Path(path_for(endpoint, name))
            if read_file(endpoint, name) != plan.originals[name]:
                raise RuntimeError('Destination changed before overwrite: ' + name + '; recovery: ' + str(snapshot))
            write_generated(raw, path)
            if path.read_bytes() != raw:
                raise RuntimeError('Local read-back failed; recovery copy: ' + str(snapshot))
    return {'verified': True, 'backup': str(snapshot), **plan.details()}
