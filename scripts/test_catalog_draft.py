#!/usr/bin/env python3
"""Tests of scripts/catalog_draft.py, in temporary folders. Every name here is invented.

python scripts/test_catalog_draft.py
"""

import contextlib
import hashlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

SCRIPTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, SCRIPTS)
sys.dont_write_bytecode = True
import catalog_draft  # noqa: E402

SECRET = "zebrawood"  # in every key and every "manual" of the old list
GENERAL = catalog_draft.GENERAL
# Runs the script with another pinned hash, as a program of its own.
PROGRAM = (
    "import sys; sys.path.insert(0, sys.argv[1]); import catalog_draft as c; "
    "c.BRAND_SHA256 = sys.argv[2]; sys.exit(c.main(sys.argv[3:]))"
)


def old_list(*names):
    """The bytes of an old list with these (brand, model) pairs."""
    return json.dumps(
        {
            "%s-key-%d.pdf" % (SECRET, at): {
                "brand": brand,
                "model": model,
                "motorcycle": None if model is None else "%s %s" % (brand, model),
                "manual": "%s-manual-%d.pdf" % (SECRET, at),
            }
            for at, (brand, model) in enumerate(names)
        }
    ).encode("utf-8")


def decision(kind, sources, entries=None, **fields):
    item = {
        "kind": kind,
        "sources": [{"brand": brand, "model": model} for brand, model in sources],
        "reason": "invented reason",
        "decided_by": "web",
        "evidence": ["https://example.com/page"],
    }
    if entries is not None:
        item["entries"] = entries
    item.update(fields)
    return item


