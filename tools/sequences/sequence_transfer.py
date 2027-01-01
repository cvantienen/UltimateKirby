"""Explicit configuration-folder or fighter transfers with immutable previews."""
from __future__ import annotations
import sys
from pathlib import Path, PurePosixPath
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
from dataclasses import dataclass
from types import MappingProxyType
from collections.abc import Mapping
import re
import switch_mcp
from sequence_sources import MAX_BYTES, RESERVED_FIGHTER_IDS, read_config, valid_fighter_id, write_generated
from sequence_validation import validate_catalog
from workbench_history import digest

ACTIVE = '/ultimate/kirby_assist'


@dataclass(frozen=True)
class Endpoint:
    kind: str
    path: str
    device: switch_mcp.Device | None = None

    def __post_init__(self):
        if self.kind == 'local':
            if self.device is not None:
                raise ValueError('Local endpoint cannot use a Switch device')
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
            if self.device is None or not re.fullmatch(r'switch(?:[0-9]+|[-_][a-zA-Z0-9_-]+)?|' + switch_mcp.FTP_NAME, self.kind):
                raise ValueError('Select a named Switch MCP server or FTP device')

    def label(self):
        return self.path if self.kind == 'local' else f'{self.kind} {self.path}'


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
        if include_templates and 'templates.toml' in endpoint.device.names(endpoint.path):
            names.append('templates.toml')
        for name in endpoint.device.names(endpoint.path + '/fighters'):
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
        return endpoint.device.read(path, MAX_BYTES)
    path = Path(path)
    root = Path(endpoint.path) if folder(endpoint) else path.parent
    if path.is_symlink() or root.is_symlink() or path.parent.is_symlink():
        raise ValueError('Symlink configuration files are unsupported')
    try:
        return read_config(path)
    except FileNotFoundError:
        return None


def validate_projection(endpoint, selected):
    """Include retained documents in preflight, never in the write set."""
    root = endpoint
    if not folder(root):
        path = PurePosixPath(endpoint.path)
        if path.name == 'templates.toml':
            directory = path.parent
        elif path.parent.name == 'fighters':
            directory = path.parent.parent
        else:
            # Standalone local editor file outside an installation.
            validate_catalog(selected)
            return
        root = Endpoint(endpoint.kind, str(directory), endpoint.device)
    projected = dict(selected)
    try:
        existing = file_names(root)
    except RuntimeError:
        if not root.device or not root.device.missing(root.path + '/fighters'):
            raise
        # A fresh installation can still have a templates file.
        existing = [] if root.device.missing(root.path + '/templates.toml') else ['templates.toml']
    owners = {PurePosixPath(name).name for name in selected}
    for name in existing:
        if PurePosixPath(name).name not in owners:
            projected[name] = read_file(root, name)
    validate_catalog(projected)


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
    source_files: Mapping[str, bytes]
    originals: Mapping[str, bytes | None]
    description: str
    parts: tuple[str, ...] | None = None

    def __post_init__(self):
        object.__setattr__(self, 'source_files', MappingProxyType(dict(self.source_files)))
        object.__setattr__(self, 'originals', MappingProxyType(dict(self.originals)))

    def changes(self):
        return {name: raw for name, raw in self.source_files.items() if raw != self.originals[name]}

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
    plans: tuple[FolderPlan, ...]

    def __post_init__(self):
        object.__setattr__(self, 'plans', tuple(self.plans))

    @property
    def description(self):
        return ' / '.join(f'{p.destination.kind}: {p.description}' for p in self.plans)

    def details(self):
        files = [dict(file, device=plan.destination.kind)
                 for plan in self.plans for file in plan.file_details()]
        destinations = ' + '.join(plan.destination.label() for plan in self.plans)
        return _transfer_details(self.plans[0].source.label(), destinations, files)


def read_files(endpoint, names):
    return {name: read_file(endpoint, name) for name in names}


def prepare(source, destination, fighter=None, *, parts=None):
    return prepare_many(source, [destination], fighter, parts=parts)[0]


def prepare_many(source, destinations, fighter=None, *, parts=None):
    seen = set()
    for endpoint in [source, *destinations]:
        keys = {(endpoint.kind, endpoint.path)}
        if endpoint.device is not None:
            keys.add((id(endpoint.device), endpoint.path))
        if seen.intersection(keys):
            raise ValueError('Select distinct source and destination devices or folders')
        seen.update(keys)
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
    plans = []
    for destination in destinations:
        validate_projection(destination, files)
        originals = read_files(destination, files)
        changed = sum(raw != originals[name] for name, raw in files.items())
        plans.append(FolderPlan(source, destination, fighter, files, originals,
                                f'{changed} changed, {len(files) - changed} identical. Unselected files stay untouched.',
                                tuple(parts) if parts is not None else None))
    return plans


def commit(plan, backup=True):
    if isinstance(plan, SwitchPair):
        results = commit_many(plan.plans, backup)
        return {'destinations': results, 'unchanged': all(r.get('unchanged') for r in results)}
    return commit_many([plan], backup)[0]


def commit_many(plans, backup):
    # Freeze one source and preflight every destination before writing to any device.
    first = plans[0]
    if file_names(first.source, first.fighter, first.parts) != sorted(first.source_files):
        raise RuntimeError('Source file selection changed after preview')
    current = read_files(first.source, first.source_files)
    for name, raw in first.source_files.items():
        if current[name] != raw:
            raise RuntimeError('Source changed after preview: ' + name)
    for plan in plans:
        if plan.source != first.source or plan.source_files != first.source_files:
            raise ValueError('All destinations must share the same previewed source')
        latest = read_files(plan.destination, plan.originals)
        for name, original in plan.originals.items():
            if latest[name] != original:
                raise RuntimeError('Destination changed after preview: ' + plan.destination.label() + ' / ' + name)
        validate_projection(plan.destination, plan.source_files)
    local_originals = {}
    for index, plan in enumerate(plans, 1):
        changed = plan.changes()
        if not changed:
            continue
        if plan.destination.device is not None:
            if len(plans) > 1:
                plan.destination.device.require_closed()
        elif backup:
            prefix = f'{index}/' if len(plans) > 1 else ''
            local_originals.update({prefix + name: plan.originals[name] for name in changed})
    snapshot = switch_mcp.backup_files('sequences', local_originals) if local_originals else None
    results = []
    for plan in plans:
        try:
            results.append(write_changes(plan, backup, snapshot))
        except Exception as error:
            if len(plans) == 1:
                raise
            done = ', '.join(item['destination'] for item in results) or 'none'
            raise RuntimeError(f'Completed: {done}. Failed at {plan.destination.label()}: {error}. '
                               f'Inspect backups in {tool_paths.backup_root()} and preview again.') from error
    return results


def write_changes(plan, backup, snapshot):
    files = plan.changes()
    if not files:
        return {'unchanged': True, **plan.details()}
    originals = {name: plan.originals[name] for name in files}
    endpoint = plan.destination
    if endpoint.kind != 'local':
        changes = {path_for(endpoint, name): raw for name, raw in files.items()}
        before = {path_for(endpoint, name): raw for name, raw in originals.items()}
        snapshot = endpoint.device.publish(changes, before, backup=backup)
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
