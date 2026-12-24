"""Offline route fixtures; no route commands or peer requests."""
import subprocess
from unittest.mock import Mock, patch

import pytest
import lan_network


@pytest.mark.parametrize('host', ['8.8.8.8', '127.0.0.1', '169.254.1.1', '::1', 'localhost'])
def test_telemetry_destinations_are_private_ipv4(host):
    with pytest.raises(ValueError):
        lan_network.private_ipv4(host)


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


@pytest.mark.parametrize('platform,output', [
    ('linux', 'null'), ('linux', '{}'), ('linux', '[null]'),
    ('linux', '[{"dev":null}]'), ('win32', '[]'), ('win32', 'null'),
])
def test_malformed_route_results_fail_closed(platform, output):
    with patch('lan_network.sys.platform', platform), \
         patch('lan_network.subprocess.run', return_value=Mock(stdout=output)):
        with pytest.raises(ValueError, match='no Switch traffic'):
            ORIGINAL_ROUTE_CHECK('10.0.0.2')
