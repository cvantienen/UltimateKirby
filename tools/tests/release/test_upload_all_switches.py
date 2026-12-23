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
    for target, call in zip(('switch1', 'switch2'), run.call_args_list, strict=True):
        assert call.args[0][call.args[0].index('--target') + 1] == target
        assert '--config-direction' in call.args[0]
        assert '--fighter' in call.args[0]
        assert '--confirm-config' in call.args[0]


def test_no_backup_is_forwarded_to_every_target():
    options = upload.parse_options(['-v', '1.7.6', '--no-backup'])
    with patch.object(upload, 'parse_options', return_value=options), patch.object(upload.subprocess, 'run') as run:
        run.return_value.returncode = 0
        upload.main()
    assert len(run.call_args_list) == 2
    assert all('--no-backup' in call.args[0] for call in run.call_args_list)


def test_diagnostic_is_forwarded_only_when_explicitly_selected():
    options = upload.parse_options(['-v', '1.7.6', '--diagnostic', '--dry-run'])
    with patch.object(upload, 'parse_options', return_value=options), patch.object(upload.subprocess, 'run') as run:
        run.return_value.returncode = 0
        upload.main()
    assert all('--diagnostic' in call.args[0] and '--dry-run' in call.args[0]
               for call in run.call_args_list)


def test_saved_hosts_and_ports_used_and_dry_run_does_not_claim_verification(tmp_path, capsys):
    (tmp_path / "preferences.json").write_text('{"switch1_host":"10.1.1.9","switch1_port":5050}')
    options = upload.parse_options(["-v", "1.7.6", "--dry-run"])
    with patch.object(upload, "parse_options", return_value=options), patch.object(upload.subprocess, "run") as run:
        run.return_value.returncode = 0
        upload.main()
    args = run.call_args_list[0].args[0]
    assert "10.1.1.9" in args and args[args.index("--port") + 1] == "5050"
    assert "verified" not in capsys.readouterr().out


def test_invalid_or_duplicate_routes_fail_before_first_upload(tmp_path):
    import pytest
    options = upload.parse_options(["-v", "1.7.6"])
    for prefs in ("bad json", '{"switch2_port":0}', '{"switch2_host":"192.168.1.106"}'):
        (tmp_path / "preferences.json").write_text(prefs)
        with patch.object(upload, "parse_options", return_value=options), patch.object(upload.subprocess, "run") as run:
            with pytest.raises(SystemExit, match="Invalid saved"):
                upload.main()
            run.assert_not_called()
