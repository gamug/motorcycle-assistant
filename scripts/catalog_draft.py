#!/usr/bin/env python3
"""Build catalog/catalog.json from the old list of manuals and catalog/decisions.json (adr-017).

Usage: catalog_draft.py [--decisions FILE] [--output FILE] BRAND_JSON

BRAND_JSON is the owner's list, kept in the ignored /data/ folder. Its keys and its "manual" fields
are names of manual files: they are dropped while the file is read, and no message shows them.

A name without a decision becomes one entry, with only its capitals changed. Each decision in
catalog/decisions.json is one of:

  rename       one name, written differently
  merge        several names of one motorcycle
  split        names that each stand for the same two or more motorcycles
  keep         names that looked doubtful and stay as they are, each an entry of its own
  leave out    names that get no entry
  model given  the model of the old entry of a brand that has none ("model": null)
  general      an old entry without a model that is general material
  pending      not decided yet: nothing is written

Exit code 1 means that nothing was written, and the message says why.
"""

import argparse
import collections
import hashlib
import json
import os
import re
import sys
import tempfile
import unicodedata

BRAND_SHA256 = "a2732c6d89a2d67ae0f5490b9f9e9cb712f1e73301ffb84bf118259ab9d1abe5"
CATALOG = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "catalog")
GENERAL = "000 cursos basicos"
OLD_FIELDS = {"brand", "model", "motorcycle", "manual"}
KINDS = ("rename", "merge", "split", "keep", "leave out", "model given", "general", "pending")
WITH_ENTRIES = ("rename", "merge", "split")
FIELDS = {"kind", "sources", "entries", "model", "decided_by", "reason", "evidence", "recommended"}
# Groups of letters that are words. Any other group of up to 3 letters is a code, in capitals.
SHORT_WORDS = frozenset("all biz evo jet mio neo new one pro".split())
# The same tables as crates/ecta-core/src/catalog/normalize.rs.
PLAIN_LETTERS = str.maketrans("áàâäãåéèêëíìîïóòôöõúùûüñç", "aaaaaaeeeeiiiiooooouuuunc")
COMBINING_MARK = re.compile(
    "[\u0300-\u036f\u1ab0-\u1aff\u1dc0-\u1dff\u20d0-\u20ff\ufe20-\ufe2f]"
)
UNITS = frozenset(
    "km kms mm cm nm kg kgf lb lbs psi bar rpm ohm ohms ml hz mil volt volts voltios amp amperios"
    " litros grados v".split()
)
VOLTAGES = frozenset("5 6 9 12 14 24".split())
BREAK = "(break)"


class Refused(Exception):
    """Why nothing is written. The message never holds a manual file name."""


def name(source):
    return "%s / %s" % (source[0], "(no model)" if source[1] is None else source[1])


# --- The old list


def without_files(pairs):
    """Drops keys and "manual" fields as soon as the parser has read an object."""
    fields = dict(pairs)
    if set(fields) == OLD_FIELDS and len(pairs) == len(OLD_FIELDS):
        return (fields["brand"], fields["model"])
    return [value for _, value in pairs]


def read_old_list(path):
    """The (brand, model) of every old entry. The model is None when there is none."""
    try:
        with open(path, "rb") as file:
            data = file.read()
    except OSError:
        raise Refused("the old list cannot be read") from None
    if hashlib.sha256(data).hexdigest() != BRAND_SHA256:
        raise Refused("the old list is not the pinned file: its SHA-256 is different")
    try:
        old = json.loads(data.decode("utf-8"), object_pairs_hook=without_files)
    except ValueError:
        old = None
    if not isinstance(old, list) or not all(is_old_entry(entry) for entry in old):
        raise Refused("the old list is not in its format")
    return old


def is_old_entry(entry):
    return (
        isinstance(entry, tuple)
        and is_text(entry[0])
        and (entry[1] is None or is_text(entry[1]))
    )


def is_text(value):
    return isinstance(value, str) and value.strip() != ""


