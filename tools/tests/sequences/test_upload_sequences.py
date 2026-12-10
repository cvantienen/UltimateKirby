"""Directional sync CLI rejects ambiguous/unconfirmed mutations."""
from unittest.mock import patch
import pytest
import sync_sequences as sync


def test_explicit_direction_target_confirmation_required_before_connection():
    with patch('sequence_transfer.connect') as connection:
        for args in ([], ['--direction', 'repo-to-switch', '--target', 'switch1'],
                     ['--direction', 'repo-to-switch', '--target', 'switch1', '--confirm']):
            with pytest.raises(SystemExit):
                sync.main(args)
        connection.assert_not_called()
