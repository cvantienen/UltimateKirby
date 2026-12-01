"""Split-source assembly and recovery tests; no mod builds or network calls."""
import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sequence_sources as sources
import sequence_transfer as transfer
import build_variants as builder

UNIVERSAL=b'[universal.settings]\nenabled=true\n\n[template.shield]\nname=Shield\nstart_delay=0\nactions=input:zr:0:0:4\n'
KIRBY=b'[kirby.neutral.jab]\nstart_delay=3\nactions=jab:4\ndefault=true\n'
BOWSER=b'[bowser.settings]\n[bowser.roll.chase]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_b:4,drift:opponent:1:69\n'


def fixture(root):
    path=root/'sequences.txt';path.write_bytes(UNIVERSAL)
    (root/'fighters').mkdir()
    (root/'fighters/kirby.txt').write_bytes(KIRBY)
    (root/'fighters/bowser.txt').write_bytes(BOWSER)
    return path


class SequenceSourceTests(unittest.TestCase):
    def test_default_paths_follow_selected_checkout_without_touching_original(self):
        original_source, original_output = sources.SOURCE, sources.GENERATED
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = fixture(root)
            output = root / 'assembled' / 'sequences.txt'
            with patch.object(sources, 'SOURCE', source), patch.object(sources, 'GENERATED', output):
                data = sources.assemble()
                self.assertIn(KIRBY.strip(), data)
                sources.write_generated(data)
                self.assertEqual(output.read_bytes(), data)
        self.assertEqual(sources.SOURCE, original_source)
        self.assertEqual(sources.GENERATED, original_output)

    def test_current_bundle_matches_all_90_owned_sources_and_keeps_templates_universal(self):
        data=sources.assemble()
        self.assertEqual(data,sources.GENERATED.read_bytes())
        self.assertTrue(data.endswith(b'\n'))
        self.assertFalse(data.endswith(b'\n\n'))
        self.assertEqual(len(list((sources.SOURCE.parent/'fighters').glob('*.txt'))),90)
        self.assertEqual(set(sources.split_bundle(sources.SOURCE.read_bytes())),{'universal'})
        for file in (sources.SOURCE.parent/'fighters').glob('*.txt'):
            self.assertEqual(set(sources.split_bundle(file.read_bytes())),{file.stem})
        self.assertIn(b'[template.up_b_chase]',data)

    def test_restore_comments_reapplies_only_comments_for_matching_sections_and_settings(self):
        reference = ("# Repository overview\n"
                    "[universal.settings] # shared settings\n"
                    "# Keep this documented\n" "enabled=true # default stays on\n"
                    "[kirby.neutral.jab]\n" "# Jab timing\n" "start_delay=3\n"
                    "[yoshi.roll.p]\n" "actions=roll\n").encode()
        silent = ("[universal.settings]\n" "enabled=false\n"
                  "[kirby.neutral.jab]\n" "start_delay=8\n"
                  "[newcomer.neutral.a]\n" "actions=jump\n").encode()
        restored = sources.restore_comments(reference, silent)
        self.assertIn(b"# Repository overview\n[universal.settings]", restored)
        self.assertIn(b"[universal.settings] # shared settings", restored)
        self.assertIn(b"# Keep this documented\n", restored)
        self.assertIn(b"enabled=false # default stays on", restored)
        self.assertIn(b"# Jab timing\nstart_delay=8", restored)
        self.assertNotIn(b"[yoshi.roll.p]", restored)
        self.assertIn(b"[newcomer.neutral.a]", restored)

    def test_restore_comments_keeps_section_ownership_and_is_repeat_safe(self):
        reference = (b'# Overview\n[lucina.drop.shield]\nactions=shield:255\n'
                     b'# Fair timing\n# Fair timing\n[lucina.drop.fair]\n'
                     b'# Startup\nstart_delay=3\nactions=forward_air:4\n# End note\n')
        incoming = (b'# Download overview\n[lucina.drop.fair]\n# Startup\n'
                    b'start_delay=8\nactions=forward_air:4\n'
                    b'[lucina.drop.shield]\nactions=shield:255\n')
        restored = sources.restore_comments(reference, incoming)
        self.assertIn(b'# Fair timing\n[lucina.drop.fair]', restored)
        self.assertNotIn(b'# Fair timing\n[lucina.drop.shield]', restored)
        self.assertEqual(restored.count(b'# Fair timing'), 1)
        self.assertEqual(restored.count(b'# Startup'), 1)
        self.assertIn(b'# Download overview', restored)
        self.assertIn(b'start_delay=8', restored)
        self.assertEqual(sources.strip_comments(restored), sources.strip_comments(incoming))
        for _ in range(4):
            self.assertEqual(sources.restore_comments(reference, restored), restored)
            self.assertEqual(sources.restore_comments(restored, restored), restored)

    def test_restore_comments_preserves_authoritative_inline_comments_and_missing_final_newline(self):
        reference = (b'[lucina.drop.fair] # Local header\n'
                     b'# Startup\nstart_delay=3 # Local timing\n'
                     b'actions=forward_air:4\n# Final note')
        incoming = (b'[lucina.drop.fair] # Remote header\r\n'
                    b'start_delay=8 # Remote timing\r\n'
                    b'actions=forward_air:4')
        restored = sources.restore_comments(reference, incoming)
        self.assertIn(b'# Remote header\r\n', restored)
        self.assertIn(b'# Remote timing\r\n', restored)
        self.assertNotIn(b'# Local header', restored)
        self.assertNotIn(b'# Local timing', restored)
        self.assertTrue(restored.endswith(b'actions=forward_air:4\n# Final note\n'))
        self.assertEqual(sources.restore_comments(reference, restored), restored)

    def test_restore_comments_drops_notes_for_removed_sections_and_keeps_final_notes(self):
        reference = (b'[lucina.drop.shield]\nactions=shield:255\n'
                     b'# Removed recipe\n[lucina.drop.fair]\nactions=forward_air:4\n'
                     b'# Final note\n')
        incoming = b'[lucina.drop.shield]\nactions=shield:255\n'
        self.assertNotIn(b'# Removed recipe', sources.restore_comments(reference, incoming))
        self.assertNotIn(b'# Final note', sources.restore_comments(reference, incoming))
        restored = sources.restore_comments(reference, sources.strip_comments(reference))
        self.assertTrue(restored.endswith(b'# Final note\n'))
        self.assertEqual(sources.restore_comments(restored, restored), restored)

    def test_strip_comments_keeps_every_parsed_value_and_shrinks_the_switch_copy(self):
        data=sources.assemble()
        stripped=sources.strip_comments(data)
        def parsed(raw):
            out={};section=None
            for line in raw.decode().splitlines():
                text=line.split('#',1)[0].strip()
                if not text: continue
                if text.startswith('[') and text.endswith(']'): section=text;out[section]=[]
                elif section is not None: out[section].append(text)
            return out
        self.assertEqual(parsed(stripped),parsed(data))
        self.assertNotIn(b'#',stripped)
        self.assertLess(len(stripped),len(data))
        # Must not invent separators or a trailing newline the input lacked.
        self.assertEqual(sources.strip_comments(b'[a.settings]\n[a.roll.x]\nk=1\n'),
                         b'[a.settings]\n[a.roll.x]\nk=1\n')
        self.assertEqual(sources.strip_comments(b'raw bytes'),b'raw bytes')

    def test_assembly_reads_live_fighter_edits_in_sorted_order_without_altering_properties(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=fixture(Path(tmp));data=sources.assemble(path)
            self.assertLess(data.index(b'[bowser.settings]'),data.index(b'[kirby.neutral.jab]'))
            self.assertIn(KIRBY.rstrip(),data)
            (path.parent/'fighters/kirby.txt').write_bytes(KIRBY.replace(b'start_delay=3',b'start_delay=9'))
            self.assertIn(b'start_delay=9',sources.assemble(path))
            self.assertEqual(path.read_bytes(),UNIVERSAL)

    def test_split_keeps_properties_after_a_divider_with_their_owner(self):
        kirby = b'[kirby.settings]\n# ---- movement ----\nwalk_strength=0.28\n'
        yoshi = b'[yoshi.settings]\nwalk_strength=0.3\n'
        self.assertEqual(sources.split_bundle(kirby + yoshi), {'kirby': kirby, 'yoshi': yoshi})

    def test_wrong_owner_universal_fighter_sections_and_oversized_assembly_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=fixture(Path(tmp));file=path.parent/'fighters/kirby.txt'
            file.write_bytes(BOWSER)
            with self.assertRaisesRegex(RuntimeError,'only'):sources.assemble(path)
            file.write_bytes(KIRBY);path.write_bytes(UNIVERSAL+KIRBY)
            with self.assertRaisesRegex(RuntimeError,'only universal'):sources.assemble(path)
            path.write_bytes(UNIVERSAL);file.write_bytes(KIRBY+b'#'+b'x'*sources.MAX_BYTES)
            with self.assertRaises(RuntimeError):sources.assemble(path)

    def test_import_roundtrips_settings_and_templates_and_rejects_concurrent_edits(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);path=fixture(root);old=sources.assemble(path)
            new=old.replace(b'start_delay=3',b'start_delay=10')
            sources.replace_sources(path,new,root/'backup',expected=old)
            self.assertEqual(sources.assemble(path),new)
            self.assertEqual((root/'backup/kirby.txt').read_bytes(),KIRBY)
            self.assertEqual(sources.split_bundle(path.read_bytes()).keys(),{'universal'})
            with self.assertRaisesRegex(RuntimeError,'changed'):
                sources.replace_sources(path,old,root/'conflict',expected=old)
            self.assertEqual(sources.assemble(path),new)

    def test_failed_import_restores_every_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);path=fixture(root);before=sources.assemble(path);write=sources.write_generated
            def fail_once(data,out):
                if out==root/'fighters/kirby.txt' and b'10' in data:
                    raise OSError('injected write failure')
                write(data,out)
            with patch.object(sources,'write_generated',side_effect=fail_once):
                with self.assertRaisesRegex(OSError,'injected'):
                    sources.replace_sources(path,before.replace(b'start_delay=3',b'start_delay=10'),root/'backup',expected=before)
            self.assertEqual(sources.assemble(path),before)

    def test_local_transfer_reimports_split_sources_with_backups_and_readback(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);path=fixture(root);incoming=root/'download.txt'
            incoming.write_bytes(sources.assemble(path).replace(b'start_delay=3',b'start_delay=12'))
            with patch.object(transfer,'validate_sequences'),contextlib.redirect_stdout(io.StringIO()):
                plan=transfer.prepare(transfer.Endpoint('local',str(incoming)),transfer.Endpoint('local',str(path)))
                receipt=transfer.commit(plan,root/'backups')
            self.assertTrue(receipt['verified'])
            self.assertEqual(transfer.read(plan.destination),plan.updated)
            self.assertEqual(set(sources.split_bundle(path.read_bytes())),{'universal'})
            self.assertIn(b'start_delay=12',(root/'fighters/kirby.txt').read_bytes())

    def test_packager_assembles_before_mock_compilation_and_packages_exact_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);deploy=root/'deployment/ultimate/kirby_assist';deploy.mkdir(parents=True)
            source=fixture(deploy);(deploy/'config.txt').write_text('tech_debug = true\n')
            (root/'Cargo.toml').write_text(f'[package]\nname="test"\nversion="{builder.RELEASE_VERSION}"\ndescription="Test summary"\n')
            expected=sources.assemble(source)
            def compile_mock(*args,**kwargs):
                self.assertEqual((deploy/'assembled/sequences.txt').read_bytes(),expected)
                binary=root/'target/aarch64-skyline-switch/release/libkirby_assist.nro'
                binary.parent.mkdir(parents=True);binary.write_bytes(b'\0'*16+b'NRO0'+b'\0'*100)
            with patch.object(builder,'ROOT',root),patch.object(builder,'documentation_files',return_value={}),patch.object(builder.subprocess,'run',side_effect=compile_mock),patch('sequence_validation.validate_sequences') as validate,contextlib.redirect_stdout(io.StringIO()):
                builder.build_variant('silent',{})
            validate.assert_called_once_with(expected)
            stage=root/'releases/silent'
            self.assertEqual((stage/builder.SEQUENCES).read_bytes(),expected)
            self.assertEqual(source.read_bytes(),UNIVERSAL)


if __name__=='__main__':unittest.main()
