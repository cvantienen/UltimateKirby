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
from sequence_sources import MAX_BYTES, RESERVED_FIGHTER_IDS, read_config, valid_fighter_id, write_generated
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
            if path.suffix and path.name != 'templates.toml':
                if path.suffix != '.toml' or not valid_fighter_id(path.stem):
                    raise ValueError('Use a config folder, templates.toml or fighter TOML file')
            object.__setattr__(self, 'path', str(path))
        else:
            if self.path not in (ACTIVE, ACTIVE + '/templates.toml') and not (
                    re.fullmatch(ACTIVE + r'/fighters/[a-z][a-z0-9_]*\.toml', self.path)
                    and valid_fighter_id(PurePosixPath(self.path).stem)):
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
    return not endpoint.path.endswith('.toml')


def file_names(endpoint, fighter=None, parts=None, *, include_templates=True):
    if parts is not None:
        if not parts or not set(parts) <= {'fighters', 'config'} or fighter or not folder(endpoint):
            raise ValueError('Choose configuration parts for a folder transfer')
        names = []
        if 'config' in parts:
            names.append('templates.toml')
        if 'fighters' in parts:
            names += [name for name in file_names(endpoint, include_templates=False) if name.startswith('fighters/')]
            if not any(name.startswith('fighters/') for name in names):
                raise ValueError('No fighter TOML files found in source')
        return sorted(names)
    if fighter:
        if not valid_fighter_id(fighter):
            raise ValueError('Invalid fighter ID')
        return ['fighters/' + fighter + '.toml'] if folder(endpoint) else [PurePosixPath(endpoint.path).name]
    if not folder(endpoint):
        name = PurePosixPath(endpoint.path).name
        if name != 'templates.toml' and name[:-5] in RESERVED_FIGHTER_IDS:
            raise ValueError('Invalid fighter filename')
        return [name]
    names = []
    if endpoint.kind == 'local':
        root = Path(endpoint.path)
        if root.is_symlink() or (root / 'fighters').is_symlink():
            raise ValueError('Symlink configuration folders are unsupported')
        templates = root / 'templates.toml'
        if include_templates and (templates.exists() or templates.is_symlink()):
            names.append('templates.toml')
        names += ['fighters/' + path.name for path in sorted((root / 'fighters').glob('*.toml'))]
    else:
        with connect(endpoint) as ftp:
            if include_templates and any(PurePosixPath(entry).name == 'templates.toml'
                                         for entry in ftp.nlst(endpoint.path)):
                names.append('templates.toml')
            directory = endpoint.path + '/fighters'
            # Listing failure is not interpreted as an empty configuration folder.
            entries = ftp.nlst(directory)
            for entry in entries:
                name = PurePosixPath(entry.rstrip('/')).name
                if name.endswith('.toml'):
                    if not valid_fighter_id(name[:-5]):
                        raise ValueError('Invalid remote fighter filename')
                    names.append('fighters/' + name)
    return sorted(set(names))


def path_for(endpoint, name):
    return str(PurePosixPath(endpoint.path) / name) if folder(endpoint) else endpoint.path


def read_file(endpoint, name):
    path = path_for(endpoint, name)
    if endpoint.kind != 'local':
        with connect(endpoint) as ftp:
            return remote_read(ftp, path)
    path = Path(path)
    root = Path(endpoint.path) if folder(endpoint) else path.parent
    if path.is_symlink() or root.is_symlink() or path.parent.is_symlink():
        raise ValueError('Symlink configuration files are unsupported')
    try:
        return read_config(path)
    except FileNotFoundError:
        return None


def validate_file(name, data):
    owner = None if name == 'templates.toml' else PurePosixPath(name).stem
    if owner is not None and not valid_fighter_id(owner):
        raise ValueError('Invalid fighter filename')
    validate_document(data, owner)


def read(endpoint):
    """Single-document editor read; folder transfers use per-file snapshots."""
    name = 'templates.toml' if folder(endpoint) else PurePosixPath(endpoint.path).name
    return read_file(endpoint, name)


def _transfer_details(source, destination, files):
    return {
        'source': source,
        'destination': destination,
        'files': files,
        'bytes': sum(file['bytes'] for file in files),
        'changed_bytes': sum(file['bytes'] for file in files if file['status'] != 'unchanged'),
    }


