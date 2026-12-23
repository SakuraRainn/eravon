#!/usr/bin/env python3
"""ledger-view.py <audit.json>: what the frozen galeed/1 core decides for an
audit input, in the shape the payout law's section 5.2 reads: the lineage
(galeed/1 s7.4), and each ledger entry (s8.1) with its bytes and its ANCHORED
row (s8.7 item 5).  A gauge beside the criteria (HARNESS-PAYOUT.md): an
independent implementation of a law that reads a ledger may take these
upstream readings from here.  Output is one canonical JSON value, exit 0;
exit 2 for a path it cannot read or bytes the reader refuses."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "impl-py"))

from glcanon import Fault, Obj, canon      # noqa: E402
from glentry import validate               # noqa: E402
import glaudit                             # noqa: E402


def main(argv):
    if len(argv) != 2:
        sys.stderr.write("usage: ledger-view.py <audit.json>\n")
        return 2
    try:
        with open(argv[1], "rb") as fh:
            raw = fh.read()
    except OSError as exc:
        sys.stderr.write("ledger-view: cannot read %s: %s\n" % (argv[1], exc))
        return 2
    try:
        (root, anchors, _basis) = glaudit._read_inputs(glaudit.load_input(raw))
        report = glaudit.audit(raw)
    except glaudit.NoLabel:
        sys.stdout.buffer.write(canon(Obj([("ok", False), ("reason", "NO_LABEL")])))
        return 0
    seen = set()
    entries = []
    for a in anchors:
        if a.entry is None or a.entry in seen:
            continue
        seen.add(a.entry)
        try:
            entries.append(validate(a.entry))
        except Fault:
            pass
    lineage = sorted(glaudit._lineage(root, entries, anchors))
    by_eid = dict((e.eid, e) for e in entries)
    ledger = [Obj([("anchors", row.dict()["anchors"]), ("entry", "0x" + by_eid[row.dict()["entry_id"]].raw.hex()),
                   ("entry_id", row.dict()["entry_id"])]) for row in report.dict()["anchored"]]
    sys.stdout.buffer.write(canon(Obj([("ledger", ledger), ("lineage", lineage), ("ok", True)])))
    return 0


if __name__ == "__main__":
    sys.setrecursionlimit(10000)
    sys.exit(main(sys.argv))
