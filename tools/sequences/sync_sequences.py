#!/usr/bin/env python3
"""Explicit repo->Switch or Switch->repo TOML synchronization (never automatic)."""
from __future__ import annotations
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import argparse
import sequence_sources as sources
from lan_network import load_routes, saved_route
ACTIVE = '/ultimate/kirby_assist'
BACKUP_ROOT = sources.ROOT.parent / (sources.ROOT.name + '-workbench-state') / 'sequence-backups'


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--direction', required=True, choices=('repo-to-switch', 'switch-to-repo'))
    parser.add_argument('--target', required=True, choices=('switch1', 'switch2'))
    parser.add_argument('--repo', type=Path, default=sources.SOURCE.parent)
    parser.add_argument('--fighter', type=sources.fighter_id)
    parser.add_argument('--port', type=int)
    parser.add_argument('--dry-run', action='store_true', help='read and preview only, no writes')
    parser.add_argument('--confirm', action='store_true', help='confirm applying the printed immutable preview')
    parser.add_argument('--backup', action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument('--smash-closed', action='store_true')
    args = parser.parse_args(argv)
    if not args.dry_run and not args.confirm:
        parser.error('Use --dry-run to preview or --confirm to apply')
    if not args.dry_run and args.direction == 'repo-to-switch' and not args.smash_closed:
        parser.error('Close Smash and use --smash-closed before replacing device configuration')
    from sequence_transfer import Endpoint, prepare, commit
    local = Endpoint('local', str(args.repo))
    host, port = saved_route(load_routes(sources.ROOT), args.target)
    remote = Endpoint(args.target, ACTIVE, port if args.port is None else args.port, host)
    source, destination = (local, remote) if args.direction == 'repo-to-switch' else (remote, local)
    plan = prepare(source, destination, args.fighter)
    print(plan.description)
    print(plan.details())
    if not args.dry_run:
        print(commit(plan, BACKUP_ROOT if args.backup else None))

if __name__ == '__main__':
    main()
