"""Fail-closed Switch destination checks; inspect local routes without probing peers."""
from __future__ import annotations

import ftplib
import ipaddress
from pathlib import PurePosixPath
import json
import re
import subprocess
import sys


def private_ipv4(value):
    try:
        address = ipaddress.IPv4Address(value.strip())
        if not any(address in ipaddress.IPv4Network(network) for network in
                   ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16')):
            raise ValueError('Not RFC1918')
        return str(address)
    except (ValueError, AttributeError):
        raise ValueError('Use a numeric RFC1918 private IPv4 address') from None


def require_direct_lan_route(host):
    """Reject gateways and virtual interfaces; never infer LAN from RFC1918 alone."""
    host = private_ipv4(host)
    try:
        if sys.platform == 'darwin':
            result = subprocess.run(['/sbin/route', '-n', 'get', host], capture_output=True,
                                    text=True, timeout=3, check=True)
            fields = dict(re.findall(r'^\s*([a-z]+):\s*(.+)$', result.stdout, re.MULTILINE))
            interface = fields.get('interface', '')
            direct = 'GATEWAY' not in fields.get('flags', '') and 'gateway' not in fields
            physical = re.fullmatch(r'en\d+', interface) is not None
        elif sys.platform.startswith('linux'):
            result = subprocess.run(['ip', '-j', 'route', 'get', host], capture_output=True,
                                    text=True, timeout=3, check=True)
            routes = json.loads(result.stdout)
            if not isinstance(routes, list) or len(routes) != 1 or not isinstance(routes[0], dict):
                raise ValueError('Invalid route result')
            route = routes[0]
            interface = route.get('dev', '')
            direct = bool(route) and not route.get('gateway') and route.get('type', 'unicast') == 'unicast'
            physical = re.fullmatch(r'(?:eth\d+|en[a-z0-9]+|wl[a-z0-9]+)', interface) is not None
        elif sys.platform == 'win32':
            script = ("$ErrorActionPreference='Stop';$r=Find-NetRoute -RemoteIPAddress '" + host + "';"
                      "$route=$r|Where-Object {$_.PSObject.Properties.Name -contains 'NextHop'};"
                      "if(@($route).Count -ne 1){throw 'Ambiguous route'};"
                      "$a=Get-NetAdapter -InterfaceIndex $route.InterfaceIndex;"
                      "@{direct=($route.NextHop -eq '0.0.0.0');physical=($a.HardwareInterface -and $a.Status -eq 'Up')}|ConvertTo-Json -Compress")
            result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', script],
                                    capture_output=True, text=True, timeout=3, check=True)
            route = json.loads(result.stdout)
            if not isinstance(route, dict):
                raise ValueError('Invalid route result')
            direct, physical = route.get('direct') is True, route.get('physical') is True
        else:
            raise ValueError('Direct LAN route validation is unavailable on this platform')
    except (OSError, subprocess.SubprocessError, ValueError, TypeError, KeyError, IndexError):
        raise ValueError('Could not verify a direct physical LAN route; no Switch traffic sent') from None
    if not direct or not physical:
        raise ValueError('Switch must be directly reachable on a physical LAN interface; gateways/VPN routes are blocked')
    return host


def read_ftp_file(ftp, path, *, limit=None, limit_error='Remote file exceeds its size limit',
                  existing_error='Existing destination cannot be read'):
    """Return None only when a successful parent listing confirms absence."""
    data = bytearray()
    def receive(block):
        if limit is not None and len(data) + len(block) > limit:
            raise RuntimeError(limit_error)
        data.extend(block)
    try:
        ftp.retrbinary('RETR ' + path, receive)
    except (ftplib.error_perm, ftplib.error_temp) as error:
        if str(error)[:3] not in ('450', '550'):
            raise
        parent = PurePosixPath(path).parent
        name = PurePosixPath(path).name
        if any(PurePosixPath(entry.rstrip('/')).name == name for entry in ftp.nlst(str(parent))):
            raise RuntimeError(existing_error + ': ' + path) from error
        return None
    return bytes(data)
