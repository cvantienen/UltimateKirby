"""Text-only connection evidence, independent of editable endpoint drafts."""
from __future__ import annotations

import json


def telemetry_channel(endpoint):
    port = str(endpoint or '').rpartition(':')[2]
    return {'4244': 'Unified Kirby telemetry · Switch UDP 4244'}.get(port, 'Telemetry · custom / unknown UDP endpoint')


def connection_summary(lan, live, receiver_ready, receiver_status, endpoint, data, elapsed_ms, frozen):
    event_endpoint = f"{lan.get('host') or 'not configured'}:{lan.get('port', 4244)}"
    connected = bool(lan.get('connected'))
    receiving = connected and bool(live.get('receiving'))
    fresh = receiver_ready and elapsed_ms < 250 and data.get('status') == 'streaming'
    stream = ('Fresh observations' if fresh else 'Stale / retained observations' if data.get('session') or data.get('objects')
              else 'Waiting for observations' if receiver_ready else 'No active receiver')
    return '\n'.join([
        f"Editor / native event logs · UDP {lan.get('port', 4244)} · {event_endpoint}",
        f"Connection: {'Connected' if connected else 'Disconnected'} · Event capture: {'Receiving' if receiving else 'Paused / inactive'} · Native ring dropped: {live.get('dropped', 0)}",
        f"{telemetry_channel(endpoint)} · Subscription: {endpoint or 'none confirmed'}",
        f"Receiver: {'Ready' if receiver_ready else 'Inactive / unavailable'} · Telemetry capture: {stream}",
        f"Telemetry display: {'FROZEN snapshot; ages advance' if frozen else 'Following observations'} · Display freeze never stops capture",
        f"Receiver detail: {receiver_status}",
        f"Event error: {live.get('error') or 'none reported'}",
    ])


def archive_summary(text):
    """Archives are retained evidence, never proof of an active connection."""
    for line in reversed(text.splitlines()):
        try:
            record = json.loads(line)
        except (ValueError, TypeError):
            continue
        if not isinstance(record, dict):
            continue
        source = record.get('source') or 'not recorded'
        received = record.get('received_at') or record.get('received_unix_us') or 'not recorded'
        return f'ARCHIVE / retained capture · Source: {source} · Received timestamp: {received} · Not a live connection indicator'
    return 'ARCHIVE / retained capture · Source / timestamp unavailable · Not a live connection indicator'