# --- The decisions


def read_decisions(path):
    try:
        with open(path, encoding="utf-8") as file:
            data = json.load(file)
    except (OSError, ValueError) as error:
        raise Refused("the decisions cannot be read: %s" % error) from None
    if not isinstance(data, dict) or set(data) != {"schema", "version", "brands", "decisions"}:
        raise Refused("the decisions need schema, version, brands and decisions, and nothing else")
    if data["schema"] != 1:
        raise Refused("only schema 1 of the decisions can be read")
    if type(data["version"]) is not int or data["version"] < 1:
        raise Refused("the version of the catalog is a whole number from 1")
    if not isinstance(data["brands"], dict) or not isinstance(data["decisions"], list):
        raise Refused("brands is an object and decisions is a list")
    decisions = [read_decision(at, item) for at, item in enumerate(data["decisions"], 1)]
    return data["version"], data["brands"], decisions


def read_decision(at, item):
    def need(condition, what):
        if not condition:
            raise Refused("decision %d: %s" % (at, what))

    need(isinstance(item, dict) and set(item) <= FIELDS, "unknown field")
    kind = item.get("kind")
    need(kind in KINDS, "unknown kind")
    sources = item.get("sources")
    need(isinstance(sources, list) and sources, "it needs sources")
    for source in sources:
        need(
            isinstance(source, dict)
            and set(source) == {"brand", "model"}
            and is_old_entry((source["brand"], source["model"])),
            "a source is a brand and a model",
        )
    sources = [(source["brand"], source["model"]) for source in sources]
    need(is_text(item.get("reason")), "it needs a reason")
    evidence = item.get("evidence", [])
    need(
        isinstance(evidence, list)
        and all(isinstance(url, str) and url.startswith("https://") for url in evidence),
        "evidence is a list of https pages",
    )
    if kind != "pending":
        need(item.get("decided_by") in ("web", "owner"), "decided_by is web or owner")
        need(item["decided_by"] == "owner" or evidence, "a decision from the web needs its page")

    entries = item.get("entries", [])
    need(bool(entries) == (kind in WITH_ENTRIES), "entries are for rename, merge and split only")
    need(isinstance(entries, list), "entries is a list")
    for entry in entries:
        need(
            isinstance(entry, dict)
            and set(entry) <= {"brand", "model", "aliases"}
            and is_text(entry.get("model"))
            and is_text(entry.get("brand", "-"))
            and isinstance(entry.get("aliases", []), list)
            and all(is_text(alias) for alias in entry.get("aliases", [])),
            "an entry is a model, with or without a brand and aliases",
        )
    need(kind != "rename" or len(sources) == len(entries) == 1, "a rename is one name for one")
    need(kind != "merge" or len(entries) == 1, "a merge gives one entry")
    need(kind != "split" or len(entries) > 1, "a split gives two entries or more")
    need((kind == "model given") == is_text(item.get("model")), "model is for model given only")
    no_model = [source for source in sources if source[1] is None]
    if kind in ("model given", "general"):
        need(len(sources) == len(no_model) == 1, "it is for one old entry without a model")
    elif kind not in ("leave out", "pending"):
        need(not no_model, "an old entry without a model has no name to use")
    return dict(item, sources=sources, entries=entries, evidence=evidence)


def by_source(decisions):
    decided = {}
    for decision in decisions:
        for source in decision["sources"]:
            if source in decided:
                kinds = (decided[source]["kind"], decision["kind"])
                raise Refused("%s has two decisions: %s and %s" % (name(source), *kinds))
            decided[source] = decision
    return decided


# --- The catalog


def display(model):
    """The old names have no capitals: words get one, codes are all capitals."""

    def cased(match):
        group = match.group()
        around = model[max(match.start() - 1, 0) : match.end() + 1]
        if group == "x" and len(around) == 3 and around[0].isdigit() and around[2].isdigit():
            return group  # 4x4, but CRF450X
        word = len(group) > 3 or group in SHORT_WORDS
        return group.capitalize() if word else group.upper()

    return re.sub(r"[^\W\d_]+", cased, model)


