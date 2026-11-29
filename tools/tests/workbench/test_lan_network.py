"""Offline route fixtures; no route commands or peer requests."""
import argparse
import subprocess
from unittest.mock import Mock, patch

import pytest
import lan_network
from upload_switch import ftp_ip
from sequence_transfer import Endpoint


@pytest.mark.parametrize('host', ['8.8.8.8', '127.0.0.1', '169.254.1.1', '::1', 'localhost'])
def test_ftp_destinations_are_private_ipv4(host):
    with pytest.raises(argparse.ArgumentTypeError):
        ftp_ip(host)
    with pytest.raises(ValueError):
        Endpoint('diagnostic', '/ultimate/kirby_assist/sequences.txt', address=host)


@pytest.mark.parametrize('output,accepted', [
    ('interface: en0\nflags: <UP,HOST,LLINFO>\n', True),
    ('gateway: 192.168.1.1\ninterface: en0\nflags: <UP,GATEWAY>\n', False),
    ('interface: utun2\nflags: <UP,HOST>\n', False),
    ('interface: bridge0\nflags: <UP,HOST>\n', False),
    ('', False),
])
def test_macos_direct_physical_route_only(output, accepted):
    # Import the original function: shared legacy fixtures bypass actual routing.
    with patch('lan_network.sys.platform', 'darwin'), patch('lan_network.subprocess.run', return_value=Mock(stdout=output)) as run:
        if accepted:
            assert ORIGINAL_ROUTE_CHECK('192.168.1.128') == '192.168.1.128'
        else:
            with pytest.raises(ValueError):
                ORIGINAL_ROUTE_CHECK('192.168.1.128')
        assert run.call_args.args[0] == ['/sbin/route', '-n', 'get', '192.168.1.128']


ORIGINAL_ROUTE_CHECK = lan_network.require_direct_lan_route


def test_route_command_failure_blocks_traffic():
    with patch('lan_network.sys.platform', 'darwin'), patch('lan_network.subprocess.run', side_effect=subprocess.TimeoutExpired('route', 3)):
        with pytest.raises(ValueError, match='no Switch traffic'):
            ORIGINAL_ROUTE_CHECK('192.168.1.128')


@pytest.mark.parametrize('route,accepted', [
    ({'dev': 'enp1s0', 'type': 'unicast'}, True),
    ({'dev': 'wlan0', 'type': 'unicast'}, True),
    ({'dev': 'enp1s0', 'gateway': '10.0.0.1'}, False),
    ({'dev': 'tun0'}, False),
    ({'dev': 'lo', 'type': 'local'}, False),
])
def test_linux_routes_reject_gateway_and_virtual_device(route, accepted):
    import json
    with patch('lan_network.sys.platform', 'linux'), patch('lan_network.subprocess.run', return_value=Mock(stdout=json.dumps([route]))):
        if accepted:
            assert ORIGINAL_ROUTE_CHECK('10.0.0.2') == '10.0.0.2'
        else:
            with pytest.raises(ValueError):
                ORIGINAL_ROUTE_CHECK('10.0.0.2')


@pytest.mark.parametrize('direct,physical,accepted', [(True, True, True), (False, True, False), (True, False, False)])
def test_windows_routes_require_on_link_hardware_adapter(direct, physical, accepted):
    import json
    with patch('lan_network.sys.platform', 'win32'), patch('lan_network.subprocess.run', return_value=Mock(stdout=json.dumps({'direct': direct, 'physical': physical}))):
        if accepted:
            assert ORIGINAL_ROUTE_CHECK('10.0.0.2') == '10.0.0.2'
        else:
            with pytest.raises(ValueError):
                ORIGINAL_ROUTE_CHECK('10.0.0.2')


def test_udp_checks_route_before_connect_and_sets_single_hop_ttl():
    from workbench import LanDatagramPeer
    peer = LanDatagramPeer(lambda: 1, 1024)
    peer.peer = Mock()
    with patch('lan_network.require_direct_lan_route', side_effect=ValueError('Gateway blocked')):
        with pytest.raises(ValueError):
            peer.connect(('10.0.0.2', 4242))
    peer.peer.connect.assert_not_called()
    with patch('lan_network.require_direct_lan_route', return_value='10.0.0.2'):
        peer.connect(('10.0.0.2', 4242))
    import socket
    peer.peer.setsockopt.assert_called_once_with(socket.IPPROTO_IP, socket.IP_TTL, 1)
    peer.peer.connect.assert_called_once_with(('10.0.0.2', 4242))


def test_telemetry_checks_route_before_forwarding():
    from workbench_telemetry import TelemetryViewer
    viewer = TelemetryViewer(None)
    viewer.process, viewer.ready, viewer.port = Mock(), True, 8765
    viewer.process.poll.return_value = None
    with patch('lan_network.require_direct_lan_route', side_effect=ValueError('VPN blocked')) as check, patch('workbench_telemetry.http.client.HTTPConnection') as http:
        with pytest.raises(ValueError, match='VPN blocked'):
            viewer.request('/connect?endpoint=192.168.1.128:4243', 'POST')
        check.assert_called_once_with('192.168.1.128')
        http.assert_not_called()
