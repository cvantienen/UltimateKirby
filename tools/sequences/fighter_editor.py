"""Single-fighter text editing against a read-only Switch snapshot.

Unselected fighter/universal spans are preserved verbatim. Saving uses the
existing validated transfer plan, backup, concurrent-edit check and readback.
The destination retains its Switch MCP device throughout the edit.
"""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


from datetime import datetime, timezone
import difflib
from pathlib import Path
import re
import secrets
import shutil

import sequence_transfer as transfer
import switch_mcp
import sequence_validation
from sequence_validation import MAX_BYTES, validate_sequences
from sequence_sources import fighter_id, sections

HEADER = re.compile(rb'^\s*\[([^\]\r\n]+)\][ \t]*(?:#[^\r\n]*)?\r?$', re.M)


def index(data: bytes):
    data.decode('utf-8')  # Reject undecodable files rather than rewriting bytes.
    result = []
    for owner, start, end in sections(data):
        matches = list(HEADER.finditer(data[start:end]))
        if len(matches) != 1:
            raise ValueError('Cannot identify sequence section boundaries safely')
        result.append((owner, matches[0][1].decode(), start, end))
    return result


def fighter_sections(data: bytes, fighter: str):
    fighter = fighter_id(fighter)
    return [{'id': name, 'text': data[start:end].decode()}
            for owner, name, start, end in index(data) if owner == fighter]


def split_drafts(text: str) -> list:
    """Turn one edited block of fighter text back into per-section drafts."""
    raw = text.encode()
    spans = index(raw) if raw.strip() else []
    prefix = raw[:spans[0][2]] if spans else raw
    if any(line.strip() and not line.lstrip().startswith(b'#') for line in prefix.splitlines()):
        raise ValueError('Fields must appear under a section header')
    if prefix.strip():
        raise ValueError('Place comments under a section header so they remain part of the fighter draft')
    return [{'text': raw[start:end].decode()} for _, _, start, end in spans]


def merge(data: bytes, fighter: str, drafts: list):
    fighter = fighter_id(fighter)
    if not isinstance(drafts, list) or len(drafts) > 512:
        raise ValueError('Provide at most 512 sections for one fighter')
    replacement = []
    seen = set()
    for draft in drafts:
        if not isinstance(draft, dict) or not isinstance(draft.get('text'), str):
            raise ValueError('Every draft must contain section text')
        raw = draft['text'].encode()
        if len(raw) > MAX_BYTES:
            raise ValueError('Section exceeds sequence file size limit')
        spans = index(raw)
        if len(spans) != 1 or spans[0][0] != fighter:
            raise ValueError(f'Each section must belong only to {fighter}')
        name = spans[0][1]
        if name in seen:
            raise ValueError('Duplicate section: ' + name)
        # Allow comments/blank lines before the header, never orphaned fields.
        prefix = raw[:HEADER.search(raw).start()]
        if any(line.strip() and not line.lstrip().startswith(b'#') for line in prefix.splitlines()):
            raise ValueError('Fields must appear under a section header')
        seen.add(name)
        replacement.append(raw)
    spans = index(data)
    old = [(name, data[start:end]) for owner, name, start, end in spans if owner == fighter]
    # Preserve even a missing final newline for a completely unedited fighter.
    if [draft['text'].encode() for draft in drafts] == [raw for _, raw in old]:
        return data, {'added': [], 'removed': [], 'changed': []}
    newline = b'\r\n' if b'\r\n' in data else b'\n'
    body = b''.join(raw if raw.endswith(b'\n') or (i == len(replacement) - 1 and spans and spans[-1][0] == fighter)
                    else raw + newline for i, raw in enumerate(replacement))
    output = bytearray()
    cursor, inserted = 0, False
    for owner, _, start, end in spans:
        if owner != fighter:
            continue
        output.extend(data[cursor:start])
        if not inserted:
            output.extend(body)
            inserted = True
        cursor = end
    output.extend(data[cursor:])
    if not inserted and body:
        if output and not output.endswith(b'\n'):
            output.extend(b'\n')
        output.extend(body)
    updated = bytes(output)
    if len(updated) > MAX_BYTES:
        raise ValueError('Result exceeds sequence file size limit')
    before = dict(old)
    after = {name: updated[start:end] for owner, name, start, end in index(updated) if owner == fighter}
    # The preservation contract is checked independently of the replacement loop.
    other_before = [(name, data[start:end]) for owner, name, start, end in spans if owner != fighter]
    other_after = [(name, updated[start:end]) for owner, name, start, end in index(updated) if owner != fighter]
    if other_before != other_after:
        raise RuntimeError('Another fighter section would change; edit cancelled')
    return updated, {'added': [n for n in after if n not in before],
                     'removed': [n for n in before if n not in after],
                     'changed': [n for n in before if n in after and before[n] != after[n]]}