def plain(text):
    decomposed = unicodedata.normalize("NFKD", text.lower())
    return "".join(c for c in decomposed if not unicodedata.combining(c))


def make_id(brand, model):
    return re.sub(r"[^a-z0-9]+", "-", plain(brand + " " + model)).strip("-")


def same_name(text):
    """Equal for two names the loader would refuse: its rules 1 and 3, in normalize.rs."""
    text = text.lower().translate(PLAIN_LETTERS)
    text = "".join(c for c in text if not COMBINING_MARK.match(c))
    groups = []
    for group in re.findall(r"[^\W\d_]+|[0-9]+", text):
        number = groups[-1] if groups and groups[-1].isdigit() else None
        if group == "cc":
            continue
        if number and group in UNITS and (group != "v" or number in VOLTAGES):
            groups[-1] = BREAK
        else:
            groups.append(group)
    return tuple(groups)


def build(old, version, brands, decisions):
    """The catalog and the summary of the run."""
    decided = by_source(decisions)
    counts = collections.Counter()
    left_out = collections.Counter()

    # Old entries without a model first: from here on, one with a given model is like any other.
    without_model = collections.Counter(b for b, model in old if model is None and b != GENERAL)
    for brand, count in sorted(without_model.items()):
        if count > 1:
            raise Refused("%s has %d old entries without a model" % (brand, count))
    names = collections.Counter()
    used = set()
    for source in old:
        decision = decided.get(source)
        if source[0] == GENERAL:
            counts["general courses"] += 1
            continue
        if source[1] is None:
            if decision is None:
                raise Refused("%s needs a decision" % name(source))
            used.add(source)
            if decision["kind"] == "model given":
                counts["model given by the owner"] += 1
                source = (source[0], decision["model"])
                decision = decided.get(source)
            elif decision["kind"] == "general":
                counts["general material without a model"] += 1
                continue
        if decision is not None and decision["kind"] == "leave out":
            left_out[source] += 1
            used.add(source)
            continue
        names[source] += 1
    unused = sorted(set(decided) - used - set(names), key=name)
    if unused:
        raise Refused("not in the old list: %s" % "; ".join(name(source) for source in unused))
    pending = [decision for decision in decisions if decision["kind"] == "pending"]
    if pending:
        waiting = [name(source) for decision in pending for source in decision["sources"]]
        raise Refused("%d pending decision(s): %s" % (len(pending), "; ".join(waiting)))

    entries = {}
    for source in sorted(names):
        decision = decided.get(source)
        if decision is None or decision["kind"] == "keep":
            targets = [{"model": display(source[1])}]
        else:
            targets = decision["entries"]
        for target in targets:
            brand = target.get("brand") or brands.get(source[0])
            if not is_text(brand):
                raise Refused("brands has no name for %s" % source[0])
            add(entries, brand, target, source, decision)
    check_kinds(decisions, entries)
    check_names(entries)

    counts["old entries"] = len(old)
    counts["old entries in the catalog"] = sum(names.values())
    counts["old entries left out"] = sum(left_out.values())
    covered = sum(counts[key] for key in (
        "general courses", "general material without a model",
        "old entries in the catalog", "old entries left out",
    ))
    if covered != len(old):
        raise Refused("an old entry is not accounted for")
    counts["different names in the catalog"] = len(names)
    counts["names without a decision"] = sum(1 for source in names if source not in decided)
    counts["entries"] = len(entries)
    kinds = collections.Counter()
    for decision in decisions:
        kinds[decision["kind"]] += 1
        kinds[decision["kind"], "names"] += len(decision["sources"])
    catalog = {
        "schema": 1,
        "version": version,
        "entries": [
            {
                "id": key,
                "brand": entries[key]["brand"],
                "model": entries[key]["model"],
                "aliases": entries[key]["aliases"],
                "sources": [{"brand": b, "model": m} for b, m in entries[key]["sources"]],
            }
            for key in sorted(entries)
        ],
    }
    reasons = [(source, count, decided[source]["reason"]) for source, count in left_out.items()]
    return catalog, (counts, kinds, sorted(reasons, key=lambda item: name(item[0])))


