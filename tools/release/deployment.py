"""Validate and freeze the published Standard pair before any device operation."""
from __future__ import annotations
import hashlib
import json
from pathlib import Path
import re
import tool_paths

PLUGIN_DIR = tool_paths.PLUGIN_DIR


def regular_bytes(path: Path) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise RuntimeError(f"Release file missing or not a regular file: {path}")
    return path.read_bytes()


def verify_standard_summary(summary: bytes) -> None:
    try:
        text = summary.decode("utf-8")
    except UnicodeDecodeError as error:
        raise RuntimeError("Release summary must be UTF-8 text") from error
    labels = re.findall(r"^Build:[ \t]*([^\r\n]*)", text, re.MULTILINE | re.IGNORECASE)
    if len(labels) != 1 or labels[0].strip() != "Standard":
        raise RuntimeError("Release summary must contain exactly one Build: Standard label")


def unique_keys(entries):
    result = {}
    for key, value in entries:
        if key in result:
            raise RuntimeError(f"Duplicate key in release metadata: {key}")
        result[key] = value
    return result


def upload_payloads(source: Path, version: str | None = None):
    """Freeze and validate exactly the two plugins before device I/O."""
    if source.name != "Standard" or source.is_symlink() or source.parent.is_symlink() or not source.is_dir():
        raise RuntimeError(f"Expected a regular Standard build folder: {source}")
    try:
        metadata = json.loads(regular_bytes(source / "VALIDATION.json"), object_pairs_hook=unique_keys)
    except ValueError as error:
        raise RuntimeError("Standard validation metadata must be valid JSON") from error
    if not isinstance(metadata, dict) or metadata.get("build") != "Standard":
        raise RuntimeError("Expected Standard build metadata")
    build_id = metadata.get("build_id")
    if not isinstance(build_id, str) or (version is not None and build_id != version):
        raise RuntimeError("Release version does not match metadata")
    verify_standard_summary(regular_bytes(source / f"RELEASE_SUMMARY-{tool_paths.release_version(build_id)}.txt"))
    hashes = metadata.get("plugins")
    if not isinstance(hashes, dict) or set(hashes) != set(tool_paths.PLUGIN_NAMES):
        raise RuntimeError("Release metadata must identify both Standard plugins")
    payloads = []
    for name in tool_paths.PLUGIN_NAMES:
        plugin = source / PLUGIN_DIR / name
        if plugin.resolve() != source.resolve() / PLUGIN_DIR / name:
            raise RuntimeError('Symlinks are not supported in plugin paths')
        data = regular_bytes(plugin)
        tool_paths.validate_nro(data, name)
        if hashes[name] != hashlib.sha256(data).hexdigest():
            raise RuntimeError(f"{name} SHA-256 does not match release metadata")
        payloads.append((PLUGIN_DIR / name, data))
    if payloads[0][1] == payloads[1][1]:
        raise RuntimeError("Standard plugins cannot be identical")
    return tuple(payloads)


def selected_source(version: str) -> Path:
    source = tool_paths.release_root()
    upload_payloads(source, version)
    return source


def deploy(device, payloads, *, verify=False, backup=True):
    files = {'/' + path.as_posix(): data for path, data in payloads}
    for path, data in files.items():
        print(f'  {path} ({len(data):,} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})')
    originals = {path: device.read(path) for path in files}
    snapshot = None
    if originals != files:
        if verify:
            raise RuntimeError('Installed plugins do not match the Standard release')
        snapshot = device.publish(files, originals, backup=backup)
    for path in files:
        print(('Verified installed ' if verify else 'Uploaded and verified ') + path)
    transport = 'FTP' if device.name.startswith('ftp-') else 'MCP'
    operation = 'verification' if verify else 'update'
    print(f'{transport} {operation} complete: all {len(files)} files verified by read-back SHA-256.')
    return str(snapshot) if snapshot else None