class CatalogDraft(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        self.output = self.path("catalog.json")

    def path(self, name):
        return os.path.join(self.folder, name)

    def save(self, name, data):
        with open(self.path(name), "wb") as file:
            file.write(data)
        return self.path(name)

    def run_script(self, old, decisions=(), pinned=None, **top):
        """(exit code, everything printed). `old` is the pairs of the old list, or its bytes."""
        old = old if isinstance(old, bytes) else old_list(*old)
        brands = {"lumo": "Lumo", "tarn": "Tarn"}
        data = {"schema": 1, "version": 3, "brands": brands, "decisions": list(decisions)}
        data.update(top)
        arguments = [
            "--decisions", self.save("decisions.json", json.dumps(data).encode("utf-8")),
            "--output", self.output,
            self.save("old.json", old),
        ]
        # main() sets the encoding of the streams, so they are real text streams.
        printed = io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="\n")
        pinned = pinned or hashlib.sha256(old).hexdigest()
        with mock.patch.object(catalog_draft, "BRAND_SHA256", pinned):
            with contextlib.redirect_stdout(printed), contextlib.redirect_stderr(printed):
                code = catalog_draft.main(arguments)
        printed.flush()
        text = printed.buffer.getvalue().decode("utf-8")
        self.assertNotIn(SECRET, text)
        return code, text

    def built(self, old, decisions=(), **top):
        """The entries by id, and what was printed."""
        code, text = self.run_script(old, decisions, **top)
        self.assertEqual(code, 0, text)
        with open(self.output, encoding="utf-8") as file:
            data = file.read()
        self.assertNotIn(SECRET, data)
        catalog = json.loads(data)
        self.assertEqual((catalog["schema"], catalog["version"]), (1, 3))
        ids = [entry["id"] for entry in catalog["entries"]]
        self.assertEqual(ids, sorted(ids))
        return {entry["id"]: entry for entry in catalog["entries"]}, text

    def refused(self, message, old, decisions=(), **top):
        """Refused with this message, with the earlier catalog as it was."""
        self.save("catalog.json", b"earlier")
        code, text = self.run_script(old, decisions, **top)
        self.assertEqual(code, 1, text)
        self.assertIn(message, text)
        self.assertIn("Nothing was written", text)
        with open(self.output, "rb") as file:
            self.assertEqual(file.read(), b"earlier")
        self.assertEqual(
            sorted(os.listdir(self.folder)), ["catalog.json", "decisions.json", "old.json"]
        )

    # The old list

    def test_another_file_is_refused(self):
        self.refused("SHA-256 is different", [("lumo", "a1")], pinned="0" * 64)

    def test_the_real_file_is_the_pinned_one(self):
        self.assertEqual(
            catalog_draft.BRAND_SHA256,
            "a2732c6d89a2d67ae0f5490b9f9e9cb712f1e73301ffb84bf118259ab9d1abe5",
        )

    def test_a_missing_file_is_refused(self):
        code = subprocess.run(
            [sys.executable, os.path.join(SCRIPTS, "catalog_draft.py"), self.path(SECRET)],
            capture_output=True, text=True,
        )
        self.assertEqual(code.returncode, 1)
        self.assertNotIn(SECRET, code.stdout + code.stderr)

    def test_a_damaged_file_is_refused_without_showing_it(self):
        whole = old_list(("lumo", "a1"))
        entry = {"brand": "lumo", "model": "a1", "motorcycle": "", "manual": SECRET}
        without_brand = {SECRET: dict(entry, brand=None)}
        more_fields = {SECRET: dict(entry, more=SECRET)}
        for data in (
            whole[:-10],
            whole + b"\xff",
            json.dumps(without_brand).encode(),
            json.dumps(more_fields).encode(),
            json.dumps([SECRET]).encode(),
            json.dumps(SECRET).encode(),
        ):
            with self.subTest(data=data):
                self.refused("not in its format", data)

    # Names without a decision

    def test_a_name_without_a_decision_is_one_entry(self):
        entries, text = self.built([("lumo", "vento 150 4x4 abs"), ("lumo", "vento 150 4x4 abs")])
        self.assertEqual(
            entries,
            {
                "lumo-vento-150-4x4-abs": {
                    "id": "lumo-vento-150-4x4-abs",
                    "brand": "Lumo",
                    "model": "Vento 150 4x4 ABS",
                    "aliases": [],
                    "sources": [{"brand": "lumo", "model": "vento 150 4x4 abs"}],
                }
            },
        )
        self.assertIn("old entries in the catalog: 2\n", text)
        self.assertIn("different names in the catalog: 1\n", text)

    def test_general_courses_are_counted_and_get_no_entry(self):
        entries, text = self.built([("lumo", "a1"), (GENERAL, None), (GENERAL, "engines")])
        self.assertEqual(list(entries), ["lumo-a1"])
        self.assertIn("general courses: 2\n", text)

    def test_a_brand_without_a_name_is_refused(self):
        self.refused("brands has no name for sorn", [("sorn", "a1")])

    # The kinds of decision

    def test_rename(self):
        rename = decision("rename", [("lumo", "ventto")], [{"model": "Vento", "brand": "Tarn"}])
        # The other name comes later in the old list and earlier in the catalog.
        entries, text = self.built([("lumo", "ventto"), ("tarn", "a1")], [rename])
        self.assertEqual(entries["tarn-vento"]["brand"], "Tarn")
        self.assertEqual(
            entries["tarn-vento"]["sources"], [{"brand": "lumo", "model": "ventto"}]
        )
        self.assertIn("decisions, rename: 1 (1 names)\n", text)

    def test_merge(self):
        names = [("lumo", "vento 150"), ("lumo", "150 vento")]
        merge = decision("merge", names, [{"model": "Vento 150", "aliases": ["150 Vento"]}])
        entries, _ = self.built(names, [merge])
        self.assertEqual(list(entries), ["lumo-vento-150"])
        self.assertEqual(entries["lumo-vento-150"]["aliases"], ["150 Vento"])
        self.assertEqual(len(entries["lumo-vento-150"]["sources"]), 2)

    def test_split_shares_an_entry_with_another_name(self):
        old = [("lumo", "vento 125-150"), ("lumo", "vento 150")]
        split = decision("split", old[:1], [{"model": "Vento 125"}, {"model": "Vento 150"}])
        entries, _ = self.built(old, [split])
        self.assertEqual(list(entries), ["lumo-vento-125", "lumo-vento-150"])
        self.assertEqual(len(entries["lumo-vento-150"]["sources"]), 2)

    def test_keep(self):
        entries, _ = self.built([("lumo", "a1 (k7)")], [decision("keep", [("lumo", "a1 (k7)")])])
        self.assertEqual(entries["lumo-a1-k7"]["model"], "A1 (K7)")

    def test_leave_out_is_listed_with_its_reason(self):
        old = [("lumo", "a1"), ("lumo", "650"), ("lumo", "650"), ("tarn", None)]
        entries, text = self.built(
            old,
            [
                decision("leave out", [("lumo", "650")]),
                decision("leave out", [("tarn", None)], reason="no model"),
            ],
        )
        self.assertEqual(list(entries), ["lumo-a1"])
        self.assertIn("left out: lumo / 650 (2): invented reason\n", text)
        self.assertIn("left out: tarn / (no model) (1): no model\n", text)
        self.assertIn("old entries left out: 3\n", text)

    def test_model_given_becomes_the_source(self):
        given = decision(
            "model given", [("tarn", None)], model="b2", decided_by="owner", evidence=[]
        )
        entries, text = self.built([("tarn", None)], [given])
        self.assertEqual(entries["tarn-b2"]["sources"], [{"brand": "tarn", "model": "b2"}])
        self.assertIn("model given by the owner: 1\n", text)

    def test_general_material_without_a_model(self):
        general = decision("general", [("tarn", None)], decided_by="owner", evidence=[])
        entries, text = self.built([("tarn", None), ("lumo", "a1")], [general])
        self.assertEqual(list(entries), ["lumo-a1"])
        self.assertIn("general material without a model: 1\n", text)

    # What is refused

    def test_a_pending_decision_is_refused(self):
        pending = decision("pending", [("lumo", "650")], recommended="Leave it out.")
        self.refused("1 pending decision(s): lumo / 650", [("lumo", "650")], [pending])

    def test_an_entry_without_a_model_needs_a_decision(self):
        self.refused("tarn / (no model) needs a decision", [("tarn", None)])

    def test_two_entries_of_a_brand_without_a_model_are_refused(self):
        self.refused(
            "tarn has 2 old entries without a model",
            [("tarn", None), ("tarn", None)],
            [decision("leave out", [("tarn", None)])],
        )

    def test_a_decision_about_no_old_entry_is_refused(self):
        for kind in ("keep", "leave out", "pending"):
            with self.subTest(kind=kind):
                unused = decision(kind, [("lumo", "a2")])
                self.refused("not in the old list: lumo / a2", [("lumo", "a1")], [unused])

    def test_two_decisions_about_one_name_are_refused(self):
        keep = decision("keep", [("lumo", "a1")])
        self.refused("lumo / a1 has two decisions", [("lumo", "a1")], [keep, keep])

    def test_names_join_only_through_a_merge(self):
        self.refused("has two names", [("lumo", "a-1"), ("lumo", "a 1")])
        rename = decision("rename", [("lumo", "ay1")], [{"model": "A1"}])
        self.refused("joins names without a merge", [("lumo", "a1"), ("lumo", "ay1")], [rename])

    def test_a_merge_of_one_name_is_refused(self):
        merge = decision("merge", [("lumo", "a1")], [{"model": "A1"}])
        self.refused("a merge joins nothing", [("lumo", "a1")], [merge])

    def test_one_name_for_two_entries_is_refused(self):
        self.refused("have the same name", [("lumo", "a1"), ("tarn", "a 1")])
        self.refused("have the same name", [("lumo", "vento 150"), ("lumo", "vento 150cc")])
        rename = decision("rename", [("lumo", "b2")], [{"model": "B2", "aliases": ["a-1"]}])
        self.refused("have the same name", [("lumo", "a1"), ("lumo", "b2")], [rename])

    def test_an_alias_equal_to_its_model_is_refused(self):
        rename = decision("rename", [("lumo", "b2")], [{"model": "B2", "aliases": ["b-2"]}])
        self.refused("the same name twice", [("lumo", "b2")], [rename])

    def test_a_malformed_decision_is_refused(self):
        a1 = [("lumo", "a1")]
        one, two = [{"model": "A1"}], [{"model": "A1"}, {"model": "A2"}]
        for message, bad in (
            ("unknown field", decision("keep", a1, more=1)),
            ("unknown kind", decision("guess", a1)),
            ("it needs sources", decision("keep", [])),
            ("it needs a reason", decision("keep", a1, reason=" ")),
            ("decided_by is", decision("keep", a1, decided_by="me")),
            ("needs its page", decision("keep", a1, evidence=[])),
            ("https pages", decision("keep", a1, evidence=["http://example.com"])),
            ("entries are for", decision("keep", a1, one)),
            ("entries are for", decision("rename", a1)),
            ("a rename is one name", decision("rename", a1, two)),
            ("a merge gives one entry", decision("merge", a1, two)),
            ("two entries or more", decision("split", a1, one)),
            ("model is for", decision("keep", a1, model="a1")),
            ("without a model", decision("model given", a1, model="a1")),
            ("has no name to use", decision("keep", [("lumo", None)])),
        ):
            with self.subTest(message=message):
                self.refused("decision 1: ", [("lumo", "a1")], [bad])
                self.refused(message, [("lumo", "a1")], [bad])

    def test_the_head_of_the_decisions_is_checked(self):
        for top in ({"schema": 2}, {"version": 0}, {"version": True}, {"more": 1}, {"brands": []}):
            with self.subTest(top=top):
                self.refused("ERROR", [("lumo", "a1")], **top)

    def test_a_model_both_given_and_left_out(self):
        given = decision("model given", [("tarn", None)], model="b2")
        self.refused(
            "tarn / (no model) has two decisions: model given and leave out",
            [("tarn", None)],
            [given, decision("leave out", [("tarn", None)])],
        )
        # The given model may be a name that is left out: then so is its old entry.
        _, text = self.built(
            [("lumo", "a1"), ("tarn", None)], [given, decision("leave out", [("tarn", "b2")])]
        )
        self.assertIn("left out: tarn / b2 (1): invented reason\n", text)

    def test_an_unexpected_error_shows_only_its_type(self):
        with mock.patch.object(catalog_draft, "build", side_effect=KeyError(SECRET)):
            self.refused("unexpected KeyError", [("lumo", "a1")])

    # Names

    def test_capitals(self):
        for old, new in (
            ("crf450x", "CRF450X"),
            ("wr250x (32d2)", "WR250X (32D2)"),
            ("fzs10x (3c3l)", "FZS10X (3C3L)"),
            ("kvf750 4x4", "KVF750 4x4"),
            ("x3", "X3"),
        ):
            self.assertEqual(catalog_draft.display(old), new)

    def test_names_are_compared_as_the_loader_does(self):
        """The cases of normalize.rs."""
        for one, other in (
            ("ÁÉÍÓÚ ÑÇ", "aeiou nc"),
            ("a\u0301n\u0303o", "ano"),
            ("250cc", "250"),
            ("a 30mm b", "a 40 km b"),
            ("250 cc km", "30 mm"),
            ("12v", "24 V"),
            ("Trail NS250(S)", "trail-ns-250 s"),
        ):
            self.assertEqual(catalog_draft.same_name(one), catalog_draft.same_name(other), one)
        for one, other in (("7v", "8v"), ("007", "7"), ("mm 30", "mm 40"), ("ō", "o"), ("30mm", "")):
            self.assertNotEqual(catalog_draft.same_name(one), catalog_draft.same_name(other), one)

    # Writing

    def test_a_failed_write_leaves_the_earlier_catalog(self):
        self.save("catalog.json", b"earlier")
        with mock.patch.object(os, "replace", side_effect=PermissionError(13, "denied")):
            code, text = self.run_script([("lumo", "a1")])
        self.assertEqual(code, 1)
        self.assertIn("cannot be written", text)
        with open(self.output, "rb") as file:
            self.assertEqual(file.read(), b"earlier")
        self.assertEqual(len(os.listdir(self.folder)), 3)

    def test_the_bytes_do_not_depend_on_the_run(self):
        names = [("lumo", "vento %d" % size) for size in range(100, 160)]
        old = old_list(*names, ("lumo", "ñu 150"), ("lumo", "150 ñu"))
        decisions = {
            "schema": 1,
            "version": 1,
            "brands": {"lumo": "Lumo"},
            "decisions": [
                decision(
                    "merge",
                    [("lumo", "150 ñu"), ("lumo", "ñu 150")],
                    [{"model": "Ñu 150", "aliases": ["150 Ñu"]}],
                )
            ],
        }
        text = json.dumps(decisions, ensure_ascii=False, indent=2)
        path = self.save("old.json", old)
        results = []
        for seed, end, folder in (("1", "\n", self.folder), ("2", "\r\n", SCRIPTS)):
            output = self.path("catalog-%s.json" % seed)
            run = subprocess.run(
                [
                    sys.executable, "-B", "-c", PROGRAM, SCRIPTS, hashlib.sha256(old).hexdigest(),
                    "--decisions",
                    self.save("decisions.json", text.replace("\n", end).encode("utf-8")),
                    "--output", output, path,
                ],
                cwd=folder, env=dict(os.environ, PYTHONHASHSEED=seed), capture_output=True,
            )
            self.assertEqual(run.returncode, 0, run.stderr)
            with open(output, "rb") as file:
                results.append(file.read())
        self.assertEqual(results[0], results[1])
        self.assertNotIn(b"\r", results[0])
        self.assertTrue(results[0].endswith(b"}\n"))
        self.assertIn("Ñu 150".encode("utf-8"), results[0])


if __name__ == "__main__":
    unittest.main()
