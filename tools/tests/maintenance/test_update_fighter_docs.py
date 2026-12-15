"""File-catalog documentation checks; no mod builds or networking."""
import configparser
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import update_fighter_docs as docs

AUTO_EVENTS = (
    "auto_roll", "auto_spot_dodge", "auto_air_dodge",
    "auto_shield_grab", "auto_grab_dodged", "auto_shield_backup",
)


class FighterDocsTests(unittest.TestCase):
    def test_source_strips_comments_without_changing_strings(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "profile.rs"
            path.write_text('name: "A, B", url: "https://example.test", // removed\n')
            self.assertEqual(docs.source(path), 'name: "A, B", url: "https://example.test", \n')

    def test_hex_identity_is_not_truncated_to_mario(self):
        for module, kind in [("sonic", 0x29), ("isabelle", 0x46), ("krool", 0x45)]:
            self.assertEqual(docs.render(module)[1], kind)

    def test_profile_catalog_rejects_unknown_or_duplicate_declarations(self):
        kinds = "pub const KIRBY: i32 = 0x06;"
        valid = 'fighter_profiles! {\n kirby: KIRBY, "kirby", FIGHTER_KIND;\n}'
        self.assertEqual(docs.parse_profile_catalog(valid, kinds), {"kirby": ("kirby", 6)})
        for invalid in [
            'fighter_profiles! { kirby: UNKNOWN, "kirby"; }',
            'fighter_profiles! { kirby: KIRBY, "kirby";\n kirby: KIRBY, "kirby"; }',
            'fighter_profiles! { kirby: KIRBY, compute_name(); }',
            'fighter_profiles! {}',
        ]:
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                docs.parse_profile_catalog(invalid, kinds)

    def test_move_frames_and_baseline_stats_come_from_the_fighter_record(self):
        rendered, kind = docs.render("kirby")
        fighter = docs.fighter_data_snapshot()[kind]
        neutral_air = next(move for move in fighter["moves"] if move["name"] == "Neutral Air")
        active = " / ".join(
            str(first) if first == last else f"{first}–{last}"
            for first, last in neutral_air["active"]
        )
        self.assertIn(f"| Neutral Air | {neutral_air['raw']['startup']} start; active {active};", rendered)
        weight = next(stat["value"] for stat in fighter["stats"] if stat["key"] == "weight.weight")
        self.assertIn(f"| Weight | {weight} |", rendered)

    def test_current_short_auto_tokens_and_legacy_priorities_are_documented(self):
        catalog = configparser.RawConfigParser()
        for event in AUTO_EVENTS:
            catalog[f"bowser.roll.{event}"] = {"reaction": f"{event}:35:24", "name": event}
        catalog["bowser.attack.legacy"] = {"reaction": "shield_hit:grounded:0:22:12:front:3"}
        with patch.object(docs, "sequence_catalog", return_value=catalog):
            rules = docs.file_assists("bowser")
        self.assertEqual({r[0] for r in rules}, set(AUTO_EVENTS) | {"shield_hit"})
        self.assertTrue(all(priority == 1 for event, priority, *_ in rules if event in AUTO_EVENTS))
        self.assertEqual(next(r[1] for r in rules if r[0] == "shield_hit"), 3)

    def test_auto_sequences_never_become_manual_choices_or_ledge_defaults(self):
        catalog = configparser.RawConfigParser()
        for row in docs.ROWS:
            catalog[f"bowser.{row.lower()}.manual"] = {
                "start_delay": "0", "actions": "input:a:0:0:1", "default": "true",
            }
        for event in AUTO_EVENTS:
            catalog[f"bowser.roll.{event}"] = {
                "reaction": f"{event}:35:24", "start_delay": "0",
                "actions": "input:r:0:0:4", "default": "true",
            }
        with patch.object(docs, "sequence_catalog", return_value=catalog):
            menu = docs.file_menu("bowser")
        for row in menu:
            self.assertEqual([choice["id"] for choice in row["options"]], ["manual"])
            self.assertEqual(row["selected"], 0)

    def test_all_registered_profiles_have_five_valid_lists_and_preserve_authored_notes(self):
        # Deployment files are mutable device data and absent from source archives.
        # Use the versioned full-roster fixture for the generator regression.
        fixture = docs.ROOT / "crates/kirby_assist_core/tests/fixtures/legacy_sequences.txt"
        legacy = configparser.RawConfigParser()
        legacy.read(fixture, encoding="utf-8")
        sections = {}
        for section in legacy:
            if section.count(".") != 2:
                continue
            values = dict(legacy[section])
            values["default"] = values.get("default", "false") == "true"
            sections[section] = values
        with patch.object(docs, "sequence_catalog", return_value=sections):
            pages = docs.outputs()

        self.assertEqual(len(pages) - 1, 90)
        for path, text in pages.items():
            if path.parent.name != "fighters":
                continue
            old = path.read_text()
            self.assertEqual(text.split(docs.BEGIN)[0], old.split(docs.BEGIN)[0], str(path))
            self.assertEqual(text.split(docs.END)[1], old.split(docs.END)[1], str(path))
        self.assertIn("## Configure Kirby", pages[docs.ROOT / "docs/fighters/kirby.md"])

    def test_retired_auto_grab_is_not_presented_as_a_current_rule(self):
        catalog = configparser.RawConfigParser()
        catalog["bowser.roll.old_grab"] = {"reaction": "auto_grab:35:24"}
        with patch.object(docs, "sequence_catalog", return_value=catalog):
            with self.assertRaisesRegex(ValueError, "Retired auto_grab"):
                docs.file_assists("bowser")

    def test_generated_reference_distinguishes_supplied_defaults_and_live_state(self):
        menu = [{"selected": 0, "options": [{
            "id": "manual", "name": "Manual", "start_delay": "0",
            "actions": "input:a:0:0:1",
        }]} for _ in docs.ROWS]
        with patch.object(docs, "profile_catalog", return_value={"kirby": ("kirby", 6)}), \
                patch.object(docs, "file_menu", return_value=menu), \
                patch.object(docs, "file_assists", return_value=[]), \
                patch.object(docs, "fighter_data_snapshot", return_value={6: {"moves": [], "stats": []}}):
            text, _ = docs.render("kirby")
        self.assertIn("supplied file default, not a Rust default or current selection", text)
        self.assertIn("| Neutral | **Manual** |", text)
        self.assertIn("Source snapshot, not live menu state", text)
        self.assertIn("Saved records are not proof of current trigger admission", text)
        self.assertIn("../FIGHTERS.md#reference-conventions", text)
        self.assertIn("../FIGHTERS.md#saved-assist-records", text)
        self.assertIn("`fighters/kirby.toml`, loaded independently at startup", text)
        self.assertIn("native move tables do not schedule them", text)
        self.assertIn("no on-device reliability", text)
        self.assertIn("../FIGHTERS.md#sources-and-maintenance", text)

if __name__ == "__main__":
    unittest.main()