def add(entries, brand, target, source, decision):
    model = target["model"]
    key = make_id(brand, model)
    entry = entries.setdefault(
        key, {"brand": brand, "model": model, "aliases": [], "sources": [], "decisions": []}
    )
    if (entry["brand"], entry["model"]) != (brand, model):
        raise Refused("ID %s has two names: %s and %s" % (key, entry["model"], model))
    entry["sources"].append(source)
    entry["decisions"].append(decision)
    for alias in target.get("aliases", []):
        if alias not in entry["aliases"]:
            entry["aliases"].append(alias)


def check_kinds(decisions, entries):
    """Names come together only through a merge or a split."""
    for key, entry in entries.items():
        plain_names = [
            source
            for source, decision in zip(entry["sources"], entry["decisions"])
            if decision is None or decision["kind"] in ("rename", "keep")
        ]
        if len(plain_names) > 1:
            raise Refused(
                "%s joins names without a merge: %s"
                % (key, "; ".join(name(source) for source in plain_names))
            )
    for decision in decisions:
        if decision["kind"] == "merge":
            joined = [e for e in entries.values() if any(d is decision for d in e["decisions"])]
            if any(len(entry["sources"]) < 2 for entry in joined):
                raise Refused("a merge joins nothing: %s" % name(decision["sources"][0]))


def check_names(entries):
    owners = {}
    for key, entry in sorted(entries.items()):
        own = set()
        for text in [entry["model"]] + entry["aliases"]:
            groups = same_name(text)
            if groups in own:
                raise Refused("%s has the same name twice: %s" % (key, text))
            own.add(groups)
            first = owners.setdefault(groups, key)
            if first != key:
                raise Refused("%s and %s have the same name: %s" % (first, key, text))


def write(path, catalog):
    """To a temporary file of the same folder, then a rename: never a half-written file."""
    data = (json.dumps(catalog, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    descriptor, temporary = tempfile.mkstemp(dir=os.path.dirname(os.path.abspath(path)))
    try:
        with os.fdopen(descriptor, "wb") as file:
            file.write(data)
        os.replace(temporary, path)
    except BaseException:
        os.unlink(temporary)
        raise
    return hashlib.sha256(data).hexdigest()


def main(arguments=None):
    parser = argparse.ArgumentParser(description="Build the motorcycle catalog.")
    parser.add_argument("old_list", metavar="BRAND_JSON")
    parser.add_argument("--decisions", default=os.path.join(CATALOG, "decisions.json"))
    parser.add_argument("--output", default=os.path.join(CATALOG, "catalog.json"))
    options = parser.parse_args(arguments)
    # The old names have letters that a Windows console may not.
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    try:
        old = read_old_list(options.old_list)
        catalog, (counts, kinds, left_out) = build(old, *read_decisions(options.decisions))
        digest = write(options.output, catalog)
    except Refused as error:
        print("ERROR: %s. Nothing was written." % error, file=sys.stderr)
        return 1
    except OSError as error:
        print("ERROR: the catalog cannot be written: %s" % error.strerror, file=sys.stderr)
        return 1
    except Exception as error:  # Its message could hold a part of the old list.
        print("ERROR: unexpected %s. Nothing was written." % type(error).__name__, file=sys.stderr)
        return 1
    for label in sorted(counts):
        print("%s: %d" % (label, counts[label]))
    for kind in KINDS:
        if kinds[kind]:
            print("decisions, %s: %d (%d names)" % (kind, kinds[kind], kinds[kind, "names"]))
    for source, count, reason in left_out:
        print("left out: %s (%d): %s" % (name(source), count, reason))
    print("catalog SHA-256: %s" % digest)
    return 0


if __name__ == "__main__":
    sys.exit(main())
