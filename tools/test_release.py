"""Tests for the scripts that make a release. They build nothing and send nothing: python tools/test_release.py"""
import importlib.util
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    said = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(said)
    said.loader.exec_module(module)
    return module


class Release(unittest.TestCase):
    def test_the_mark_is_the_one_that_the_program_makes(self):
        # The same number is in crates/reshell/src/setup/shipped.rs.
        self.assertEqual(load("make-release").mark(b"Reshell"), 0xE0CE1C8A3206E242)

    def test_the_list_has_only_skins_and_themes(self):
        files = {"themes/b/theme.toml": b"", "skins/a/skin.toml": b"Reshell", "reshell.exe": b"", "README.txt": b""}
        text = load("make-release").shipped(files, "1.2.3").decode().splitlines()
        self.assertTrue(text[0].startswith("#"))
        self.assertEqual(text[1:], ["version 1.2.3", "e0ce1c8a3206e242 skins/a/skin.toml", "cbf29ce484222325 themes/b/theme.toml"])

    def test_the_files_for_winget_are_filled_in(self):
        made = load("make-winget").manifests("1.2.3", "https://example.com/a.exe", "ab" * 32, "2027-01-31")
        self.assertEqual(sorted(made), [f"Jeremy8776.Reshell{x}.yaml" for x in (".installer", ".locale.en-GB", "")])
        self.assertTrue(all("PackageVersion: 1.2.3\n" in t and "@" not in t for t in made.values()))
        self.assertIn("InstallerSha256: " + "AB" * 32, made["Jeremy8776.Reshell.installer.yaml"])
        self.assertRegex(made["Jeremy8776.Reshell.installer.yaml"], r"ProductCode: '\{[0-9A-F-]{36}\}_is1'")

    def test_odd_words_do_not_get_into_the_files_for_winget(self):
        good = ["1.2.3", "https://example.com/a.exe", "ab" * 32]
        for at, bad in [(0, "1.2"), (0, "1.2.3\nX: y"), (1, "http://example.com"), (1, "https://a b"), (2, "ab")]:
            words = [*good]
            words[at] = bad
            with self.assertRaises(SystemExit, msg=bad):
                load("make-winget").manifests(*words, "2027-01-31")

    def test_the_sums_are_those_of_what_people_download(self):
        with tempfile.TemporaryDirectory() as folder:
            for name in ("b.zip", "a.exe", "b.zip.sha256"):
                Path(folder, name).write_bytes(b"")
            empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            self.assertEqual(load("make-sums").sums(Path(folder)), [(empty, "a.exe"), (empty, "b.zip")])

    def test_no_line_of_the_installer_s_code_looks_like_something_else(self):
        # Inno Setup takes any line that begins with "[" for a new section, and one with "#" for an order to its preprocessor, also in [Code].
        text = (HERE.parent / "packaging/reshell.iss").read_text(encoding="utf-8")
        code = text.partition("\n[Code]\n")[2]
        self.assertIn("function PrepareToInstall", code)
        self.assertEqual([line for line in code.splitlines() if line.lstrip().startswith(("[", "#"))], [])


if __name__ == "__main__":
    unittest.main()