class Session:
    def __init__(self, directory: Path):
        self.directory = directory
        self.controls = {}
        self.original = None
        self.destination = None
        self.load_id = None
        self.loaded_at = None
        self.pending = None
        self.preview = None

    def loaded(self, data: bytes, destination):
        if len(data) > MAX_BYTES:
            raise ValueError('Sequence file exceeds size limit')
        index(data)
        self.controls = {}
        self.original, self.destination = data, destination
        self.load_id = secrets.token_hex(16)
        self.loaded_at = datetime.now(timezone.utc).isoformat()
        self.discard()

    def load(self, endpoint):
        """Read the endpoint once; later edits diff against this exact snapshot."""
        if transfer.folder(endpoint) or Path(endpoint.path).name == 'templates.toml':
            raise ValueError('Select an individual fighters/<name>.toml file for editing; folder sync is separate')
        data = endpoint.read() if endpoint.kind == 'live' else transfer.read(endpoint)
        if data is None:
            raise ValueError(f'No sequence file to edit at {endpoint.label()}')
        owner = Path(endpoint.path).stem
        if endpoint.kind == 'live' and not data.strip():
            # Missing SD files start as an unsaved, canonical fighter draft.
            data = f'[{owner}.settings]\n'.encode()
        sequence_validation.validate_toml(data, owner)
        controls = sequence_validation.validate_semantics(data, owner, editor=True)
        self.loaded(data, endpoint)
        self.controls = controls or {}
        return self.metadata()

    def discard(self):
        self.pending = self.preview = None
        if self.directory.exists():
            for folder in self.directory.iterdir():
                if re.fullmatch(r'[0-9a-f]{32}', folder.name) and folder.is_dir() and not folder.is_symlink():
                    shutil.rmtree(folder, ignore_errors=True)

    def requires_ready(self) -> bool:
        return self.destination is not None and self.destination.kind not in ('local', 'live')

    def metadata(self):
        if self.original is None:
            return None
        return {'load_id': self.load_id, 'loaded_at': self.loaded_at,
                'sha256': transfer.digest(self.original), 'bytes': len(self.original),
                'source': self.destination.label(),
                'requires_ready': self.requires_ready(),
                'fighters': sorted({owner for owner, _, _, _ in index(self.original) if owner != 'templates'}),
                'preview': self.preview}

    def get(self, fighter, load_id):
        if self.original is None or load_id != self.load_id:
            raise ValueError('Read the current sequence file into the editor first')
        fighter = fighter_id(fighter)
        sections = fighter_sections(self.original, fighter)
        return {'load_id': self.load_id, 'fighter': fighter, 'sections': sections,
                'text': ''.join(section['text'] for section in sections)}

    def prepare(self, fighter, drafts, load_id, request_id):
        self.discard()
        current = self.get(fighter, load_id)
        fighter = current['fighter']
        if fighter != Path(self.destination.path).stem:
            raise ValueError('Draft does not match the loaded fighter')
        updated, changes = merge(self.original, fighter, drafts)
        validate_sequences(updated)
        folder = self.directory / secrets.token_hex(16)
        folder.mkdir(parents=True)
        source = folder / Path(self.destination.path).name
        source.write_bytes(updated)
        plan = transfer.FolderPlan(transfer.Endpoint('local', str(source)), self.destination, fighter,
            {source.name: updated}, {source.name: self.original},
            f"Update only {fighter}: {len(changes['added'])} added, {len(changes['changed'])} changed, {len(changes['removed'])} deleted sections. Other fighters/templates preserved.")
        before = ''.join(d['text'] for d in current['sections'])
        after = ''.join(d['text'] for d in fighter_sections(updated, fighter))
        diff = ''.join(difflib.unified_diff(before.splitlines(True), after.splitlines(True), fromfile=f'{fighter} / loaded', tofile=f'{fighter} / proposed'))
        token = secrets.token_hex(16)
        self.pending = (token, plan)
        self.preview = {'plan_id': token, 'load_id': self.load_id, 'request_id': request_id,
                        'fighter': fighter, 'description': plan.description, 'changes': changes,
                        'diff': diff[:24000], 'diff_truncated': len(diff) > 24000,
                        'sha256': transfer.digest(updated), 'destination': self.destination.label(),
                        'requires_ready': self.requires_ready(),
                        'delete_fighter': bool(current['sections']) and not drafts}
        return self.preview

    def prepare_text(self, fighter, text, load_id, request_id):
        """Preview one edited text block instead of a pre-split section list."""
        if not isinstance(text, str):
            raise ValueError('Provide the edited fighter text')
        if self.original and b'\r\n' in self.original:
            text = text.replace('\r\n', '\n').replace('\n', '\r\n')
        return self.prepare(fighter, split_drafts(text), load_id, request_id)

    def commit(self, plan_id, *, confirmed=False, ready=False):
        if not confirmed:
            raise ValueError('Confirm the fighter replacement before writing')
        # A Switch destination still needs the game closed; a local repo edit does not.
        if self.requires_ready() and not ready:
            raise ValueError('Close Smash on the destination Switch first')
        if not self.pending or plan_id != self.pending[0]:
            raise ValueError('Preview the fighter edit first')
        plan = self.pending[1]
        updated = plan.source_files[Path(plan.destination.path).name]
        if plan.destination.kind == 'live':
            snapshot = switch_mcp.backup_files('live', {plan.destination.path: self.original}) if updated != self.original else None
            plan.destination.save(updated)
            result = {'verified': True, 'reloaded': True, 'backup': str(snapshot) if snapshot else None}
        else:
            result = transfer.commit(plan)
        self.loaded(updated, plan.destination)
        return result
