#!/usr/bin/env python3
"""gpo: the galeed.payout/1 criterion in pure Python 3, over the frozen
galeed/1 core in ../impl-py and the frozen galeed.roster/1 core in
../roster-py.  Command-line contract: HARNESS-PAYOUT.md."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "impl-py"))
sys.path.insert(0, os.path.join(HERE, "..", "roster-py"))

from glcanon import Obj, canon                                    # noqa: E402
from glentry import is_hex, is_int                                # noqa: E402
import glaudit                                                    # noqa: E402
import grolaw                                                     # noqa: E402
import gpolaw                                                     # noqa: E402

BOUND = 16 * 1024 * 1024


def emit(v):
    sys.stdout.buffer.write(canon(v))
    sys.stdout.buffer.flush()


def die(msg):
    sys.stderr.write(msg + "\n")
    sys.exit(2)


def read_json(path):
    try:
        with open(path, "rb") as fh:
            b = fh.read(BOUND + 1)
    except OSError as exc:
        die("gpo: cannot read %s: %s" % (path, exc))
    if len(b) > BOUND:
        die("gpo: %s is above the sixteen-mebibyte bound" % path)
    try:
        return glaudit.load_input(b)
    except glaudit.NoLabel:
        die("gpo: %s is not readable by the reader" % path)


def transport_hex(v):
    if not isinstance(v, str) or len(v) < 2 or v[0] != "0" or v[1] != "x":
        return None
    body = v[2:]
    if len(body) % 2:
        return None
    for c in body:
        if c not in "0123456789abcdefABCDEF":
            return None
    return bytes.fromhex(body)


def publication_of(v, timed):
    if not isinstance(v, Obj):
        return None
    d = v.dict()
    if "emitter" not in d or not is_hex(d["emitter"], 20):
        return None
    if "blockNumber" not in d or not is_int(d["blockNumber"]):
        return None
    if "logIndex" not in d or not is_int(d["logIndex"]):
        return None
    if "document" not in d:
        return None
    doc = transport_hex(d["document"])
    if doc is None:
        return None
    if "word" not in d or not is_hex(d["word"], 32):
        return None
    p = {"emitter": d["emitter"], "blockNumber": d["blockNumber"],
         "logIndex": d["logIndex"], "document": doc, "word": d["word"]}
    if timed:
        if "blockTimestamp" not in d or not is_int(d["blockTimestamp"]):
            return None
        p["blockTimestamp"] = d["blockTimestamp"]
    return p


def _record(v, hexes):
    if not isinstance(v, Obj):
        return None
    d = v.dict()
    for k in ("emitter", "blockNumber", "logIndex") + hexes:
        if k not in d:
            return None
    if not is_hex(d["emitter"], 20) or not is_int(d["blockNumber"]) or not is_int(d["logIndex"]):
        return None
    for k in hexes:
        if not is_hex(d[k], 20):
            return None
    return dict((k, d[k]) for k in ("emitter", "blockNumber", "logIndex") + hexes)


def logs_of(v):
    if not isinstance(v, Obj):
        die("gpo: logs is not an object")
    d = v.dict()
    for k in ("publications", "statuses", "declarations", "accessions"):
        if k not in d or not isinstance(d[k], list):
            die("gpo: logs.%s is not an array" % k)
    pubs = [publication_of(x, True) for x in d["publications"]]
    decls = [_record(x, ("to",)) for x in d["declarations"]]
    accs = [_record(x, ("holder", "root")) for x in d["accessions"]]
    statuses = []
    for x in d["statuses"]:
        sd = x.dict() if isinstance(x, Obj) else {}
        if "emitter" not in sd or not is_hex(sd["emitter"], 20) or "blockNumber" not in sd \
                or not is_int(sd["blockNumber"]) or "logIndex" not in sd \
                or not is_int(sd["logIndex"]) or "active" not in sd \
                or not (sd["active"] is True or sd["active"] is False):
            die("gpo: a status is outside its form")
        statuses.append(sd)
    if any(x is None for x in pubs + decls + accs):
        die("gpo: a record of logs is outside its form")
    seen = set()
    for x in pubs + decls + accs + statuses:
        key = (x["blockNumber"], x["logIndex"])
        if key in seen:
            die("gpo: two records of logs share (blockNumber, logIndex)")
        seen.add(key)
    return grolaw.Logs(pubs, [], decls, accs)


def seat_of(v):
    if not isinstance(v, Obj):
        die("gpo: seat is not an object")
    d = v.dict()
    want = (("contract", lambda x: is_hex(x, 20)), ("codeHash", lambda x: is_hex(x, 32)),
            ("judge", lambda x: is_hex(x, 20)), ("amanahHash", lambda x: is_hex(x, 32)),
            ("parties", lambda x: isinstance(x, list) and all(is_hex(a, 20) for a in x)),
            ("standbyCredited", gpolaw.is_uint), ("rulingCredited", gpolaw.is_uint),
            ("blockNumber", is_int), ("blockTimestamp", is_int), ("accepted", is_int),
            ("payout", lambda x: x is None or is_hex(x, 20)),
            ("others", lambda x: isinstance(x, list) and all(is_int(b) for b in x)))
    for k, ok in want:
        if k not in d or not ok(d[k]):
            die("gpo: seat.%s is outside its form" % k)
    return dict((k, d[k]) for k, _ in want)


def split_of(v):
    if not isinstance(v, Obj):
        die("gpo: split is not an object")
    d = v.dict()
    if "codeHash" not in d or not (d["codeHash"] is None or is_hex(d["codeHash"], 32)):
        die("gpo: split.codeHash is outside its form")
    if "terms" not in d:
        die("gpo: split.terms is absent")
    terms = d["terms"]
    if terms is not None:
        td = terms.dict() if isinstance(terms, Obj) else {}
        if "fixed" not in td or not isinstance(td["fixed"], list):
            die("gpo: split.terms.fixed is not an array")
        rows = []
        for el in td["fixed"]:
            ed = el.dict() if isinstance(el, Obj) else {}
            if "payee" not in ed or not is_hex(ed["payee"], 20) or "bps" not in ed \
                    or not is_int(ed["bps"]):
                die("gpo: a row of split.terms.fixed is outside its form")
            rows.append((ed["payee"], ed["bps"]))
        terms = rows
    return {"codeHash": d["codeHash"], "terms": terms}


def load_input(path):
    v = read_json(path)
    if not isinstance(v, Obj):
        die("gpo: the input's root is not an object")
    d = v.dict()
    for k in ("chain", "publisher", "logs", "seat", "split"):
        if k not in d:
            die("gpo: the input lacks %s" % k)
    if not is_int(d["chain"]):
        die("gpo: chain is not an int")
    pub = d["publisher"]
    pd = pub.dict() if isinstance(pub, Obj) else {}
    if ("guild" in pd) == ("judge" in pd):
        die("gpo: publisher carries exactly one of guild and judge")
    if "guild" in pd:
        if not is_hex(pd["guild"], 20):
            die("gpo: publisher.guild is not hex20")
        publisher = {"guild": pd["guild"]}
    else:
        publisher = {"judge": pd["judge"]}
    return {"chain": d["chain"], "publisher": publisher, "logs": logs_of(d["logs"]),
            "seat": seat_of(d["seat"]), "split": split_of(d["split"])}


def _read(fn):
    try:
        act, r = fn()
    except gpolaw.Fault as f:
        emit(Obj([("ok", False), ("token", f.token)]))
        return
    emit(gpolaw.shown(act, r))


def cmd_read_doc(argv):
    if len(argv) != 1:
        die("usage: gpo read-doc <publication.json>")
    p = publication_of(read_json(argv[0]), False)
    if p is None:
        die("gpo: the publication is outside its form")
    _read(lambda: gpolaw.read_document(p))


def cmd_read_body(argv):
    if len(argv) != 1:
        die("usage: gpo read-body <body.json>")
    v = read_json(argv[0])
    if not isinstance(v, Obj):
        die("gpo: the body's root is not an object")
    _read(lambda: gpolaw.read_body(v))


def cmd_verdict(argv):
    if len(argv) != 1:
        die("usage: gpo verdict <input.json>")
    inp = load_input(argv[0])
    try:
        emit(gpolaw.verdict(inp))
    except gpolaw.NoLabel:
        emit(Obj([("ok", False), ("reason", "NO_LABEL")]))


def cmd_overall(argv):
    if len(argv) != 1:
        die("usage: gpo overall <verdicts.json>")
    v = read_json(argv[0])
    if not isinstance(v, list) or not all(isinstance(w, str) and w in gpolaw.WORST_FIRST for w in v):
        die("gpo: the file is not an array of verdict words")
    emit(Obj([("overall", gpolaw.overall(v))]))


COMMANDS = {"read-doc": cmd_read_doc, "read-body": cmd_read_body, "verdict": cmd_verdict,
            "overall": cmd_overall}


def main(argv):
    if len(argv) < 2 or argv[1] not in COMMANDS:
        die("usage: gpo {read-doc|read-body|verdict|overall} ...")
    COMMANDS[argv[1]](argv[2:])
    return 0


if __name__ == "__main__":
    sys.setrecursionlimit(10000)
    sys.exit(main(sys.argv))
