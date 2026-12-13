"""Multi-device uploader forwards explicit options, never infers configuration."""
from unittest.mock import patch
import upload_all_switches as upload


def test_default_only_forwards_selected_release():
    options = upload.parse_options(['-v', '1.7.6'])
    with patch.object(upload, 'parse_options', return_value=options), patch.object(upload.subprocess, 'run') as run:
        run.return_value.returncode = 0
        upload.main()
    assert run.call_count == 2
    for call in run.call_args_list:
        args = call.args[0]
        assert '--config-direction' not in args
        assert '--replace-sequences' not in args


def test_explicit_direction_fighter_and_confirmation_forwarded():
    options = upload.parse_options(['-v', '1.7.6', '--config-direction', 'repo-to-switch', '--fighter', 'kirby', '--confirm-config', '--smash-closed'])
    with patch.object(upload, 'parse_options', return_value=options), patch.object(upload.subprocess, 'run') as run:
        run.return_value.returncode = 0
        upload.main()
    for call in run.call_args_list:
        assert '--config-direction' in call.args[0]
        assert '--fighter' in call.args[0]
        assert '--confirm-config' in call.args[0]


def test_diagnostic_is_forwarded_only_when_explicitly_selected():
    options = upload.parse_options(['-v', '1.7.6', '--diagnostic', '--dry-run'])
    with patch.object(upload, 'parse_options', return_value=options), patch.object(upload.subprocess, 'run') as run:
        run.return_value.returncode = 0
        upload.main()
    assert all('--diagnostic' in call.args[0] and '--dry-run' in call.args[0]
               for call in run.call_args_list)