@dataclass(frozen=True)
class FolderPlan:
    source: Endpoint
    destination: Endpoint
    fighter: str | None
    source_files: dict
    originals: dict
    description: str
    parts: tuple[str, ...] | None = None

    def file_details(self):
        for name, data in self.source_files.items():
            original = self.originals[name]
            status = 'new' if original is None else 'unchanged' if original == data else 'replace'
            yield {'path': name, 'bytes': len(data), 'status': status,
                   'sha256': digest(data), 'original_sha256': digest(original) if original is not None else None}

    def details(self):
        return {'fighter': self.fighter, **_transfer_details(
            self.source.label(), self.destination.label(), list(self.file_details()))}


@dataclass(frozen=True)
class SwitchPair:
    plans: list

    @property
    def description(self):
        return ' / '.join(f'{p.destination.kind}: {p.description}' for p in self.plans)

    def details(self):
        files = [dict(file, device=plan.destination.kind)
                 for plan in self.plans for file in plan.file_details()]
        destinations = ' + '.join(plan.destination.label() for plan in self.plans)
        return _transfer_details(self.plans[0].source.label(), destinations, files)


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
        key = (device, endpoint.path)
        if key in seen:
            raise ValueError('Select distinct source and destination devices or folders')
        seen.add(key)
        if folder(source) != folder(endpoint):
            raise ValueError('Choose two configuration folders or two matching TOML files')
        if not folder(source) and PurePosixPath(endpoint.path).name != PurePosixPath(source.path).name:
            raise ValueError('TOML filenames must match')
    if fighter and not folder(source) and PurePosixPath(source.path).stem != fighter:
        raise ValueError('Selected fighter does not match the source file')
    files = read_files(source, file_names(source, fighter, parts))
    if not files:
        raise ValueError('No fighter or template TOML files found in source')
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


def publish_remote(ftp, changes, originals):
    """Stage the whole selection before moving any live file on this device."""
    token = secrets.token_hex(12)
    staged = {}
    moved = {}
    published = set()
    try:
        for path, data in changes.items():
            ensure_parent(ftp, path)
            staged[path] = path + '.' + token + '.pending'
            store_verified(ftp, staged[path], data)
        for path, data in changes.items():
            if remote_read(ftp, path) != originals[path]:
                raise RuntimeError('Destination changed before overwrite: ' + path)
            if originals[path] is not None:
                backup = path + '.' + token + '.rollback'
                # Keep the recovery name even if the rename succeeded but its reply was lost.
                moved[path] = backup
                ftp.rename(path, backup)
                if remote_read(ftp, backup) != originals[path]:
                    raise RuntimeError('Destination changed during replacement: ' + path)
            ftp.rename(staged[path], path)
            del staged[path]
            published.add(path)
            if remote_read(ftp, path) != data:
                raise RuntimeError('Published file verification failed: ' + path)
    except Exception as error:
        failures = []
        for path in reversed(changes):
            try:
                if path in published:
                    if remote_read(ftp, path) != changes[path]:
                        raise RuntimeError('Published file changed; refusing to remove it')
                    ftp.delete(path)
                if path in moved:
                    current = remote_read(ftp, path)
                    if current == originals[path] and remote_read(ftp, moved[path]) is None:
                        continue
                    if current is not None:
                        raise RuntimeError('Destination occupied')
                    ftp.rename(moved[path], path)
                    if remote_read(ftp, path) != originals[path]:
                        raise RuntimeError('Restored file differs from preview; inspect destination')
            except Exception as failure:
                failures.append(f'{moved.get(path, path)}: {failure}')
        if failures:
            raise RuntimeError(f'{error}; recovery required: ' + '; '.join(failures)) from error
        raise
    finally:
        for temporary in staged.values():
            try:
                ftp.delete(temporary)
            except ftplib.all_errors:
                pass
    for backup in moved.values():
        try:
            ftp.delete(backup)
        except ftplib.all_errors as error:
            raise RuntimeError(f'Files verified; remove retained recovery file {backup}: {error}') from error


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
    snapshot = Path(backup_root) / secrets.token_hex(12) if backup_root is not None else None
    if snapshot is not None:
        snapshot.mkdir(parents=True)
        for name, original in originals.items():
            if original is not None:
                write_generated(original, snapshot / 'before' / name)
                if (snapshot / 'before' / name).read_bytes() != original:
                    raise RuntimeError('Local backup verification failed')
    endpoint = plan.destination
    if endpoint.kind != 'local':
        with connect(endpoint) as ftp:
            changes = {path_for(endpoint, name): raw for name, raw in files.items()}
            before = {path_for(endpoint, name): raw for name, raw in originals.items()}
            try:
                publish_remote(ftp, changes, before)
            except Exception as error:
                if snapshot is not None:
                    raise RuntimeError(f'{error}; host backup: {snapshot}') from error
                raise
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
    return {'verified': True, 'backup': str(snapshot) if snapshot is not None else None, **plan.details()}
