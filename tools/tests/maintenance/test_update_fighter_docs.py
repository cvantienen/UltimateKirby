"""File-catalog documentation checks; no mod builds or networking."""
import csv
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import update_fighter_docs as docs

class FighterDocsTests(unittest.TestCase):
    def test_source_strips_comments_without_changing_strings(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "profile.rs"
            path.write_text('name: "A, B", url: "https://example.test", // removed\n')
            self.assertEqual(docs.source(path), 'name: "A, B", url: "https://example.test", \n')

    def test_hex_identity_is_not_truncated_to_mario(self):
        profiles = docs.parse_profile_catalog(
            'fighter_profiles! { sonic: SONIC, "sonic"; isabelle: ISABELLE, "isabelle"; }'.replace('; ', ';\n'),
            'pub const SONIC: i32 = 0x29;\npub const ISABELLE: i32 = 0x46;',
        )
        self.assertEqual(profiles, {"sonic": ("sonic", 41), "isabelle": ("isabelle", 70)})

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

    def test_fact_rows_preserve_active_gaps_and_unknown_values(self):
        facts = {"stats": [{"key": "weight.weight", "value": "100"}], "moves": [{
            "name": "Neutral Air", "active": [[3, 4], [8, 9]],
            "raw": {"startup": "3", "totalframes": "unknown", "landinglag": "6"},
        }]}
        rows = list(docs.fact_rows(("Kirby", "kirby", 6), facts))
        self.assertIn(("Kirby", "kirby", 6, "stat", "Weight", "100", "", "", "", ""), rows)
        self.assertIn(("Kirby", "kirby", 6, "move", "Neutral Air", "", "3", "3-4 / 8-9", "unknown", "6"), rows)

    def test_recipe_rows_preserve_defaults_reactions_builtins_and_actions(self):
        document = {"settings": {"grab_range": 12}, "x": {
            "normal": {"builtin": "normal", "default": True},
            "custom": {"name": "Quoted, name", "start_delay": 2, "actions": "wait:1, a:1"},
        }, "roll": {"reaction": {"reaction": "auto_roll:35:12", "actions": "up_b:4"}}}
        rows = list(docs.recipe_rows(("Kirby", "kirby", 6), document))
        self.assertEqual(len(rows), 3)
        self.assertEqual(rows[0][6], "true")
        self.assertEqual(rows[0][-2], "normal")
        self.assertEqual(rows[1][5], "Quoted, name")
        self.assertEqual(rows[1][-1], "wait:1, a:1")
        self.assertEqual(rows[2][-3], "auto_roll:35:12")

    def test_outputs_preserve_authored_notes_and_emit_current_download_tables(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            hub = root / "docs/FIGHTERS.md"
            hub.parent.mkdir()
            hub.write_text("Before\n" + docs.BEGIN + "\nold\n" + docs.END + "\nAfter\n")
            document = {"settings": {"grab_range": 12}, "x": {"custom": {
                "name": "Quoted, name", "start_delay": 0, "actions": "a:1", "default": True,
            }}}
            with patch.object(docs, "ROOT", root), patch.object(docs, "REFERENCE", root / "docs/reference"), \
                    patch.object(docs, "profile_catalog", return_value={"kirby": ("kirby", 6)}), \
                    patch.object(docs, "fighter_data_snapshot", return_value={6: {"stats": [], "moves": []}}), \
                    patch.object(docs, "read_fighter_document", return_value=document):
                outputs = docs.outputs()
            self.assertEqual(len(outputs), 4)
            self.assertTrue(outputs[hub].startswith("Before\n"))
            self.assertTrue(outputs[hub].endswith("\nAfter\n"))
            self.assertIn("`kirby` (6)", outputs[hub])
            recipes = list(csv.DictReader(io.StringIO(outputs[root / "docs/reference/fighter-recipes.csv"])))
            self.assertEqual(recipes[0]["label"], "Quoted, name")
            self.assertEqual(recipes[0]["saved_default"], "true")
            tuning = list(csv.DictReader(io.StringIO(outputs[root / "docs/reference/fighter-overrides.csv"])))
            self.assertEqual(tuning[0]["key"], "grab_range")
            self.assertEqual(tuning[0]["value"], "12")
            self.assertEqual(hub.read_text(), "Before\n" + docs.BEGIN + "\nold\n" + docs.END + "\nAfter\n")

if __name__ == "__main__":
    unittest.main()
