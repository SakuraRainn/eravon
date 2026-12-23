#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
gen.py - corpus generator for the `galeed.payout/1` convergence run.

Written from docs/galeed-payout-v1.md and galeed-conformance/HARNESS-PAYOUT.md.
Every case carries a `predicted` answer (or `null` where the case is harness
misuse and the expected outcome is exit 2 with no output). A verdict case is
built as a scenario: the builder writes the input file and, beside it, a model
of what the input means (whose documents stand where, read or not); the
prediction is computed from the model by this file's own reading of the law,
and every hand-built scenario also states the verdict it was built to show,
which the generator checks against that reading before it writes the case.
The prediction is a third opinion beside the criterion and the
implementations under test, never authoritative. Signed entries, keccak256,
and the canonical writer are borrowed from ../corpus/gen.py, the galeed/1
generator.

Usage:  python3 gen.py --seed 1
Populates ./docs, ./bodies, ./inputs, ./lists and writes manifest.json.
"""
import argparse
import hashlib
import json
import os
import random
import re
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if not os.path.isfile(os.path.join(HERE, "..", "corpus", "gen.py")):
    sys.exit("this generator borrows ../corpus/gen.py, the galeed/1 generator, which is not beside it")
sys.dont_write_bytecode = True  # the criteria's trees stay as committed
sys.path.insert(0, os.path.join(HERE, "..", "corpus"))
import gen as G  # noqa: E402

KIND = "galeed.payout/1"
KGA = "galeed.guildamanah/1"
N_ORDER = 0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141
ZERO = "0x" + "00" * 20
REG = "0x" + "11" * 20
DAY = 86400
T0 = 1_700_000_000
# the public split's standard (law s8.3)
STD_HASH = "0xca4ff74f4caca2c377ee1e6122ae83940a87ee31f5447aa1f3c0675ec32b456c"
STD_ADDR = "0xefcbf02574be70dbe44d03bcb68317589a48b7bf"
EMPTY_HASH = "0xc5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470"
MAXU = 2 ** 256 - 1

MANIFEST = []
BOUNDS = []
RNG = random.Random(1)
ADDR = {}
KEYS = {}
_n = {"docs": 0, "bodies": 0, "inputs": 0, "lists": 0}


def A(tag):
    """A deterministic lowercase nonzero hex20 for a tag, drawn from the seed."""
    if tag not in ADDR:
        ADDR[tag] = "0x" + "".join("%02x" % RNG.randrange(256) for _ in range(19)) + "%02x" % RNG.randrange(1, 256)
    return ADDR[tag]


def key(tag):
    if tag not in KEYS:
        KEYS[tag] = RNG.randrange(1, N_ORDER - 1)
    return KEYS[tag]


def kaddr(tag):
    return G.privkey_to_addr_hex(key(tag))


def H32():
    return "0x" + "".join("%02x" % RNG.randrange(256) for _ in range(32))


def hx(b):
    return "0x" + b.hex()


def sha(b):
    return "0x" + hashlib.sha256(b).hexdigest()


def kec(b):
    return hx(G.keccak256(b))


def jbytes(d):
    """Document bytes as a tool writes them: the canonical form of galeed/1 s3.4."""
    return G.cbytes(G.J(d))


def loose(d):
    """Document bytes in a spelling that is not canonical: member order as
    given, a space after each colon."""
    return json.dumps(d, ensure_ascii=False, separators=(",", ": ")).encode("utf-8")


def write(cat, slug, data):
    _n[cat] += 1
    name = "%s%04d_%s.json" % (cat[0], _n[cat], slug)
    path = os.path.join(cat, name)
    with open(os.path.join(HERE, path), "wb") as f:
        f.write(data if isinstance(data, bytes) else json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    return path


def case(cmd, args, note, predicted):
    MANIFEST.append({"cmd": cmd, "args": args, "path": args[-1], "note": note, "predicted": predicted})
    return args[-1]


def bound(rule, inside, outside):
    """A closed boundary and the case on each side of it (law s14.1)."""
    BOUNDS.append({"rule": rule, "in": inside, "out": outside})


# --------------------------------------------------------------------------
# documents
# --------------------------------------------------------------------------

def sched(*segs):
    return [({"bps": b, "days": d} if d is not None else {"bps": b}) for b, d in segs]


def referral(_g=None, **kw):
    d = {"act": "referral", "chainId": 1, "broker": A("broker"), "from": T0, "until": T0 + 400 * DAY,
         "schedule": sched((3000, 180), (2000, 180), (1000, None)), "split": {}}
    if _g is not None:
        d.update({"kind": KIND, "guild": _g, "issued": T0})
    for k, v in kw.items():
        if v is DROP:
            d.pop(k, None)
        else:
            d[k] = v
    return d


def client(_g=None, **kw):
    d = {"act": "client", "declaration": "0x" + "ab" * 32, "client": A("client")}
    if _g is not None:
        d.update({"kind": KIND, "guild": _g, "issued": T0})
    for k, v in kw.items():
        if v is DROP:
            d.pop(k, None)
        else:
            d[k] = v
    return d


def dues(_g, **kw):
    d = {"kind": KIND, "guild": _g, "issued": T0, "act": "dues", "chainId": 1, "bps": 1000,
         "from": T0, "until": T0 + 400 * DAY, "split": {"payee": A("treasury")}}
    for k, v in kw.items():
        if v is DROP:
            d.pop(k, None)
        else:
            d[k] = v
    return d


def consent(**kw):
    d = {"kind": KIND, "act": "consent", "replaces": "0x" + "cd" * 32, "by": "0x" + "ef" * 32}
    for k, v in kw.items():
        if v is DROP:
            d.pop(k, None)
        else:
            d[k] = v
    return d


class _Drop(object):
    pass


DROP = _Drop()


def shown_schedule(v):
    return [dict(x) for x in v]


def shown(d, guild):
    """The read answer of a document that reads, from its dict."""
    act = d["act"]
    doc = {}
    if act == "referral":
        for k in ("chainId", "broker", "from", "until"):
            doc[k] = d[k]
        doc["schedule"] = [({"bps": x["bps"], "days": x["days"]} if "days" in x else {"bps": x["bps"]}) for x in d["schedule"]]
        if "payout" in d:
            doc["payout"] = d["payout"]
        else:
            doc["split"] = dict((k, d["split"][k]) for k in ("guildPayee", "guildBps") if k in d["split"])
        if "replaces" in d:
            doc["replaces"] = d["replaces"]
        if "note_md" in d:
            doc["note_md"] = d["note_md"]
    elif act == "client":
        doc = {"declaration": d["declaration"], "client": d["client"]}
        if "until" in d:
            doc["until"] = d["until"]
    elif act == "dues":
        for k in ("chainId", "bps", "from", "until"):
            doc[k] = d[k]
        if "payout" in d:
            doc["payout"] = d["payout"]
        else:
            doc["split"] = {"payee": d["split"]["payee"]}
        if "note_md" in d:
            doc["note_md"] = d["note_md"]
    else:
        doc = {"replaces": d["replaces"], "by": d["by"]}
    if guild and act != "consent":
        doc["guild"] = d["guild"]
        doc["issued"] = d["issued"]
    return {"act": act, "doc": doc, "ok": True}


def bad(token):
    return {"ok": False, "token": token}


def pubfile(emitter, doc_bytes, word=None):
    return {"emitter": emitter, "blockNumber": 7, "logIndex": 3, "document": hx(doc_bytes),
            "word": kec(doc_bytes) if word is None else word}


def D(slug, emitter, d, note, pred, raw=None, word=None):
    b = raw if raw is not None else jbytes(d)
    return case("read-doc", [write("docs", slug, pubfile(emitter, b, word))], note, pred)


def B(slug, d, note, pred, raw=None):
    b = raw if raw is not None else jbytes(d)
    return case("read-body", [write("bodies", slug, b)], note, pred)


def build_docs():
    g = A("guild")
    br = A("broker")
    # ---- carrier steps ----
    ok = referral(g)
    p_ok = D("referral_ok", g, ok, "a referral declaration with three segments, the last without days", shown(ok, True))
    D("hash", g, ok, "word is not keccak256 of the document", bad("E_HASH"), word="0x" + "00" * 32)
    D("json_unreadable", g, None, "bytes the reader refuses", bad("E_JSON"), raw=b'{"kind":"galeed.payout/1",')
    D("json_fraction", g, None, "a fraction anywhere makes the bytes unreadable", bad("E_JSON"),
      raw=jbytes(ok)[:-1] + b',"x":1.5}')
    D("json_array", g, None, "a readable value that is no object", bad("E_JSON"), raw=b'[1,2]')
    D("json_dup", g, None, "a repeated member name", bad("E_JSON"), raw=jbytes(ok)[:-1] + b',"act":"referral"}')
    D("kind_absent", g, referral(g, kind=DROP), "kind absent", bad("E_KIND"))
    D("kind_number", g, referral(g, kind=1), "kind not a string", bad("E_KIND"))
    D("kind_other", g, referral(g, kind="galeed.payout/2"), "another version of the kind", bad("E_KIND"))
    D("kind_roster", g, referral(g, kind="galeed.roster/1"), "another kind of the family", bad("E_KIND"))
    D("hash_before_json", g, None, "the word is tested before the bytes are read", bad("E_HASH"), raw=b'{', word="0x" + "00" * 32)
    D("json_before_kind", g, None, "unreadable bytes whose word matches", bad("E_JSON"), raw=b'{"kind":')
    D("act_absent", g, referral(g, act=DROP), "act absent", bad("E_ACT"))
    D("act_number", g, referral(g, act=7), "act not a string", bad("E_ACT"))
    D("act_other", g, referral(g, act="rebate"), "act outside the four", bad("E_ACT"))
    D("act_case", g, referral(g, act="Referral"), "act compared bytewise", bad("E_ACT"))
    D("kind_before_act", g, referral(g, kind="x", act=7), "kind decided before act", bad("E_KIND"))
    D("guild_absent", g, referral(g, guild=DROP), "guild absent", bad("E_GUILD"))
    D("guild_other", g, referral(A("stranger")), "guild is not the publishing address", bad("E_GUILD"))
    D("guild_number", g, referral(g, guild=1), "guild not a string", bad("E_GUILD"))
    D("issued_absent", g, referral(g, issued=DROP), "issued absent", bad("E_ISSUED"))
    D("issued_string", g, referral(g, issued="1700000000"), "issued not an int", bad("E_ISSUED"))
    D("act_before_guild", g, referral(g, guild=DROP, act="x"), "act decided before guild", bad("E_ACT"))
    D("guild_before_issued", g, referral(g, guild=DROP, issued=DROP), "guild decided before issued", bad("E_GUILD"))
    D("issued_before_table", g, referral(g, issued=DROP, chainId=DROP), "issued decided before the table", bad("E_ISSUED"))
    D("loose_spelling", g, None, "a document that is not canonical reads all the same", shown(ok, True), raw=loose(ok))
    extra = referral(g, color="blue", split={"memo": [1, {"a": None}]})
    D("extra_members", g, extra, "members beyond the table, at the root and inside split, are data", shown(extra, True))

    # ---- referral table, in its order ----
    def R(slug, note, token, **kw):
        return D("referral_" + slug, g, referral(g, **kw), note, bad(token) if token else shown(referral(g, **kw), True))
    R("chain_absent", "chainId absent", "E_CHAIN", chainId=DROP)
    R("chain_string", "chainId a string", "E_CHAIN", chainId="1")
    R("chain_bool", "chainId a boolean", "E_CHAIN", chainId=True)
    R("chain_zero", "chainId zero is an int", None, chainId=0)
    R("broker_absent", "broker absent", "E_BROKER", broker=DROP)
    R("broker_zero", "broker the zero address", "E_BROKER", broker=ZERO)
    R("broker_upper", "broker with an uppercase digit", "E_BROKER", broker="0x" + "AB" * 20)
    R("broker_short", "broker of another length", "E_BROKER", broker="0x" + "ab" * 19)
    R("broker_noprefix", "broker without 0x", "E_BROKER", broker="ab" * 21)
    R("from_absent", "from absent", "E_PERIOD", **{"from": DROP})
    R("until_absent", "until absent", "E_PERIOD", until=DROP)
    R("from_string", "from not an int", "E_PERIOD", **{"from": "0"})
    i1 = R("period_one_second", "until one second after from", None, **{"from": 5, "until": 6})
    o1 = R("period_equal", "until equal to from", "E_PERIOD", **{"from": 5, "until": 5})
    bound("s3.1 until greater than from", i1, o1)
    R("period_reversed", "until before from", "E_PERIOD", **{"from": 6, "until": 5})
    R("chain_before_broker", "chainId decided before broker", "E_CHAIN", chainId=DROP, broker=DROP)
    R("broker_before_period", "broker decided before the period", "E_BROKER", broker=DROP, until=DROP)
    R("period_before_schedule", "the period decided before the schedule", "E_PERIOD", until=DROP, schedule=[])
    # schedule
    R("schedule_absent", "schedule absent", "E_SCHEDULE", schedule=DROP)
    R("schedule_object", "schedule not an array", "E_SCHEDULE", schedule={"bps": 1})
    o = R("schedule_empty", "no segment", "E_SCHEDULE", schedule=[])
    i = R("schedule_one", "one segment", None, schedule=sched((2000, 180)))
    bound("s3.1 at least one segment", i, o)
    i = R("schedule_eight", "eight segments", None, schedule=sched(*[(1000 + k, 10) for k in range(8)]))
    o = R("schedule_nine", "nine segments", "E_SCHEDULE", schedule=sched(*[(1000 + k, 10) for k in range(9)]))
    bound("s3.1 at most eight segments", i, o)
    R("schedule_two", "two segments, both with days", None, schedule=sched((3000, 90), (1500, 90)))
    R("schedule_element_number", "an element that is no object", "E_SCHEDULE", schedule=[2000])
    R("schedule_bps_absent", "a segment without bps", "E_SCHEDULE", schedule=[{"days": 10}])
    R("schedule_bps_string", "bps a string", "E_SCHEDULE", schedule=[{"bps": "2000", "days": 10}])
    o = R("schedule_bps_0", "bps 0", "E_SCHEDULE", schedule=sched((0, 10)))
    i = R("schedule_bps_1", "bps 1", None, schedule=sched((1, 10)))
    bound("s3.1 bps at least 1", i, o)
    i = R("schedule_bps_10000", "bps 10000", None, schedule=sched((10000, 10)))
    o = R("schedule_bps_10001", "bps 10001", "E_SCHEDULE", schedule=sched((10001, 10)))
    bound("s3.1 bps at most 10000", i, o)
    o = R("schedule_days_0", "days 0", "E_SCHEDULE", schedule=sched((2000, 0)))
    i = R("schedule_days_1", "days 1", None, schedule=sched((2000, 1)))
    bound("s3.1 days at least 1", i, o)
    i = R("schedule_days_36500", "days 36500", None, schedule=sched((2000, 36500)))
    o = R("schedule_days_36501", "days 36501", "E_SCHEDULE", schedule=sched((2000, 36501)))
    bound("s3.1 days at most 36500", i, o)
    R("schedule_days_string", "days a string", "E_SCHEDULE", schedule=[{"bps": 2000, "days": "10"}])
    R("schedule_days_null", "days present as null", "E_SCHEDULE", schedule=[{"bps": 2000, "days": None}])
    R("schedule_inner_without_days", "a segment before the last without days", "E_SCHEDULE", schedule=[{"bps": 3000}, {"bps": 2000, "days": 10}])
    R("schedule_last_days_bad", "the last segment's days, where present, are in range", "E_SCHEDULE", schedule=[{"bps": 3000, "days": 10}, {"bps": 2000, "days": 0}])
    R("schedule_extra_member", "a segment carrying a member beyond the two", None, schedule=[{"bps": 3000, "days": 10, "label": "first"}])
    R("schedule_before_target", "the schedule decided before the target", "E_SCHEDULE", schedule=[], split=DROP)
    # target
    R("target_neither", "neither split nor payout", "E_TARGET", split=DROP)
    R("target_both", "both split and payout", "E_TARGET", payout=A("vault"))
    R("payout_ok", "payout with its one segment", None, split=DROP, payout=A("vault"), schedule=sched((2000, 180)))
    R("payout_permanent", "payout with one segment and no days", None, split=DROP, payout=A("vault"), schedule=sched((2000, None)))
    R("payout_zero", "payout the zero address", "E_TARGET", split=DROP, payout=ZERO, schedule=sched((2000, 180)))
    R("payout_upper", "payout with an uppercase digit", "E_TARGET", split=DROP, payout="0x" + "CD" * 20, schedule=sched((2000, 180)))
    o = R("payout_two_segments", "payout with two segments", "E_TARGET", split=DROP, payout=A("vault"), schedule=sched((3000, 90), (2000, 90)))
    bound("s3.1 payout takes exactly one segment", MANIFEST[-4]["path"], o)
    R("split_array", "split not an object", "E_TARGET", split=[])
    R("split_null", "split present as null", "E_TARGET", split=None)
    gs = R("split_guild_share", "the guild's own share beside the broker's", None, split={"guildPayee": A("treasury"), "guildBps": 1000})
    R("split_payee_alone", "guildPayee without guildBps", "E_TARGET", split={"guildPayee": A("treasury")})
    R("split_bps_alone", "guildBps without guildPayee", "E_TARGET", split={"guildBps": 1000})
    R("split_payee_zero", "guildPayee the zero address", "E_TARGET", split={"guildPayee": ZERO, "guildBps": 1000})
    o = R("split_guildbps_0", "guildBps 0", "E_TARGET", split={"guildPayee": A("treasury"), "guildBps": 0})
    i = R("split_guildbps_1", "guildBps 1", None, split={"guildPayee": A("treasury"), "guildBps": 1})
    bound("s3.1 guildBps at least 1", i, o)
    R("split_guildbps_string", "guildBps a string", "E_TARGET", split={"guildPayee": A("treasury"), "guildBps": "1000"})
    i = R("split_sum_10000", "a segment's bps and guildBps together 10000", None, split={"guildPayee": A("treasury"), "guildBps": 7000})
    o = R("split_sum_10001", "a segment's bps and guildBps together 10001", "E_TARGET", split={"guildPayee": A("treasury"), "guildBps": 7001})
    bound("s3.1 every segment's bps with guildBps at most 10000", i, o)
    R("split_sum_later_segment", "the sum is tested on every segment", "E_TARGET", schedule=sched((1000, 10), (6000, 10)), split={"guildPayee": A("treasury"), "guildBps": 4001})
    R("target_before_replaces", "the target decided before replaces", "E_TARGET", split=DROP, replaces="x")
    # replaces, note
    R("replaces_ok", "replaces a hex32", None, replaces="0x" + "12" * 32)
    R("replaces_short", "replaces of another length", "E_REPLACES", replaces="0x" + "12" * 31)
    R("replaces_upper", "replaces with an uppercase digit", "E_REPLACES", replaces="0x" + "AB" * 32)
    R("replaces_null", "replaces present as null", "E_REPLACES", replaces=None)
    R("note_ok", "note_md a string in any script", None, note_md="每单三成，半年后两成。")
    R("note_number", "note_md not a string", "E_NOTE", note_md=5)
    R("replaces_before_note", "replaces decided before note_md", "E_REPLACES", replaces=1, note_md=5)

    # ---- client table ----
    def C(slug, note, token, **kw):
        return D("client_" + slug, g, client(g, **kw), note, bad(token) if token else shown(client(g, **kw), True))
    C("ok", "a client note", None)
    C("until", "a client note with until", None, until=T0 + 900 * DAY)
    C("declaration_absent", "declaration absent", "E_DECLARATION", declaration=DROP)
    C("declaration_short", "declaration of another length", "E_DECLARATION", declaration="0x" + "ab" * 20)
    C("client_absent", "client absent", "E_CLIENT", client=DROP)
    C("client_zero", "client the zero address", "E_CLIENT", client=ZERO)
    C("client_array", "client an array of addresses", "E_CLIENT", client=[A("client")])
    C("until_string", "until not an int", "E_UNTIL", until="never")
    C("until_null", "until present as null", "E_UNTIL", until=None)
    C("declaration_before_client", "declaration decided before client", "E_DECLARATION", declaration=DROP, client=DROP)
    C("client_before_until", "client decided before until", "E_CLIENT", client=DROP, until="x")
    C("extra", "members beyond the table are data", None, chainId="anything", schedule=7)

    # ---- dues table ----
    def U(slug, note, token, **kw):
        return D("dues_" + slug, g, dues(g, **kw), note, bad(token) if token else shown(dues(g, **kw), True))
    U("ok_split", "a dues declaration to the public split", None)
    U("ok_payout", "a dues declaration to an address", None, split=DROP, payout=A("vault"))
    U("chain_absent", "chainId absent", "E_CHAIN", chainId=DROP)
    U("bps_absent", "bps absent", "E_BPS", bps=DROP)
    o = U("bps_0", "bps 0", "E_BPS", bps=0)
    i = U("bps_1", "bps 1", None, bps=1)
    bound("s3.3 bps at least 1", i, o)
    i = U("bps_10000", "bps 10000", None, bps=10000)
    o = U("bps_10001", "bps 10001", "E_BPS", bps=10001)
    bound("s3.3 bps at most 10000", i, o)
    U("bps_string", "bps a string", "E_BPS", bps="1000")
    U("period_equal", "until equal to from", "E_PERIOD", **{"from": 9, "until": 9})
    U("period_absent", "until absent", "E_PERIOD", until=DROP)
    U("target_neither", "neither split nor payout", "E_TARGET", split=DROP)
    U("target_both", "both split and payout", "E_TARGET", payout=A("vault"))
    U("split_no_payee", "split without payee", "E_TARGET", split={})
    U("split_payee_zero", "payee the zero address", "E_TARGET", split={"payee": ZERO})
    U("split_array", "split not an object", "E_TARGET", split=[A("treasury")])
    U("payout_zero", "payout the zero address", "E_TARGET", split=DROP, payout=ZERO)
    U("note_number", "note_md not a string", "E_NOTE", note_md=0)
    U("note_ok", "note_md a string", None, note_md="dues of the pool")
    U("schedule_is_data", "a dues declaration carries no schedule; one written is data", None, schedule=[])
    U("chain_before_bps", "chainId decided before bps", "E_CHAIN", chainId=DROP, bps=0)
    U("bps_before_period", "bps decided before the period", "E_BPS", bps=0, until=DROP)
    U("period_before_target", "the period decided before the target", "E_PERIOD", until=DROP, split=DROP)
    U("target_before_note", "the target decided before note_md", "E_TARGET", split=DROP, note_md=1)

    # ---- consent table ----
    def K(slug, note, token, **kw):
        return D("consent_" + slug, br, consent(**kw), note, bad(token) if token else shown(consent(**kw), False))
    K("ok", "a consent document from the broker's address", None)
    K("with_guild", "a consent document carrying guild and issued: both are data", None, guild=A("guild"), issued="soon")
    K("replaces_absent", "replaces absent", "E_REPLACES", replaces=DROP)
    K("replaces_short", "replaces of another length", "E_REPLACES", replaces="0x12")
    K("by_absent", "by absent", "E_BY", by=DROP)
    K("by_upper", "by with an uppercase digit", "E_BY", by="0x" + "EF" * 32)
    K("replaces_before_by", "replaces decided before by", "E_REPLACES", replaces=DROP, by=DROP)
    # misuse of read-doc
    case("read-doc", [write("docs", "misuse_no_word", {"emitter": g, "blockNumber": 1, "logIndex": 0, "document": hx(jbytes(ok))})], "a publication file without word", None)
    case("read-doc", [write("docs", "misuse_document_text", {"emitter": g, "blockNumber": 1, "logIndex": 0, "document": "kind", "word": "0x" + "00" * 32})], "document outside the transport hex spelling", None)
    case("read-doc", [write("docs", "misuse_unreadable", b'{"emitter":')], "a file the reader refuses", None)
    case("read-doc", ["docs/absent.json"], "a path that names no file", None)
    MANIFEST[-1]["absent"] = ["docs/absent.json"]
    case("read-doc", [p_ok, p_ok], "an argument beyond the list", None)
    MANIFEST.append({"argv": ["read-doc"], "path": "(read-doc without a file)", "note": "no argument", "predicted": None})
    for slug, pf in (("root_array", [1]), ("emitter", dict(pubfile(g, jbytes(ok)), emitter="0x1")), ("block", dict(pubfile(g, jbytes(ok)), blockNumber="7")),
                     ("index", dict(pubfile(g, jbytes(ok)), logIndex=None)), ("no_document", dict((k, v) for k, v in pubfile(g, jbytes(ok)).items() if k != "document")),
                     ("document_odd", dict(pubfile(g, jbytes(ok)), document="0xabc")), ("word_upper", dict(pubfile(g, jbytes(ok)), word="0x" + "AA" * 32))):
        case("read-doc", [write("docs", "misuse_" + slug, pf)], "a publication file outside its form: " + slug, None)

    # ---- bodies (the judge's carrier) ----
    jb = referral()
    B("referral_ok", jb, "a judge's referral declaration", shown(jb, False))
    jp = referral(split=DROP, payout=A("vault"), schedule=sched((2500, None)))
    B("referral_payout", jp, "a judge's referral declaration to an address", shown(jp, False))
    jc = client(until=T0 + 5)
    B("client_ok", jc, "a judge's client note", shown(jc, False))
    B("act_dues", {"act": "dues", "chainId": 1, "bps": 1000, "from": 1, "until": 2, "split": {"payee": A("treasury")}}, "a dues declaration in a judge's ledger is no document", bad("E_ACT"))
    B("act_consent", {"act": "consent", "replaces": "0x" + "cd" * 32, "by": "0x" + "ef" * 32}, "a consent in a judge's ledger is no document", bad("E_ACT"))
    B("act_absent", referral(act=DROP), "act absent", bad("E_ACT"))
    B("act_other", referral(act="annotation"), "act outside the four", bad("E_ACT"))
    B("guild_share", referral(split={"guildPayee": A("treasury"), "guildBps": 1000}), "a guild's share in a judge's declaration", bad("E_TARGET"))
    B("guild_share_half", referral(split={"guildPayee": A("treasury")}), "half a guild's share in a judge's declaration", bad("E_TARGET"))
    B("guild_member_is_data", referral(guild=A("guild"), issued=0, kind="x"), "kind, guild and issued in a body are data", shown(referral(), False))
    B("schedule_nine", referral(schedule=sched(*[(1000, 10)] * 9)), "the table is the guild's", bad("E_SCHEDULE"))
    B("client_zero", client(client=ZERO), "client the zero address", bad("E_CLIENT"))
    B("split_extra", referral(split={"memo": "x"}), "a member of split beyond the guild's two is data", shown(referral(), False))
    case("read-body", [write("bodies", "misuse_array", b'[]')], "a body file whose root is no object", None)
    case("read-body", [write("bodies", "misuse_unreadable", b'{"act":01}')], "a file the reader refuses", None)
    MANIFEST.append({"argv": ["read-body"], "path": "(read-body without a file)", "note": "no argument", "predicted": None})


# --------------------------------------------------------------------------
# scenarios: an input, and the model of what it means
# --------------------------------------------------------------------------

def ts_of(block):
    return T0 + block * 100


class Sc(object):
    """One payout input under construction."""

    def __init__(self, judge=False, chain=1, clock=None):
        self.chain = chain
        self.judge = judge
        self.clock = clock or ts_of     # the chain's block time, by block number
        self.statuses = []
        self.pubs = []
        self.bdecl = []
        self.bacc = []
        self.li = {}
        self.docs = []          # the publisher's documents on the chain, as the model has them
        self.cons = []          # (emitter, replaces, by, position)
        self.track = True
        self.nolabel = False
        self.code = H32()       # the deployment's code hash
        self.contract = A("venue")
        self.word = None
        self.g = A("guild")     # the guild's key in office
        self.query = self.g
        # the judge's ledger
        self.jk = "judge"
        self.ents = []
        self.anch = []
        self.prev = None
        self.seq = 0
        self.root = kaddr("judge")
        self.senders = [self.root]
        self.seatd = None
        self.splitd = {"codeHash": STD_HASH, "terms": None}
        if judge:
            self.entry("genesis", {"statement_md": "a judge's ledger"}, block=1)

    # ---- the registry ----
    def idx(self, block, idx=None):
        if idx is None:
            idx = self.li.get(block, 0)
        self.li[block] = max(self.li.get(block, 0), idx + 1)
        return idx

    def pub(self, emitter, block, d, idx=None, raw=None, ts=None):
        b = raw if raw is not None else jbytes(d)
        i = self.idx(block, idx)
        self.pubs.append({"emitter": emitter, "blockNumber": block, "logIndex": i,
                          "blockTimestamp": ts if ts is not None else self.clock(block),
                          "document": hx(b), "word": kec(b)})
        return kec(b), (block, i)

    def covenant(self, block=5, text="The pool's covenant.", emitter=None, venues="code", quotes=None, chain=None, guild=None, model=True):
        e = emitter or self.g
        d = {"kind": KGA, "guild": guild or e, "chainId": self.chain if chain is None else chain, "issued": T0,
             "version": 1, "text_md": text}
        if venues == "code":
            d["venues"] = [{"chainId": self.chain, "contract": A("anywhere"), "codeHash": self.code}]
        elif venues is not None:
            d["venues"] = venues
        if quotes is not None:
            d["quotes"] = quotes
        self.pub(e, block, d)
        if model:
            self.word = sha(text.encode("utf-8"))
        return sha(text.encode("utf-8"))

    def gdoc(self, block, d, emitter=None, idx=None, model=True, ok=True, ts=None, raw=None):
        """Publish a guild document; `model` says it is the publisher's on the
        chain, `ok` that it reads."""
        e = emitter or self.g
        if d is not None and "guild" not in d and d.get("act") != "consent":
            d = dict(d, kind=KIND, guild=e, issued=T0)
        word, pos = self.pub(e, block, d, idx=idx, raw=raw, ts=ts)
        if model:
            old = [x for x in self.docs if x["id"] == word]
            if old:
                if pos < old[0]["pos"]:
                    old[0]["pos"] = pos
                    old[0]["time"] = ts if ts is not None else self.clock(block)
            else:
                self.docs.append({"id": word, "pos": pos, "time": ts if ts is not None else self.clock(block),
                                  "act": d["act"], "ok": ok, "d": d})
        return word

    def consent(self, block, replaces, by, emitter=None, idx=None, model=True, ts=None):
        e = emitter or A("broker")
        _w, pos = self.pub(e, block, consent(replaces=replaces, by=by), idx=idx, ts=ts)
        if model:
            self.cons.append((e, replaces, by, pos, ts if ts is not None else self.clock(block)))

    def declare(self, block, frm, to, idx=None):
        self.bdecl.append({"emitter": frm, "blockNumber": block, "logIndex": self.idx(block, idx), "to": to})

    def accede(self, block, holder, to, root, idx=None):
        self.bacc.append({"emitter": to, "blockNumber": block, "logIndex": self.idx(block, idx), "holder": holder, "root": root})

    # ---- the ledger ----
    def entry(self, etype, body, block=None, chain=None, k=None, verdict="counted", sender=None, ts=None):
        k = k or self.jk
        e = G.make_entry(key(k), etype, self.seq, self.prev, body)
        self.ents.append(e)
        seq = self.seq
        self.prev, self.seq = G.eid(e), self.seq + 1
        if block is not None:
            self.anchor(e, block, chain=chain, verdict=verdict, sender=sender or kaddr(k), ts=ts)
        return e, G.eid(e), seq

    def anchor(self, e, block, chain=None, verdict="counted", sender=None, ts=None, carry=True):
        r = {"chainId": self.chain if chain is None else chain, "blockNumber": block,
             "blockTimestamp": ts if ts is not None else self.clock(block), "tx": H32(),
             "sender": sender or self.root, "hash": G.eid(e), "verdict": verdict}
        if carry:
            r["entry"] = hx(e)
        self.anch.append(r)

    def entry_at(self, seq, prev, etype, body, k=None):
        """An entry at a position of the caller's choosing; the chain's own
        counter does not move."""
        e = G.make_entry(key(k or self.jk), etype, seq, prev, body)
        self.ents.append(e)
        return e, G.eid(e)

    def model(self, id_, pos, act, d, ok=True, time=None):
        self.docs.append({"id": id_, "pos": pos, "time": time if time is not None else self.clock(pos[0]),
                          "act": act, "ok": ok, "d": d})

    def amanah(self, block=2, venues="code", quotes=None, model=True):
        body = {"version": 1, "text_md": "I rule as follows."}
        if venues == "code":
            body["venues"] = [{"chainId": self.chain, "contract": A("anywhere"), "codeHash": self.code}]
        elif venues is not None:
            body["venues"] = venues
        if quotes is not None:
            body["quotes"] = quotes
        _e, eid, _s = self.entry("amanah", body, block=block)
        if model:
            self.word = eid
        return eid

    def jdoc(self, block, d, model=True, ok=True, chain=None, ts=None, verdict="counted", k=None):
        """Append a payout entry and anchor it; `model` says it is a document
        on the chain."""
        e, eid, seq = self.entry(KIND, d, block=block, chain=chain, ts=ts, verdict=verdict, k=k)
        if model:
            self.docs.append({"id": eid, "pos": (block, seq, eid), "time": ts if ts is not None else self.clock(block),
                              "act": d["act"], "ok": ok, "d": d})
        return eid

    def ref(self, block, emitter=None, model=True, **kw):
        kw.setdefault("chainId", self.chain)
        d = referral(**kw)
        return self.jdoc(block, d) if self.judge else self.gdoc(block, d, emitter=emitter, model=model)

    def note(self, block, declaration, who=None, emitter=None, model=True, **kw):
        d = client(declaration=declaration, client=who or A("client"), **kw)
        return self.jdoc(block, d) if self.judge else self.gdoc(block, d, emitter=emitter, model=model)

    # ---- the seat and the split ----
    def seat(self, block, ts=None, parties=None, payout=ZERO, others=(), judge=None, word=None, credited=("0", "0"), code=None, contract=None, accepted=None):
        self.seatd = {"contract": contract or self.contract, "codeHash": code or self.code,
                      "judge": judge or (self.root if self.judge else A("member")),
                      "amanahHash": word or self.word or H32(),
                      "parties": parties if parties is not None else [A("seller"), A("client")],
                      "standbyCredited": credited[0], "rulingCredited": credited[1],
                      "blockNumber": block, "blockTimestamp": ts if ts is not None else self.clock(block),
                      "accepted": (ts if ts is not None else self.clock(block)) if accepted is None else accepted,
                      "payout": payout, "others": list(others)}

    def terms(self, rows, rest=None):
        self.splitd["terms"] = {"fixed": [{"payee": p, "bps": b} for p, b in rows], "rest": rest or A("wallet")}

    def data(self):
        if self.judge:
            chains = sorted(set([self.chain] + [a["chainId"] for a in self.anch]))
            basis = {"chains": [{"chainId": c, "fromBlock": 0, "toBlock": 10 ** 9, "registries": [REG],
                                 "senders": sorted(set(self.senders))} for c in chains]}
            publisher = {"judge": {"root": self.root, "anchors": self.anch, "basis": basis}}
        else:
            publisher = {"guild": self.query}
        return {"chain": self.chain, "publisher": publisher,
                "logs": {"publications": self.pubs, "statuses": self.statuses, "declarations": self.bdecl, "accessions": self.bacc},
                "seat": self.seatd, "split": self.splitd}


# --------------------------------------------------------------------------
# the generator's own reading of sections 6 to 10, over the model
# --------------------------------------------------------------------------

def p_segments(schedule):
    """[(end or None, bps)] with ends cumulative in seconds."""
    out, end = [], 0
    for x in schedule:
        if "days" in x:
            end += x["days"] * DAY
            out.append((end, x["bps"]))
        else:
            out.append((None, x["bps"]))
    return out


def p_segment(schedule, e, until, seated):
    segs = p_segments(schedule)
    for i, (end, _bps) in enumerate(segs):
        if end is None or e < end:
            return i
    if until is not None and seated <= until:
        return len(segs) - 1
    return None


def p_lines(sc):
    """The versions that stand: {id: position it came to stand at}, {id: id
    of what replaced it}, and {id: block time of the standing position}."""
    decls = dict((x["id"], x) for x in sc.docs if x["act"] == "referral" and x["ok"] and x["d"]["chainId"] == sc.chain)
    stand = dict((i, x["pos"]) for i, x in decls.items() if "replaces" not in x["d"])
    stime = dict((i, x["time"]) for i, x in decls.items() if "replaces" not in x["d"])
    nxt = {}
    grew = True
    while grew:
        grew = False
        for vid in sorted(stand):
            if vid in nxt:
                continue
            cands = []
            for did, d in decls.items():
                if d["d"].get("replaces") != vid or did in stand or not stand[vid] < d["pos"]:
                    continue
                cpos = sorted((c[3], c[4]) for c in sc.cons if c[0] == decls[vid]["d"]["broker"] and c[1] == vid and c[2] == did)
                if not cpos:
                    continue
                cp, ct = cpos[0]
                if sc.judge:
                    at = (max(d["pos"][0], cp[0]), d["pos"][1], d["pos"][2])
                    tm = d["time"] if d["pos"][0] >= cp[0] else ct
                else:
                    at, tm = (d["pos"], d["time"]) if d["pos"] > cp else (cp, ct)
                cands.append((at, did, tm))
            if cands:
                at, did, tm = min(cands)
                stand[did] = at
                stime[did] = tm
                nxt[vid] = did
                grew = True
    return decls, stand, nxt, stime


def p_answer(verdict, reason=None, cover=None, credited=None, bps=None):
    a = {"ok": True, "verdict": verdict}
    if reason is not None:
        a["reason"] = reason
    if cover is not None:
        a["cover"] = cover
        a["credited"] = str(credited)
        a["due"] = str(credited * bps // 10000)
    return a


def predict(sc):
    if sc.nolabel:
        return {"ok": False, "reason": "NO_LABEL"}
    if not sc.track:
        return p_answer("out-of-scope")
    s = sc.seatd
    sb, st = s["blockNumber"], s["blockTimestamp"]
    decls, stand, nxt, stime = p_lines(sc)
    hits = []
    for n in sc.docs:
        if n["act"] != "client" or not n["ok"]:
            continue
        vid = n["d"]["declaration"]
        if vid not in stand:
            continue
        v = decls[vid]
        if not stand[vid] < n["pos"]:
            continue
        if vid in nxt and not n["pos"] < stand[nxt[vid]]:
            continue
        if n["time"] < v["d"]["from"] or n["time"] > v["d"]["until"]:
            continue
        if n["pos"][0] >= sb or n["d"]["client"] not in s["parties"] or st < n["time"]:
            continue
        # the version in force: a later version takes the place of the one
        # before it where it stood before the seat's block and the note
        # still had a segment under the one before it at that time
        wid = vid
        while wid in nxt:
            x = nxt[wid]
            if not stand[x][0] < sb:
                break
            if p_segment(decls[wid]["d"]["schedule"], stime[x] - n["time"], n["d"].get("until"), stime[x]) is None:
                break
            wid = x
        i = p_segment(decls[wid]["d"]["schedule"], st - n["time"], n["d"].get("until"), st)
        if i is None:
            continue
        hits.append((n["pos"], n, vid, wid, i))
    credited = int(s["standbyCredited"]) + int(s["rulingCredited"])
    addresses, tables = [], []
    if hits:
        _pos, n, vid, wid, i = min(hits, key=lambda h: h[0])
        bps = decls[wid]["d"]["schedule"][i]["bps"]
        cur = wid
        while True:
            d = decls[cur]["d"]
            j = p_segment(d["schedule"], st - n["time"], n["d"].get("until"), st)
            if j is not None:
                if "payout" in d:
                    addresses.append(d["payout"])
                else:
                    rows = [{"payee": d["broker"], "bps": d["schedule"][j]["bps"]}]
                    if "guildPayee" in d["split"]:
                        rows.append({"payee": d["split"]["guildPayee"], "bps": d["split"]["guildBps"]})
                    tables.append(rows)
            if cur not in nxt:
                break
            cur = nxt[cur]
        cover = {"act": "referral", "bps": bps, "declaration": vid, "inForce": wid, "note": n["id"], "segment": i}
        wrong = "broken"
    else:
        if sc.judge:
            return p_answer("out-of-scope")
        before = [x for x in sc.docs if x["act"] == "dues" and x["pos"][0] < sb]
        if not before:
            return p_answer("out-of-scope")
        d = max(before, key=lambda x: x["pos"])
        if not d["ok"] or d["d"]["chainId"] != sc.chain or st < d["d"]["from"] or st > d["d"]["until"]:
            return p_answer("out-of-scope")
        bps = d["d"]["bps"]
        if "payout" in d["d"]:
            addresses.append(d["d"]["payout"])
        else:
            tables.append([{"payee": d["d"]["split"]["payee"], "bps": bps}])
        cover = {"act": "dues", "bps": bps, "declaration": d["id"]}
        wrong = "not-as-declared"

    def out(word, reason=None):
        return p_answer(word, reason, cover, credited, bps)
    if s["payout"] is None:
        return out("undetermined", "PAYOUT_UNREAD")
    if s["payout"] == ZERO:
        return out("pending")
    if s["payout"] in addresses:
        return out("registered-as-declared")
    if tables:
        if sc.splitd["codeHash"] is None:
            return out("undetermined", "SPLIT_UNREAD")
        if sc.splitd["codeHash"] != STD_HASH:
            return out("undetermined", "SPLIT_ABSENT")
        if sc.splitd["terms"] is None:
            return out("undetermined", "SPLIT_UNREAD")
        if sc.splitd["terms"]["fixed"] in tables:
            return out("registered-as-declared")
    if s["accepted"] == 0:
        return out("undetermined", "NOT_ACCEPTED")
    if any(b <= sb for b in s["others"]):
        return out("undetermined", "EARLIER_SEAT")
    return out(wrong)


def V(slug, sc, text, expect, reason=None, **more):
    """Write a verdict case; `expect` is the verdict the scenario was built
    to show."""
    p = predict(sc)
    got = p.get("verdict", p.get("reason"))
    assert got == expect and (reason is None or p.get("reason") == reason), (slug, expect, reason, p)
    for k, v in more.items():
        have = p.get("cover", {}).get(k) if k not in ("credited", "due") else p.get(k)
        assert have == v, (slug, k, v, p)
    return case("verdict", [write("inputs", slug, sc.data())], text, p)


# --------------------------------------------------------------------------
# hand-built scenarios
# --------------------------------------------------------------------------

def gbase(decl_block=20, note_block=30, **kw):
    """A guild, its covenant, one referral declaration, one client note."""
    sc = Sc()
    sc.covenant()
    d = sc.ref(decl_block, **kw)
    n = sc.note(note_block, d)
    return sc, d, n


def jbase(decl_block=20, note_block=30, **kw):
    """A judge, the covenant entry, one referral declaration, one client note."""
    sc = Sc(judge=True)
    sc.amanah()
    d = sc.ref(decl_block, **kw)
    n = sc.note(note_block, d)
    return sc, d, n


def inst(sc, rows, rest=None):
    """Register an instance whose terms carry `rows`."""
    sc.seatd["payout"] = A("instance")
    sc.terms(rows, rest)


def build_track():
    br = A("broker")
    sc, d, n = gbase()
    sc.seat(40)
    inst(sc, [(br, 3000)])
    ok = V("guild_registered", sc, "a pool seat covered by the guild's declaration, registered to an instance of the segment's terms", "registered-as-declared", segment=0, bps=3000)
    V_OK["guild"] = ok
    # the covenant word
    sc, d, n = gbase(); sc.seat(40, word=H32()); sc.track = False
    o = V("track_word_other", sc, "the seat's covenant word is no text of the guild's", "out-of-scope")
    bound("s5.4 the seat's word is the sha256 of the covenant's text", ok, o)
    sc = Sc(); w = sc.covenant(emitter=A("stranger"), model=False); d = sc.ref(20); sc.note(30, d); sc.seat(40, word=w); sc.track = False
    V("track_covenant_stranger", sc, "the covenant was published from an address outside the guild's record", "out-of-scope")
    sc = Sc(); w = sc.covenant(guild=A("stranger"), model=False); d = sc.ref(20); sc.note(30, d); sc.seat(40, word=w); sc.track = False
    V("track_covenant_guild_mismatch", sc, "the covenant's guild is not the address that published it", "out-of-scope")
    sc = Sc(); w = sc.covenant(chain=5, model=False); d = sc.ref(20); sc.note(30, d); sc.seat(40, word=w); sc.track = False
    V("track_covenant_chain", sc, "the covenant is published for another chain", "out-of-scope")
    sc = Sc(); w = sc.covenant(block=39); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("track_covenant_block_before", sc, "the covenant lies in the block before the seat's", "registered-as-declared")
    sc = Sc(); w = sc.covenant(block=40, model=False); d = sc.ref(20); sc.note(30, d); sc.seat(40, word=w); sc.track = False
    o = V("track_covenant_same_block", sc, "the covenant lies in the seat's own block", "out-of-scope")
    bound("s5.4 the covenant lies in a block before the seat's", i, o)
    sc = Sc(); w = sc.covenant(block=41, model=False); d = sc.ref(20); sc.note(30, d); sc.seat(40, word=w); sc.track = False
    V("track_covenant_later", sc, "the covenant was published after the seat was seated", "out-of-scope")
    sc = Sc(); sc.pub(sc.g, 5, None, raw=b'{"kind":"galeed.guildamanah/1","guild":'); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("track_covenant_unreadable", sc, "the only covenant of the guild does not decode", "out-of-scope")
    sc = Sc(); sc.declare(3, A("guild"), A("guild2")); sc.accede(4, A("guild"), A("guild2"), A("guild"))
    w = sc.covenant(block=5, model=False)           # from the first key, after the record moved
    d = sc.gdoc(20, referral(), emitter=A("guild2")); sc.gdoc(30, client(declaration=d, client=A("client")), emitter=A("guild2")); sc.seat(40, word=w); sc.track = False
    V("track_covenant_retired_key", sc, "the covenant was published by a key of the record that had handed it on", "out-of-scope")
    # two covenants with one text: either may name the venue
    sc = Sc(); sc.covenant(block=5, venues=None); sc.covenant(block=6); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("track_two_covenants_one_text", sc, "two covenants carry the text; the later one names the venue", "registered-as-declared")
    # the venue
    sc = Sc(); sc.covenant(venues=None); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    o = V("venue_unnamed", sc, "the covenant names no venue", "out-of-scope")
    bound("s5.5 the covenant names the deployment", ok, o)
    sc = Sc(); sc.covenant(venues=[{"chainId": 1, "contract": sc.contract, "codeHash": H32()}]); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("venue_address_other_code", sc, "a venues element names the address with another code hash", "out-of-scope")
    sc = Sc(); sc.covenant(venues=[{"chainId": 2, "contract": A("anywhere"), "codeHash": sc.code}]); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("venue_code_other_chain", sc, "a venues element names the code hash on another chain", "out-of-scope")
    sc = Sc(); sc.covenant(venues=[{"chainId": 2, "contract": A("a"), "codeHash": sc.code}, {"chainId": 1, "contract": A("b"), "codeHash": sc.code}]); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("venue_second_element", sc, "the second venues element names the deployment", "registered-as-declared")
    for slug, keyf, good in (("quote_code", lambda s: "1:%s" % s.code, True),
                             ("quote_code_token", lambda s: "1:%s:%s" % (s.code, A("usdc")), True),
                             ("quote_address", lambda s: "1:%s" % s.contract, True),
                             ("quote_address_token", lambda s: "1:%s:%s" % (s.contract, A("usdc")), True),
                             ("quote_chain_alone", lambda s: "1", False),
                             ("quote_other_chain", lambda s: "2:%s" % s.code, False),
                             ("quote_chain_prefix", lambda s: "11:%s" % s.code, False),
                             ("quote_leading_zero", lambda s: "01:%s" % s.code, False),
                             ("quote_token_bad", lambda s: "1:%s:usdc" % s.code, False),
                             ("quote_token_upper", lambda s: "1:%s:%s" % (s.code, "0x" + "AB" * 20), False),
                             ("quote_fourth_segment", lambda s: "1:%s:%s:%s" % (s.code, A("usdc"), A("usdc")), False),
                             ("quote_other_code", lambda s: "1:%s" % H32(), False),
                             ("quote_code_upper", lambda s: "1:%s" % ("0x" + s.code[2:].upper()), False),
                             ("quote_trailing_colon", lambda s: "1:%s:" % s.code, False)):
        sc = Sc(); sc.covenant(venues=None, quotes={keyf(sc): "0x"}); d = sc.ref(20); sc.note(30, d); sc.seat(40)
        if good:
            inst(sc, [(br, 3000)])
            V("venue_" + slug, sc, "a quotes key names the deployment: " + slug, "registered-as-declared")
        else:
            sc.track = False
            V("venue_" + slug, sc, "a quotes key that does not name the deployment: " + slug, "out-of-scope")
    sc = Sc(); sc.covenant(venues=None, quotes={"1:%s" % sc.code: 5}); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("venue_quote_value_any", sc, "the value under the key is not read", "registered-as-declared")
    # the record: keys in office
    k0, k1 = A("guild"), A("guild2")
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8); sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0)
    sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k1)
    sc.seat(40); inst(sc, [(br, 3000)])
    V("record_note_by_successor", sc, "the declaration is the first key's, the note the second key's, both in office when they published", "registered-as-declared")
    by_first = MANIFEST[-1]["path"]
    sc.query = k1; sc.track = False
    o = V("record_query_by_successor", sc, "the reader names the guild by its second key, which reads nothing the first key published", "out-of-scope")
    bound("s5.1 the guild is read from the key the reader names, at each publication's own position", by_first, o)
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8); sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0)
    sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k0, model=False); sc.seat(40)
    o = V("record_note_by_retired_key", sc, "the note comes from the first key after the record moved", "out-of-scope")
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8); sc.declare(10, k0, k1)
    sc.gdoc(11, client(declaration=d, client=A("client")), emitter=k0, idx=0); sc.accede(11, k0, k1, k0, idx=1); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("record_note_before_accession", sc, "the note comes from the first key in the accession's block, before it", "registered-as-declared")
    bound("s5.1 the publishing address is the record's key in office at the publication", i, o)
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8); sc.declare(10, k0, k1)
    sc.gdoc(12, client(declaration=d, client=A("client")), emitter=k1, model=False); sc.seat(40)
    V("record_note_by_pending_key", sc, "the note comes from a key the record was only offered to", "out-of-scope")
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
    sc.gdoc(30, client(declaration=d, client=A("client")), emitter=A("stranger"), model=False); sc.seat(40)
    V("record_note_by_stranger", sc, "a stranger publishes a note naming the guild's declaration", "out-of-scope")
    sc = Sc(); sc.covenant(block=5)
    dd = dict(referral(), kind=KIND, guild=sc.g, issued=T0)
    sc.pub(A("stranger"), 7, dd)                    # the same bytes, published first by a stranger
    d = sc.gdoc(20, dd); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("record_same_bytes_stranger_first", sc, "a stranger publishes the declaration's bytes first; the guild's own publication places it", "registered-as-declared")
    # the same bytes twice from the guild: the earliest position counts
    sc = Sc(); sc.covenant(block=5)
    dd = dict(referral(), kind=KIND, guild=sc.g, issued=T0)
    d = sc.gdoc(20, dd); sc.gdoc(35, dd); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("record_same_bytes_twice", sc, "the declaration is published again after the note; its place is the first", "registered-as-declared")
    sc = Sc(); sc.covenant(block=5)
    nn = dict(client(declaration=kec(jbytes(dd)), client=A("client")), kind=KIND, guild=sc.g, issued=T0)
    d = sc.gdoc(20, dd); sc.gdoc(30, nn); sc.gdoc(45, nn); sc.seat(40); inst(sc, [(br, 3000)])
    V("record_note_twice", sc, "the note is published again after the seat; its place is the first", "registered-as-declared")


def build_cover():
    br = A("broker")
    # the client is a party
    sc, d, n = gbase(); sc.seat(40, parties=[A("client"), A("buyer")]); inst(sc, [(br, 3000)])
    i = V("party_first", sc, "the client is the first party", "registered-as-declared")
    sc, d, n = gbase(); sc.seat(40, parties=[A("seller"), A("buyer")])
    o = V("party_none", sc, "no party is the client", "out-of-scope")
    bound("s7.1 a party of the seat is the note's client", i, o)
    sc, d, n = gbase(); sc.seat(40, parties=[])
    V("party_empty", sc, "the seat reports no party", "out-of-scope")
    # note before the seat
    sc, d, n = gbase(note_block=39); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("note_block_before", sc, "the note lies in the block before the seat's", "registered-as-declared")
    sc, d, n = gbase(note_block=40); sc.seat(40)
    o = V("note_same_block", sc, "the note lies in the seat's own block", "out-of-scope")
    bound("s7.1 the note lies in a block before the seat's", i, o)
    sc, d, n = gbase(note_block=41); sc.seat(40)
    V("note_after_seat", sc, "the note was placed after the seat was seated", "out-of-scope")
    # the note's time in the declaration's period
    for slug, frm, unt, good in (("at_from", 0, 400 * DAY, True), ("before_from", 1, 400 * DAY, False),
                                 ("at_until", -DAY, 0, True), ("after_until", -DAY, -1, False)):
        sc = Sc(); sc.covenant(); t = ts_of(30)
        d = sc.ref(20, **{"from": t + frm, "until": t + unt}); sc.note(30, d); sc.seat(40)
        if good:
            inst(sc, [(br, 3000)])
            p = V("period_note_" + slug, sc, "the note's time against the declaration's period: " + slug, "registered-as-declared")
        else:
            p = V("period_note_" + slug, sc, "the note's time against the declaration's period: " + slug, "out-of-scope")
        if slug == "at_from": a1 = p
        if slug == "before_from": bound("s6.3 the note's time is at or after from", a1, p)
        if slug == "at_until": a2 = p
        if slug == "after_until": bound("s6.3 the note's time is at or before until", a2, p)
    # the declaration's chain
    sc = Sc(); sc.covenant(); d = sc.ref(20, chainId=2); sc.note(30, d); sc.seat(40)
    o = V("declaration_other_chain", sc, "the declaration governs another chain", "out-of-scope")
    bound("s6.1 the declaration's chainId is the chain", V_OK["guild"], o)
    # the note names something else
    sc = Sc(); sc.covenant(); d = sc.ref(20); sc.note(30, H32()); sc.seat(40)
    V("note_names_nothing", sc, "the note names no declaration of the guild", "out-of-scope")
    sc = Sc(); sc.covenant(); d = sc.ref(20); dn = sc.gdoc(25, dues(sc.g)); sc.note(30, dn); sc.seat(40, payout=A("x")); sc.terms([])
    V("note_names_dues", sc, "the note names a dues declaration; the dues declaration covers the seat", "not-as-declared")
    # the note stands after its declaration
    sc = Sc(); sc.covenant()
    dd = dict(referral(), kind=KIND, guild=sc.g, issued=T0)
    sc.note(20, kec(jbytes(dd))); sc.gdoc(30, dd); sc.seat(40)
    o = V("note_before_declaration", sc, "the note was placed before the declaration it names", "out-of-scope")
    sc = Sc(); sc.covenant(); d = sc.gdoc(20, dd, idx=0); sc.gdoc(20, client(declaration=d, client=A("client")), idx=1); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("note_right_after_declaration", sc, "the note follows its declaration in one block", "registered-as-declared")
    bound("s6.3 a note stands after the declaration it names", i, o)
    # unread documents cover nothing
    sc = Sc(); sc.covenant(); d = sc.ref(20); sc.gdoc(30, client(declaration=d, client=ZERO), model=False); sc.seat(40)
    V("note_unread", sc, "the note does not read", "out-of-scope")
    sc = Sc(); sc.covenant(); d = sc.gdoc(20, referral(schedule=[]), model=False); sc.note(30, d); sc.seat(40)
    V("declaration_unread", sc, "the declaration does not read", "out-of-scope")
    # the earliest note counts
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
    sc.note(31, d2); sc.note(30, d1); sc.seat(40); inst(sc, [(br, 3000)])
    V("two_notes_earliest", sc, "two notes cover the seat; the earlier one decides", "registered-as-declared", declaration=d1, bps=3000)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
    sc.note(30, d2); sc.note(31, d1); sc.seat(40); inst(sc, [(br, 3000)])
    V("two_notes_earliest_other", sc, "two notes cover the seat; the earlier one decides, registered to the later one's terms", "broken", declaration=d2, bps=500)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
    sc.gdoc(30, client(declaration=d2, client=A("client")), idx=1); sc.gdoc(30, client(declaration=d1, client=A("client")), idx=0); sc.seat(40); inst(sc, [(br, 500)])
    V("two_notes_one_block", sc, "two notes in one block: the lower log index decides", "broken", declaration=d1)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20, schedule=sched((3000, 1))); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
    sc.note(30, d1); sc.note(31, d2); sc.seat(40, ts=ts_of(30) + 2 * DAY); inst(sc, [(br, 500)])
    V("two_notes_first_expired", sc, "the earlier note's schedule has run out; the later note covers", "registered-as-declared", declaration=d2)


V_OK = {}


def build_schedule(judge=False):
    """Section 7.2 and the answer's numbers do not turn on the carrier: built
    for a guild and, with `judge`, for a judge's ledger."""
    br = A("broker")
    tn = ts_of(30)
    P = "judge_" if judge else ""
    SFX = ", under a judge" if judge else ""
    base = jbase if judge else gbase

    def at(e, slug, note, expect, rows=None, until=DROP, schedule=None, **more):
        sc = Sc(judge=judge)
        if judge:
            sc.amanah()
        else:
            sc.covenant()
        d = sc.ref(20, **({"schedule": schedule} if schedule else {})); sc.note(30, d, until=until)
        sc.seat(40, ts=tn + e)
        if rows:
            inst(sc, rows)
        return V(P + "segment_" + slug, sc, note, expect, **more)
    zero = at(0, "zero", "the seat is seated at the note's own second", "registered-as-declared", [(br, 3000)], segment=0)
    i = at(180 * DAY - 1, "first_last_second", "the last second of the first segment", "registered-as-declared", [(br, 3000)], segment=0, bps=3000)
    o = at(180 * DAY, "second_first_second", "the first second of the second segment", "registered-as-declared", [(br, 2000)], segment=1, bps=2000)
    bound("s7.2 a segment holds its start and not its end" + SFX, i, o)
    at(180 * DAY, "second_wrong_terms", "a seat of the second segment registered to the first segment's terms", "broken", [(br, 3000)], segment=1)
    at(360 * DAY - 1, "second_last_second", "the last second of the second segment", "registered-as-declared", [(br, 2000)], segment=1)
    at(360 * DAY, "third", "the last segment has no days", "registered-as-declared", [(br, 1000)], segment=2, bps=1000)
    at(36000 * DAY, "third_far", "a seat a century on reads the last segment", "registered-as-declared", [(br, 1000)], segment=2)
    lim = sched((3000, 10), (2000, 10))
    i = at(20 * DAY - 1, "limited_last_second", "the last second of a schedule whose segments all carry days", "registered-as-declared", [(br, 2000)], schedule=lim, segment=1)
    o = at(20 * DAY, "limited_over", "the schedule has run out", "out-of-scope", schedule=lim)
    bound("s7.2 past the last segment's end the note covers no longer" + SFX, i, o)
    i = at(20 * DAY, "limited_over_until", "the schedule has run out and the note's until has not", "registered-as-declared", [(br, 2000)], schedule=lim, until=tn + 20 * DAY, segment=1, bps=2000)
    o = at(20 * DAY, "limited_over_until_passed", "the schedule has run out and the note's until lies one second back", "out-of-scope", schedule=lim, until=tn + 20 * DAY - 1)
    bound("s7.2 until holds the seat's own second" + SFX, i, o)
    at(30 * DAY, "limited_far_until", "long past the schedule, inside the note's until", "registered-as-declared", [(br, 2000)], schedule=lim, until=tn + 400 * DAY, segment=1)
    at(5 * DAY, "until_does_not_shorten", "an until that ends before the schedule shortens nothing", "registered-as-declared", [(br, 3000)], schedule=lim, until=tn + DAY, segment=0)
    at(15 * DAY, "until_does_not_shorten_2", "an until in the past leaves the second segment in force", "registered-as-declared", [(br, 2000)], schedule=lim, until=5, segment=1)
    at(400 * DAY, "until_and_permanent", "an until beside a schedule with no end changes nothing", "registered-as-declared", [(br, 1000)], until=5, segment=2)
    eight = sched(*[(8000 - 1000 * k, 1) for k in range(8)])
    at(7 * DAY, "eighth", "the eighth segment", "registered-as-declared", [(br, 1000)], schedule=eight, segment=7)
    at(8 * DAY, "eighth_over", "past the eighth segment", "out-of-scope", schedule=eight)
    # the seat's time before the note's
    sc, d, n = base(); sc.seat(40, ts=tn - 1)
    o = V(P + "segment_seat_time_before_note", sc, "the seat's block time is earlier than the note's", "out-of-scope")
    bound("s7.1 the seat's time is not earlier than the note's" + SFX, zero, o)
    # the two numbers
    sc, d, n = base(); sc.seat(40, credited=("1000001", "333")); inst(sc, [(br, 3000)])
    V(P + "numbers", sc, "the credited sum and the part due at the segment's bps, rounded down", "registered-as-declared", credited="1000334", due="300100")
    sc, d, n = base(); sc.seat(40, credited=(str(MAXU), str(MAXU))); inst(sc, [(br, 3000)])
    V(P + "numbers_largest", sc, "both credited fields at the largest uint256", "registered-as-declared", credited=str(2 * MAXU), due=str(2 * MAXU * 3000 // 10000))
    sc, d, n = base(); sc.seat(40, credited=("3", "0")); inst(sc, [(br, 3000)])
    V(P + "numbers_round_down", sc, "three units at 3000 basis points leave nothing due", "registered-as-declared", credited="3", due="0")


def build_replace():
    br, b2 = A("broker"), A("broker2")
    low = sched((1000, None))

    def start():
        sc = Sc(); sc.covenant(); d1 = sc.ref(20)
        return sc, d1
    # one replacement, with consent
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2); sc.note(30, d1); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_note_after", sc, "a note placed after its version was replaced does not count", "out-of-scope")
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2); sc.note(30, d2); sc.seat(40); inst(sc, [(br, 1000)])
    ok = V("replace_note_under_new", sc, "a note under the replacing version reads its schedule", "registered-as-declared", declaration=d2, inForce=d2, bps=1000)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    with_c = V("replace_in_force_new", sc, "the note stays under the line; the seat reads the version in force when it was seated", "registered-as-declared", declaration=d1, inForce=d2, bps=1000)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_old_terms_broken", sc, "registered to the terms of a version no longer in force", "broken", inForce=d2)
    # the seat between the new declaration and its consent
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(45, d1, d2); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_seat_before_consent", sc, "the consent came after the seat: the first version is in force", "registered-as-declared", inForce=d1, bps=3000)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(45, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_later_version_also", sc, "a later version's terms count as well, at the same elapsed time", "registered-as-declared", inForce=d1, bps=3000)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(39, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    i = V("replace_consent_block_before", sc, "the consent lies in the block before the seat's", "registered-as-declared", inForce=d2)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(40, d1, d2); sc.seat(40); inst(sc, [(br, 3000)])
    o = V("replace_consent_same_block", sc, "the consent lies in the seat's own block: the first version is in force", "registered-as-declared", inForce=d1)
    bound("s6.4 the version in force stood in a block before the seat's", i, o)
    # consent before the new declaration
    sc, d1 = start(); sc.note(22, d1)
    dd = dict(referral(replaces=d1, schedule=low), kind=KIND, guild=sc.g, issued=T0)
    sc.consent(23, d1, kec(jbytes(dd))); d2 = sc.gdoc(24, dd); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_consent_first", sc, "the consent was published before the declaration it names", "registered-as-declared", inForce=d2)
    # a note between the new declaration and the consent stays under the old version
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.note(26, d1); sc.consent(28, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    i = V("replace_note_before_consent", sc, "a note under the first version placed before the consent counts", "registered-as-declared", declaration=d1, inForce=d2)
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(28, d1, d2); sc.note(29, d1); sc.seat(40)
    o = V("replace_note_after_consent", sc, "a note under the first version placed after the consent does not count", "out-of-scope")
    bound("s6.3 a note stands before its version is replaced", i, o)
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.note(26, d2); sc.consent(28, d1, d2); sc.seat(40)
    o = V("replace_note_under_new_before_consent", sc, "a note under the new version placed before the consent does not count", "out-of-scope")
    bound("s6.3 a note stands after the version it names came to stand", ok, o)
    # no consent
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.seat(40); inst(sc, [(br, 1000)])
    o = V("replace_no_consent", sc, "no consent: the first version stays in force, and the new terms are a breach", "broken", inForce=d1, bps=3000)
    bound("s6.2 a replacement carries the broker's consent", with_c, o)
    sc, d1 = start(); d2 = sc.ref(24, replaces=d1, schedule=low); sc.note(30, d2); sc.seat(40)
    V("replace_no_consent_note", sc, "a note under a declaration that replaced nothing does not count", "out-of-scope")
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2, emitter=A("stranger"), model=False); sc.consent(26, d1, d2, emitter=sc.g, model=False); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_consent_wrong_address", sc, "consents from a stranger and from the guild itself are no consent", "broken", inForce=d1)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, H32()); sc.consent(26, H32(), d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_consent_names_other", sc, "consents naming another new declaration, or another replaced one", "broken", inForce=d1)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low)
    sc.pub(br, 25, dict(consent(replaces=d1, by=d2), by="0x12")); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_consent_unread", sc, "a consent document that does not read", "broken", inForce=d1)
    # two consents: the earliest
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(45, d1, d2); sc.consent(30, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_two_consents", sc, "two consents: the earlier one places the replacement", "registered-as-declared", inForce=d2)
    # two candidates
    sc, d1 = start(); sc.note(22, d1)
    da = sc.ref(24, replaces=d1, schedule=low); db = sc.ref(25, replaces=d1, schedule=sched((500, None)))
    sc.consent(30, d1, da); sc.consent(27, d1, db); sc.seat(40); inst(sc, [(br, 500)])
    V("replace_two_candidates", sc, "two declarations replace one: the one whose replacement stood first wins", "registered-as-declared", inForce=db)
    sc, d1 = start(); sc.note(22, d1)
    da = sc.ref(24, replaces=d1, schedule=low); db = sc.ref(25, replaces=d1, schedule=sched((500, None)))
    sc.consent(30, d1, da); sc.consent(27, d1, db); sc.seat(40); inst(sc, [(br, 1000)])
    V("replace_loser_terms", sc, "the losing declaration's terms are no destination", "broken", inForce=db)
    sc, d1 = start()
    da = sc.ref(24, replaces=d1, schedule=low); db = sc.ref(25, replaces=d1, schedule=sched((500, None)))
    sc.consent(30, d1, da); sc.consent(27, d1, db); sc.note(32, da); sc.seat(40)
    V("replace_note_under_loser", sc, "a note under the losing declaration does not count", "out-of-scope")
    # replaced twice
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2)
    d3 = sc.ref(27, replaces=d2, schedule=sched((700, None)), broker=b2); sc.consent(28, d2, d3)
    sc.seat(40); inst(sc, [(b2, 700)])
    V("replace_twice", sc, "replaced twice; the third version, which names another broker, is in force", "registered-as-declared", inForce=d3, bps=700)
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2)
    d3 = sc.ref(27, replaces=d2, schedule=sched((700, None)), broker=b2); sc.consent(28, d2, d3, emitter=b2, model=False)
    sc.seat(40); inst(sc, [(b2, 700)])
    V("replace_consent_of_new_broker", sc, "the consent to a replacement is the replaced version's broker's, never the new one's", "broken", inForce=d2)
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2)
    d3 = sc.ref(27, replaces=d2, split=DROP, payout=A("vault"), schedule=sched((700, None))); sc.consent(45, d2, d3)
    sc.seat(40, payout=A("vault"))
    V("replace_later_payout_version", sc, "a later version that came to stand after the seat names an address; registering to it counts", "registered-as-declared", inForce=d2)
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=sched((700, 1))); sc.consent(45, d1, d2)
    sc.seat(40, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 700)])
    V("replace_later_version_run_out", sc, "a later version whose schedule has run out for this seat gives it no destination", "broken", inForce=d1)
    # a replacement of a version that did not yet stand
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low)
    d3 = sc.ref(26, replaces=d2, schedule=sched((700, None))); sc.consent(27, d2, d3)
    sc.consent(30, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    o = V("replace_of_version_not_standing", sc, "the third declaration was placed before the second came to stand: it replaces nothing", "registered-as-declared", inForce=d2)
    sc, d1 = start(); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(25, d1, d2)
    d3 = sc.ref(26, replaces=d2, schedule=sched((700, None))); sc.consent(27, d2, d3)
    sc.seat(40); inst(sc, [(br, 700)])
    i = V("replace_of_version_standing", sc, "the third declaration was placed after the second came to stand", "registered-as-declared", inForce=d3)
    bound("s6.2 the replaced version stood before the new declaration was placed", i, o)
    # replaces something that is no version
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=H32(), schedule=low); sc.consent(25, d1, d2); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_names_nothing", sc, "a declaration that names no declaration of the guild replaces nothing", "registered-as-declared", inForce=d1)
    sc = Sc(); sc.covenant()
    dd1 = dict(referral(), kind=KIND, guild=sc.g, issued=T0)
    d2 = sc.ref(15, replaces=kec(jbytes(dd1)), schedule=low); d1 = sc.gdoc(20, dd1)
    sc.consent(25, d1, d2); sc.note(30, d1); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_placed_before_target", sc, "the declaration that names another was placed before it: it replaces nothing", "registered-as-declared", inForce=d1)
    sc, d1 = start(); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low, chainId=2); sc.consent(25, d1, d2); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_other_chain", sc, "the new declaration governs another chain: on this chain it replaces nothing", "registered-as-declared", inForce=d1)
    sc, d1 = start(); du = sc.gdoc(21, dues(sc.g)); sc.note(22, d1); d2 = sc.ref(24, replaces=du, schedule=low); sc.consent(25, du, d2); sc.seat(40); inst(sc, [(br, 3000)])
    V("replace_names_dues", sc, "a declaration that names a dues declaration replaces nothing", "registered-as-declared", inForce=d1)


def build_dues():
    tr = A("treasury")

    def start():
        sc = Sc(); sc.covenant()
        return sc
    sc = start(); d = sc.gdoc(20, dues(sc.g)); sc.seat(40); inst(sc, [(tr, 1000)])
    ok = V("dues_registered", sc, "a pool seat covered by the guild's dues declaration, registered to an instance of its terms", "registered-as-declared", act="dues", bps=1000)
    V_OK["dues"] = ok
    sc = start(); d = sc.gdoc(20, dues(sc.g)); sc.seat(40, credited=("999", "1"))
    V("dues_pending", sc, "covered by dues, no payout registered", "pending", credited="1000", due="100")
    sc = start(); d = sc.gdoc(20, dues(sc.g)); sc.seat(40); inst(sc, [(tr, 999)])
    V("dues_not_as_declared", sc, "covered by dues, registered to other terms", "not-as-declared")
    sc = start(); d = sc.gdoc(20, dues(sc.g, split=DROP, payout=A("vault"))); sc.seat(40, payout=A("vault"))
    V("dues_payout_registered", sc, "dues to an address, registered to it", "registered-as-declared")
    sc = start(); d = sc.gdoc(20, dues(sc.g, split=DROP, payout=A("vault"))); sc.seat(40, payout=A("wallet"))
    V("dues_payout_other", sc, "dues to an address, registered elsewhere", "not-as-declared")
    # the last one before the seat
    sc = start(); sc.gdoc(20, dues(sc.g)); d2 = sc.gdoc(25, dues(sc.g, bps=500)); sc.seat(40); inst(sc, [(tr, 500)])
    V("dues_later_wins", sc, "two dues declarations before the seat: the later one", "registered-as-declared", bps=500, declaration=d2)
    sc = start(); d1 = sc.gdoc(20, dues(sc.g)); sc.gdoc(45, dues(sc.g, bps=500)); sc.seat(40); inst(sc, [(tr, 1000)])
    V("dues_after_seat_ignored", sc, "a dues declaration placed after the seat changes nothing", "registered-as-declared", bps=1000, declaration=d1)
    sc = start(); d1 = sc.gdoc(20, dues(sc.g)); sc.gdoc(39, dues(sc.g, bps=500)); sc.seat(40); inst(sc, [(tr, 500)])
    i = V("dues_block_before", sc, "the later dues declaration lies in the block before the seat's", "registered-as-declared", bps=500)
    sc = start(); d1 = sc.gdoc(20, dues(sc.g)); sc.gdoc(40, dues(sc.g, bps=500)); sc.seat(40); inst(sc, [(tr, 1000)])
    o = V("dues_same_block", sc, "the later dues declaration lies in the seat's own block", "registered-as-declared", bps=1000)
    bound("s7.3 the dues declaration lies in a block before the seat's", i, o)
    sc = start(); sc.gdoc(20, dues(sc.g), idx=1); d0 = sc.gdoc(20, dues(sc.g, bps=500), idx=0); sc.seat(40); inst(sc, [(tr, 1000)])
    V("dues_one_block_order", sc, "two dues declarations in one block: the higher log index is the later", "registered-as-declared", bps=1000)
    # the current one alone is read
    sc = start(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dues(sc.g, bps=0), ok=False); sc.seat(40); inst(sc, [(tr, 1000)])
    o = V("dues_current_unread", sc, "the last dues declaration does not read; the earlier one is not fallen back on", "out-of-scope")
    bound("s7.3 the last dues declaration reads", ok, o)
    sc = start(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dues(A("stranger")), emitter=sc.g, ok=False); sc.seat(40)
    V("dues_current_guild_mismatch", sc, "the last dues declaration names another guild: it does not read and still stands in the place", "out-of-scope")
    sc = start(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dict(dues(sc.g), kind="galeed.payout/2"), model=False); sc.seat(40); inst(sc, [(tr, 1000)])
    V("dues_other_kind_not_in_place", sc, "a document of another kind is no dues declaration and takes no place", "registered-as-declared")
    sc = start(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dues(sc.g, chainId=2, bps=500)); sc.seat(40); inst(sc, [(tr, 1000)])
    o = V("dues_current_other_chain", sc, "the last dues declaration governs another chain", "out-of-scope")
    bound("s7.3 the last dues declaration's chainId is the chain", ok, o)
    # the period holds the seat's time
    for slug, frm, unt, good in (("at_from", 0, 5, True), ("before_from", 1, 5, False), ("at_until", -5, 0, True), ("after_until", -5, -1, False)):
        sc = start(); t = ts_of(40); sc.gdoc(20, dues(sc.g, **{"from": t + frm, "until": t + unt})); sc.seat(40)
        p = V("dues_period_" + slug, sc, "the seat's time against the dues period: " + slug, "pending" if good else "out-of-scope")
        if slug == "at_from": a1 = p
        if slug == "before_from": bound("s7.3 the seat's time is at or after from", a1, p)
        if slug == "at_until": a2 = p
        if slug == "after_until": bound("s7.3 the seat's time is at or before until", a2, p)
    sc = start(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dues(sc.g, **{"from": 1, "until": 2})); sc.seat(40)
    V("dues_stopped", sc, "a dues declaration whose period has ended stops the dues", "out-of-scope")
    # referral before dues
    sc = start(); sc.gdoc(18, dues(sc.g)); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(tr, 1000)])
    V("dues_and_referral", sc, "a referral declaration covers the seat: the dues declaration is not read", "broken", act="referral")
    sc = start(); sc.gdoc(18, dues(sc.g)); d = sc.ref(20); sc.note(30, d); sc.seat(40, parties=[A("seller")]); inst(sc, [(tr, 1000)])
    V("dues_when_referral_misses", sc, "the referral declaration misses the seat: the dues declaration covers it", "registered-as-declared", act="dues")
    sc = start(); sc.gdoc(18, dues(sc.g)); d = sc.ref(20, split={"guildPayee": tr, "guildBps": 1000}); sc.note(30, d); sc.seat(40); inst(sc, [(A("broker"), 3000), (tr, 1000)])
    V("referral_with_guild_share", sc, "the guild's own share stands in the referral declaration's table", "registered-as-declared", act="referral")


def build_verdict():
    br, tr = A("broker"), A("treasury")
    # the fixed table, row for row
    def tbl(slug, note, rows, expect, **kw):
        sc = Sc(); sc.covenant(); d = sc.ref(20, split={"guildPayee": tr, "guildBps": 1000}); sc.note(30, d); sc.seat(40)
        inst(sc, rows, **kw)
        return V("table_" + slug, sc, note, expect)
    i = tbl("exact", "the table row for row", [(br, 3000), (tr, 1000)], "registered-as-declared")
    o = tbl("order", "the two rows in the other order", [(tr, 1000), (br, 3000)], "broken")
    bound("s9.2 the instance's fixed table equals the declared one row for row", i, o)
    tbl("extra_row", "a third row", [(br, 3000), (tr, 1000), (A("x"), 1)], "broken")
    tbl("missing_row", "the guild's row missing", [(br, 3000)], "broken")
    tbl("bps_other", "the broker's bps one lower", [(br, 2999), (tr, 1000)], "broken")
    tbl("payee_other", "another payee at the broker's bps", [(A("x"), 3000), (tr, 1000)], "broken")
    tbl("rest_any", "the rest payee is the judge's to choose", [(br, 3000), (tr, 1000)], "registered-as-declared", rest=A("anyone"))
    tbl("empty", "the standard answers no terms for the registered address", [], "broken")
    # the order of the readings
    sc, d, n = gbase(); sc.seat(40, payout=None)
    V("payout_unread", sc, "the registered payout could not be read", "undetermined", "PAYOUT_UNREAD")
    sc, d, n = gbase(); sc.seat(40); sc.splitd = {"codeHash": None, "terms": None}
    V("pending_split_unread", sc, "no payout registered: pending, whatever the split's readings", "pending")
    sc, d, n = gbase(); sc.seat(40, payout=A("instance")); sc.splitd = {"codeHash": None, "terms": None}
    V("split_code_unread", sc, "the standard's code could not be read", "undetermined", "SPLIT_UNREAD")
    sc, d, n = gbase(); sc.seat(40); inst(sc, [(br, 3000)]); sc.splitd["codeHash"] = EMPTY_HASH
    o = V("split_absent", sc, "the standard's address carries no code on this chain", "undetermined", "SPLIT_ABSENT")
    bound("s9.2 the code at the standard's address is the standard's", V_OK["guild"], o)
    sc, d, n = gbase(); sc.seat(40); inst(sc, [(br, 3000)]); sc.splitd["codeHash"] = H32()
    V("split_other_code", sc, "the standard's address carries other code", "undetermined", "SPLIT_ABSENT")
    sc, d, n = gbase(); sc.seat(40, payout=A("instance"))
    V("split_terms_unread", sc, "the standard's answer for the registered address could not be read", "undetermined", "SPLIT_UNREAD")
    sc, d, n = gbase(split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.seat(40, payout=A("vault")); sc.splitd = {"codeHash": None, "terms": None}
    V("address_needs_no_split", sc, "a declaration to an address is decided without the split", "registered-as-declared")
    sc, d, n = gbase(split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.seat(40, payout=A("wallet")); sc.splitd = {"codeHash": None, "terms": None}
    V("address_other", sc, "a declaration to an address, registered elsewhere", "broken")
    sc, d, n = gbase(split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.seat(40)
    V("address_pending", sc, "a declaration to an address, nothing registered", "pending")
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet")); sc.terms([])
    V("broken_wallet", sc, "a covered seat registered to the judge's own wallet", "broken")
    # another seat of the judge on the deployment
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), others=[41]); sc.terms([])
    i = V("other_seat_later", sc, "another seat of the judge on the deployment was seated later", "broken")
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), others=[40]); sc.terms([])
    o = V("other_seat_same_block", sc, "another seat of the judge on the deployment was seated in the same block", "undetermined", "EARLIER_SEAT")
    bound("s10.1 no other seat of the judge on the deployment was seated at or before the seat's block", i, o)
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), others=[90, 12, 55]); sc.terms([])
    V("other_seat_earlier", sc, "one of the judge's other seats on the deployment is earlier", "undetermined", "EARLIER_SEAT")
    sc, d, n = gbase(); sc.seat(40, others=[12]); inst(sc, [(br, 3000)])
    V("other_seat_earlier_registered", sc, "an earlier seat changes nothing where the registration is as declared", "registered-as-declared")
    sc, d, n = gbase(); sc.seat(40, others=[12])
    V("other_seat_earlier_pending", sc, "an earlier seat changes nothing where nothing is registered", "pending")
    sc = Sc(); sc.covenant(); sc.gdoc(20, dues(sc.g)); sc.seat(40, payout=A("wallet"), others=[3]); sc.terms([])
    V("other_seat_earlier_dues", sc, "under dues as well an earlier seat leaves a mismatch undetermined", "undetermined", "EARLIER_SEAT")
    # the uncovered seat reads nothing further
    sc = Sc(); sc.covenant(); sc.seat(40, payout=None); sc.splitd = {"codeHash": None, "terms": None}
    V("uncovered_reads_nothing", sc, "an uncovered seat is out of scope whatever could not be read", "out-of-scope")


def build_judge():
    br = A("broker")
    sc, d, n = jbase(); sc.seat(40); inst(sc, [(br, 3000)])
    ok = V("judge_registered", sc, "a named seat covered by the judge's own declaration", "registered-as-declared", declaration=d, note=n)
    V_OK["judge"] = ok
    sc, d, n = jbase(); sc.seat(40, payout=A("wallet")); sc.terms([])
    V("judge_broken", sc, "a named seat registered to the judge's own wallet", "broken")
    sc, d, n = jbase(); sc.seat(40)
    V("judge_pending", sc, "a named seat, nothing registered", "pending")
    # the track
    sc, d, n = jbase(); sc.seat(40, judge=A("stranger")); sc.track = False
    o = V("judge_seat_other_key", sc, "the seated address is no key of the ledger", "out-of-scope")
    bound("s5.4 the seated address is a key of the ledger's lineage", ok, o)
    sc, d, n = jbase(); sc.seat(40, word=H32()); sc.track = False
    V("judge_word_none", sc, "the seat's word names no entry of the ledger", "out-of-scope")
    sc, d, n = jbase(); sc.seat(40, word=d); sc.track = False
    V("judge_word_not_amanah", sc, "the seat's word names an entry of the ledger that is no covenant entry", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(venues=None); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("judge_venue_unnamed", sc, "the covenant entry names no venue", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(venues=None, quotes={"1:%s:%s" % (sc.code, A("usdc")): "0x00"}); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_venue_by_quote", sc, "the covenant entry names the venue's code in a quotes key", "registered-as-declared")
    # the succession: a later key of the lineage is the seated address
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); n = sc.note(30, d)
    sc.entry("succession", {"to": kaddr("judge2"), "kind": "keyrotation", "effective": T0, "statement_md": "a new key"}, block=32); sc.senders.append(kaddr("judge2"))
    sc.seat(40, judge=kaddr("judge2")); inst(sc, [(br, 3000)])
    V("judge_successor_seated", sc, "the seated address is the key the ledger's succession names", "registered-as-declared")
    # entries of the ledger that are no document
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); sc.jdoc(30, client(declaration=d, client=ZERO), model=False); sc.seat(40)
    V("judge_note_unread", sc, "the note entry does not read", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(); sc.jdoc(20, referral(split={"guildPayee": A("treasury"), "guildBps": 1000}), model=False)
    sc.note(30, sc.prev); sc.seat(40)
    V("judge_declaration_guild_share", sc, "a judge's declaration carrying a guild's share does not read", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(); sc.jdoc(20, {"act": "dues", "chainId": 1, "bps": 1000, "from": T0, "until": T0 + 400 * DAY, "split": {"payee": A("treasury")}}, model=False); sc.seat(40)
    V("judge_dues", sc, "a dues declaration in a judge's ledger covers nothing", "out-of-scope")
    # the chain a document is placed on
    sc = Sc(judge=True); sc.amanah(); d = sc.jdoc(20, referral(), chain=2, model=False); sc.note(30, d); sc.seat(40)
    o = V("judge_declaration_other_chain_anchor", sc, "the declaration is carried on another chain alone: on this chain it is no document", "out-of-scope")
    bound("s5.2 a counted record carries the entry on the chain", ok, o)
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); e, eid, seq = sc.entry(KIND, client(declaration=d, client=A("client")), block=30, chain=2); sc.seat(40)
    V("judge_note_other_chain_anchor", sc, "the note is carried on another chain alone", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); e, eid, seq = sc.entry(KIND, client(declaration=d, client=A("client")), block=30, chain=2)
    sc.anchor(e, 33); sc.docs.append({"id": eid, "pos": (33, seq, eid), "time": ts_of(33), "act": "client", "ok": True, "d": client(declaration=d, client=A("client"))})
    sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_note_two_chains", sc, "the note is carried on two chains; its place is its record on this one", "registered-as-declared")
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); e, eid, seq = sc.entry(KIND, client(declaration=d, client=A("client")), block=45)
    sc.anchor(e, 30); sc.docs.append({"id": eid, "pos": (30, seq, eid), "time": ts_of(30), "act": "client", "ok": True, "d": client(declaration=d, client=A("client"))})
    sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_note_two_records", sc, "the note is carried twice on this chain; its place is the earlier record", "registered-as-declared")
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); sc.jdoc(30, client(declaration=d, client=A("client")), verdict="UNPROVEN", model=False); sc.seat(40)
    V("judge_note_unproven", sc, "the note's only record is unproven: the entry is no entry of the ledger", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); sc.senders.append(kaddr("stranger")); sc.jdoc(30, client(declaration=d, client=A("client")), k="stranger", model=False); sc.seat(40)
    V("judge_note_stranger", sc, "a stranger's entry, anchored by the stranger, is outside the ledger", "out-of-scope")
    # places within one block go by seq
    sc = Sc(judge=True); sc.amanah(); d = sc.ref(20); n = sc.note(20, d); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_note_same_block_later_seq", sc, "the note shares its declaration's block and carries the later seq", "registered-as-declared")
    # a note at an earlier block than its declaration, by position (block first)
    sc2 = Sc(judge=True); sc2.amanah()
    e, d2, seq = sc2.entry(KIND, referral())
    n2 = sc2.jdoc(20, client(declaration=d2, client=A("client")))
    sc2.anchor(e, 21); sc2.docs.append({"id": d2, "pos": (21, seq, d2), "time": ts_of(21), "act": "referral", "ok": True, "d": referral()})
    sc2.seat(40)
    o = V("judge_note_block_before_declaration", sc2, "the note's record lies in a block before the declaration's", "out-of-scope")
    bound("s5.2 a judge's documents are placed by block, then seq", i, o)
    # replacement in a ledger: the consent is the broker's publication on the registry
    low = sched((1000, None))
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(26, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("judge_replace", sc, "a judge's declaration replaced with the broker's consent", "registered-as-declared", inForce=d2)
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.seat(40); inst(sc, [(br, 1000)])
    V("judge_replace_no_consent", sc, "a judge's replacement without consent", "broken", inForce=d1)
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(26, d1, d2); n = sc.note(26, d1); sc.seat(40)
    o = V("judge_note_at_consent_block_later_seq", sc, "the note shares the consent's block and follows the new declaration in seq: it comes after the replacement", "out-of-scope")
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20)
    e, nid, seq = sc.entry(KIND, client(declaration=d1, client=A("client")))
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(26, d1, d2)
    sc.anchor(e, 26); sc.docs.append({"id": nid, "pos": (26, seq, nid), "time": ts_of(26), "act": "client", "ok": True, "d": client(declaration=d1, client=A("client"))})
    sc.seat(40); inst(sc, [(br, 1000)])
    i = V("judge_note_at_consent_block_earlier_seq", sc, "the note shares the consent's block and precedes the new declaration in seq: it comes before the replacement", "registered-as-declared", inForce=d2)
    bound("s6.2 a judge's replacement stands at the later block, in the new declaration's seq", i, o)
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(23, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("judge_replace_consent_first", sc, "the consent lies in a block before the new declaration's", "registered-as-declared", inForce=d2)
    sc, d, n = jbase(); sc.anch.append({"chainId": 1, "blockNumber": 31, "blockTimestamp": ts_of(31), "tx": H32(), "sender": sc.root,
                                        "hash": sha(b'{"spec":"galeed/1"}'), "verdict": "counted", "entry": hx(b'{"spec":"galeed/1"}')})
    sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_carried_malformed", sc, "a record carries bytes that are no entry: the ledger's documents are read all the same", "registered-as-declared")
    # the audit gives no label
    sc, d, n = jbase(); sc.seat(40); sc.nolabel = True
    data = sc.data(); data["publisher"]["judge"]["basis"] = {"chains": "none"}
    case("verdict", [write("inputs", "judge_no_label_basis", data)], "the audit input's basis is outside its form", {"ok": False, "reason": "NO_LABEL"})
    data = sc.data(); data["publisher"]["judge"] = 7
    case("verdict", [write("inputs", "judge_no_label_number", data)], "the judge member is no audit input", {"ok": False, "reason": "NO_LABEL"})
    data = sc.data(); del data["publisher"]["judge"]["root"]
    case("verdict", [write("inputs", "judge_no_label_root", data)], "the audit input lacks its root", {"ok": False, "reason": "NO_LABEL"})
    data = sc.data(); data["seat"]["amanahHash"] = H32()
    case("verdict", [write("inputs", "judge_label_then_scope", data)], "a readable audit input is read before the seat's track is decided", {"ok": True, "verdict": "out-of-scope"})
    # a judge's ledger read for a guild's seat, and the reverse
    sc, d, n = jbase(); sc.covenant(); gw = sha("The pool's covenant.".encode()); sc.seat(40, word=gw); sc.track = False
    V("judge_reads_no_pool_seat", sc, "a pool seat is no seat of the judge's own declarations", "out-of-scope")


def build_misuse():
    sc, d, n = gbase(); sc.seat(40)
    good = sc.data()

    def M(slug, note, fn):
        data = json.loads(json.dumps(good))
        fn(data)
        case("verdict", [write("inputs", "misuse_" + slug, data)], note, None)
    M("no_chain", "chain absent", lambda x: x.pop("chain"))
    M("chain_string", "chain a string", lambda x: x.__setitem__("chain", "1"))
    M("no_publisher", "publisher absent", lambda x: x.pop("publisher"))
    M("publisher_both", "publisher carries guild and judge", lambda x: x["publisher"].__setitem__("judge", {}))
    M("publisher_neither", "publisher carries neither", lambda x: x.__setitem__("publisher", {}))
    M("publisher_guild_upper", "publisher.guild outside hex20", lambda x: x["publisher"].__setitem__("guild", "0x" + "AB" * 20))
    M("no_logs", "logs absent", lambda x: x.pop("logs"))
    M("logs_no_statuses", "logs.statuses absent", lambda x: x["logs"].pop("statuses"))
    M("publication_no_time", "a publication without blockTimestamp", lambda x: x["logs"]["publications"][0].pop("blockTimestamp"))
    M("publication_document", "a publication's document outside the transport hex spelling", lambda x: x["logs"]["publications"][0].__setitem__("document", "0x1"))
    M("logs_shared_position", "two records share a position", lambda x: x["logs"]["publications"][1].update(blockNumber=x["logs"]["publications"][0]["blockNumber"], logIndex=x["logs"]["publications"][0]["logIndex"]))
    M("no_seat", "seat absent", lambda x: x.pop("seat"))
    for k, v in (("contract", "0x12"), ("codeHash", 5), ("judge", None), ("amanahHash", "0x" + "AB" * 32),
                 ("parties", ["x"]), ("standbyCredited", 5), ("rulingCredited", "01"), ("blockNumber", "40"),
                 ("blockTimestamp", None), ("accepted", "yes"), ("payout", "none"), ("others", [1, "2"])):
        M("seat_" + k, "seat.%s outside its form" % k, lambda x, k=k, v=v: x["seat"].__setitem__(k, v))
    M("seat_no_payout", "seat.payout absent", lambda x: x["seat"].pop("payout"))
    M("seat_credited_large", "a credited field above the largest uint256", lambda x: x["seat"].__setitem__("standbyCredited", str(MAXU + 1)))
    M("seat_credited_negative", "a credited field with a sign", lambda x: x["seat"].__setitem__("standbyCredited", "-1"))
    M("seat_credited_empty", "an empty credited field", lambda x: x["seat"].__setitem__("rulingCredited", ""))
    M("no_split", "split absent", lambda x: x.pop("split"))
    M("split_no_terms", "split.terms absent", lambda x: x["split"].pop("terms"))
    M("split_code_form", "split.codeHash outside its form", lambda x: x["split"].__setitem__("codeHash", "0x00"))
    M("split_terms_array", "split.terms an array", lambda x: x["split"].__setitem__("terms", []))
    M("split_row_form", "a row of split.terms.fixed without bps", lambda x: x["split"].__setitem__("terms", {"fixed": [{"payee": A("x")}]}))
    M("logs_array", "logs an array", lambda x: x.__setitem__("logs", []))
    M("publication_number", "a publication that is no object", lambda x: x["logs"]["publications"].append(7))
    M("publication_emitter", "a publication's emitter outside hex20", lambda x: x["logs"]["publications"][0].__setitem__("emitter", "0x00"))
    M("publication_block", "a publication's blockNumber a string", lambda x: x["logs"]["publications"][0].__setitem__("blockNumber", "5"))
    M("publication_index", "a publication without logIndex", lambda x: x["logs"]["publications"][0].pop("logIndex"))
    M("publication_no_document", "a publication without document", lambda x: x["logs"]["publications"][0].pop("document"))
    M("publication_document_digit", "a publication's document carrying a digit outside hexadecimal", lambda x: x["logs"]["publications"][0].__setitem__("document", "0xzz"))
    M("declaration_number", "a declaration that is no object", lambda x: x["logs"]["declarations"].append(1))
    M("declaration_no_to", "a declaration without to", lambda x: x["logs"]["declarations"].append({"emitter": A("a"), "blockNumber": 1, "logIndex": 9}))
    M("declaration_block", "a declaration's blockNumber outside its form", lambda x: x["logs"]["declarations"].append({"emitter": A("a"), "blockNumber": None, "logIndex": 9, "to": A("b")}))
    M("accession_root", "an accession's root outside hex20", lambda x: x["logs"]["accessions"].append({"emitter": A("a"), "blockNumber": 1, "logIndex": 9, "holder": A("b"), "root": "0x"}))
    M("status_form", "a status outside its form", lambda x: x["logs"]["statuses"].append({"emitter": A("a"), "blockNumber": 1, "logIndex": 9}))
    M("seat_array", "seat an array", lambda x: x.__setitem__("seat", []))
    M("split_array", "split an array", lambda x: x.__setitem__("split", []))
    M("root_array", "the root is an array", lambda x: None)
    MANIFEST[-1]["args"] = [write("inputs", "misuse_root_array_", b"[]")]
    MANIFEST[-1]["path"] = MANIFEST[-1]["args"][0]
    case("verdict", ["inputs/absent.json"], "a path that names no file", None)
    MANIFEST[-1]["absent"] = ["inputs/absent.json"]
    MANIFEST.append({"argv": [], "path": "(no command)", "note": "no command", "predicted": None})
    MANIFEST.append({"argv": ["judge"], "path": "(unknown command)", "note": "an unknown command", "predicted": None})
    MANIFEST.append({"argv": ["verdict"], "path": "(verdict without a file)", "note": "no argument", "predicted": None})
    MANIFEST.append({"argv": ["overall"], "path": "(overall without a file)", "note": "no argument", "predicted": None})
    data = json.loads(json.dumps(good)); data["logs"]["statuses"].append({"emitter": A("a"), "blockNumber": 1, "logIndex": 9, "active": False})
    case("verdict", [write("inputs", "form_status", data)], "a status in form is carried and not read",
         {"ok": True, "verdict": "pending", "cover": {"act": "referral", "bps": 3000, "declaration": d, "inForce": d, "note": n, "segment": 0}, "credited": "0", "due": "0"})
    # the largest forms that are in form
    data = json.loads(json.dumps(good)); data["seat"]["standbyCredited"] = str(MAXU); data["extra"] = {"ignored": True}; data["seat"]["memo"] = 1
    case("verdict", [write("inputs", "form_widest", data)], "the largest credited value and members beyond the input's own are in form",
         {"ok": True, "verdict": "pending", "cover": {"act": "referral", "bps": 3000, "declaration": d, "inForce": d, "note": n, "segment": 0},
          "credited": str(MAXU), "due": str(MAXU * 3000 // 10000)})


def build_overall():
    words = ["broken", "not-as-declared", "undetermined", "pending", "registered-as-declared", "out-of-scope"]

    def O(slug, lst, want):
        return case("overall", [write("lists", slug, lst)], "the worst of %d verdicts" % len(lst), {"overall": want} if want else None)
    O("empty", [], "out-of-scope")
    for i, w in enumerate(words):
        O("single_%d" % i, [w], w)
    for i in range(len(words) - 1):
        a = O("pair_%d" % i, [words[i + 1], words[i]], words[i])
        b = O("pair_%d_rest" % i, words[i + 1:], words[i + 1])
        bound("s10.4 %s is worse than %s" % (words[i], words[i + 1]), a, b)
    O("all", list(reversed(words)), "broken")
    O("repeats", ["pending", "pending", "registered-as-declared"], "pending")
    O("misuse_word", ["pending", "fine"], None)
    O("misuse_object", {"verdict": "pending"}, None)
    O("misuse_case", ["Pending"], None)


# --------------------------------------------------------------------------
# scenarios added at the fold of round 1
# --------------------------------------------------------------------------

def build_guild_more():
    br, b2, tr = A("broker"), A("broker2"), A("treasury")
    k0, k1, k2 = A("guild"), A("guild2"), A("guild3")
    low = sched((1000, None))
    # ---- 5.1: nothing placed later takes a document away or adds one ----
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet")); sc.terms([])
    before = V("record_plain_broken", sc, "a guild that never touched the book: a covered seat registered to a wallet", "broken")
    sc, d, n = gbase(); sc.declare(60, A("upper"), k0); sc.accede(61, A("upper"), k0, A("upper"))
    sc.seat(40, payout=A("wallet")); sc.terms([])
    V("record_accession_later", sc, "after the seat the guild accedes under a new address: its documents stay its own", "broken")
    sc.query = A("upper"); sc.track = False
    V("record_accession_later_by_upper", sc, "named by the address it acceded under, the guild's earlier documents are not read", "out-of-scope")
    # in office by the order within one block
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8); sc.declare(10, k0, k1)
    sc.accede(11, k0, k1, k0, idx=1); sc.gdoc(11, client(declaration=d, client=A("client")), emitter=k0, idx=2, model=False); sc.seat(40)
    o = V("record_note_after_accession_same_block", sc, "the first key's note follows the accession in one block", "out-of-scope")
    bound("s5.1 in office by the order within a block", [c["path"] for c in MANIFEST if c["path"].endswith("record_note_before_accession.json")][0], o)
    # three keys in turn, each publishing in its own term
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
    sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0); sc.declare(14, k1, k2); sc.accede(15, k1, k2, k0)
    sc.covenant(block=16, emitter=k2); sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k2); sc.seat(40); inst(sc, [(br, 3000)])
    V("record_three_keys", sc, "the record moved twice: the declaration is the first key's, the note the third key's", "registered-as-declared")
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
    sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0); sc.declare(14, k1, k2); sc.accede(15, k1, k2, k0)
    sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k1, model=False); sc.seat(40)
    V("record_three_keys_middle_late", sc, "the second key publishes after it handed the record to the third", "out-of-scope")
    # a key that entered the book is never returned to
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
    sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0); sc.declare(14, k1, k0); sc.accede(15, k1, k0, k0)
    sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k0, model=False); sc.seat(40)
    V("record_no_return", sc, "the second key declares back to the first, which has entered the book: nothing moves, and the first key's note is not the guild's", "out-of-scope")
    sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
    sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0); sc.declare(14, k1, k0); sc.accede(15, k1, k0, k0)
    sc.covenant(block=16, emitter=k1); sc.gdoc(30, client(declaration=d, client=A("client")), emitter=k1); sc.seat(40); inst(sc, [(br, 3000)])
    V("record_no_return_holder", sc, "the second key stays in office after the declaration that bound nothing", "registered-as-declared")
    # ---- 5.1: one word from two keys reads as the publication at its position reads ----
    def two_keys(first_reads):
        sc = Sc(); sc.covenant(block=5); d = sc.ref(8)
        nd = dict(client(declaration=d, client=A("client")), kind=KIND, guild=k0 if first_reads else k1, issued=T0)
        sc.gdoc(9, nd, emitter=k0, ok=first_reads)              # the first key, in office
        sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0)
        sc.covenant(block=12, emitter=k1)
        sc.pub(k1, 20, nd)                                      # the same bytes from the second key, in office
        sc.seat(40)
        return sc
    sc = two_keys(True); inst(sc, [(br, 3000)])
    i = V("word_two_keys_first_reads", sc, "one note published by two keys in turn: it reads as the first publication reads, and reads", "registered-as-declared")
    sc = two_keys(False)
    o = V("word_two_keys_first_unread", sc, "one note published by two keys in turn: it reads as the first publication reads, and does not", "out-of-scope")
    bound("s5.1 a document reads as the publication at its position reads", i, o)
    # ---- 5.4: any one covenant publication suffices ----
    sc = Sc(); w = sc.covenant(block=5); sc.covenant(block=30, text="A later text."); sc.word = w
    d = sc.ref(20); sc.note(31, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("track_newer_covenant_before_seat", sc, "the guild published a newer covenant before the seat; the seat runs under the earlier text", "registered-as-declared")
    sc = Sc(); w = sc.covenant(block=5); sc.covenant(block=45, text="A later text."); sc.word = w
    d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("track_newer_covenant_after_seat", sc, "a newer covenant after the seat changes nothing", "registered-as-declared")
    # ---- 5.5: either of the two ----
    sc = Sc(); sc.covenant(venues=[{"chainId": 1, "contract": A("anywhere"), "codeHash": H32()}], quotes={"1:%s" % sc.code: "0x"})
    d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("venue_quotes_where_venues_miss", sc, "venues names another code and a quotes key names this one", "registered-as-declared")
    # ---- a chain other than 1 ----
    sc = Sc(chain=31337); sc.covenant(); d = sc.ref(20); n = sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("chain_other", sc, "everything on chain 31337", "registered-as-declared")
    sc = Sc(chain=31337); sc.covenant(); d = sc.ref(20, chainId=1); n = sc.note(30, d); sc.seat(40)
    o = V("chain_other_declaration_for_1", sc, "on chain 31337 a declaration that governs chain 1", "out-of-scope")
    bound("s6.1 the declaration's chainId is the input's chain", i, o)
    # ---- 6.2: the order within one block ----
    sc = Sc(); sc.covenant()
    dd1 = dict(referral(), kind=KIND, guild=sc.g, issued=T0)
    d1 = sc.gdoc(20, dd1, idx=0); d2 = sc.gdoc(20, dict(referral(replaces=d1, schedule=low), kind=KIND, guild=sc.g, issued=T0), idx=1)
    sc.consent(21, d1, d2); sc.note(30, d2); sc.seat(40); inst(sc, [(br, 1000)])
    i = V("replace_same_block_after", sc, "the new declaration follows the one it names in one block", "registered-as-declared", inForce=d2)
    sc = Sc(); sc.covenant()
    d2 = sc.gdoc(20, dict(referral(replaces=kec(jbytes(dd1)), schedule=low), kind=KIND, guild=sc.g, issued=T0), idx=0); d1 = sc.gdoc(20, dd1, idx=1)
    sc.consent(21, d1, d2); sc.note(30, d1); sc.seat(40); inst(sc, [(br, 3000)])
    o = V("replace_same_block_before", sc, "the new declaration precedes the one it names in one block: it replaces nothing", "registered-as-declared", inForce=d1)
    bound("s6.2 the replaced declaration's standing position is less than the new one's position, within a block too", i, o)
    # the effective position is the later of the two
    sc = Sc(); sc.covenant(); d1 = sc.ref(20)
    dd2 = dict(referral(replaces=d1, schedule=low), kind=KIND, guild=sc.g, issued=T0)
    sc.consent(22, d1, kec(jbytes(dd2))); sc.note(24, d1); d2 = sc.gdoc(26, dd2); sc.seat(40); inst(sc, [(br, 1000)])
    i = V("replace_consent_note_declaration", sc, "consent, then a note under the first version, then the new declaration: the note counts", "registered-as-declared", declaration=d1, inForce=d2)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20)
    sc.consent(22, d1, kec(jbytes(dd2))); d2 = sc.gdoc(23, dd2); sc.note(24, d1); sc.seat(40)
    o = V("replace_consent_declaration_note", sc, "consent, then the new declaration, then a note under the first version: the note comes too late", "out-of-scope")
    bound("s6.2 a guild's replacement stands from the later of the declaration and the consent", i, o)
    # the least effective position, within one block
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); sc.note(22, d1)
    da = sc.ref(24, replaces=d1, schedule=low); db = sc.ref(25, replaces=d1, schedule=sched((500, None)))
    sc.consent(30, d1, db, idx=0); sc.consent(30, d1, da, idx=1); sc.seat(40); inst(sc, [(br, 500)])
    i = V("replace_two_candidates_one_block", sc, "both consents in one block, the later declaration's first: it wins", "registered-as-declared", inForce=db)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); sc.note(22, d1)
    da = sc.ref(24, replaces=d1, schedule=low); db = sc.ref(25, replaces=d1, schedule=sched((500, None)))
    sc.consent(30, d1, db, idx=1); sc.consent(30, d1, da, idx=0); sc.seat(40); inst(sc, [(br, 500)])
    o = V("replace_two_candidates_one_block_other", sc, "both consents in one block, the earlier declaration's first: the other candidate loses", "broken", inForce=da)
    bound("s6.2 the candidate of least effective position replaces", i, o)
    # a note and a replacement in one block
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); d2 = sc.ref(24, replaces=d1, schedule=low)
    sc.gdoc(28, client(declaration=d1, client=A("client")), idx=0); sc.consent(28, d1, d2, idx=1); sc.seat(40); inst(sc, [(br, 1000)])
    i = V("note_before_consent_same_block", sc, "a note under the first version precedes the consent in one block", "registered-as-declared", inForce=d2)
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); d2 = sc.ref(24, replaces=d1, schedule=low)
    sc.consent(28, d1, d2, idx=0); sc.gdoc(28, client(declaration=d1, client=A("client")), idx=1); sc.seat(40)
    o = V("note_after_consent_same_block", sc, "a note under the first version follows the consent in one block", "out-of-scope")
    bound("s6.3 a note stands before its version is replaced, within a block too", i, o)
    # ---- 6.3: the period is the named version's ----
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low, **{"from": 1, "until": 2}); sc.consent(25, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("period_of_named_version", sc, "the note lies in the period of the version it names and outside the period of the version in force", "registered-as-declared", inForce=d2)
    # ---- 7.1: a party at a late place; the earliest covering note ----
    sc, d, n = gbase(); sc.seat(40, parties=[A("a"), A("b"), A("c"), A("client")]); inst(sc, [(br, 3000)])
    V("party_fourth", sc, "the client is the fourth party", "registered-as-declared")
    # ---- 7.3 ----
    sc = Sc(); sc.covenant(); sc.gdoc(20, dues(sc.g), idx=0); sc.gdoc(20, dues(sc.g, bps=500), idx=1); sc.seat(40); inst(sc, [(tr, 500)])
    V("dues_one_block_order_other", sc, "two dues declarations in one block, written in log order: the higher log index is the later", "registered-as-declared", bps=500)
    sc = Sc(); sc.covenant(); sc.gdoc(20, dues(sc.g)); sc.gdoc(25, dues(sc.g, bps=500, **{"from": ts_of(40) + 1, "until": ts_of(40) + 9})); sc.seat(40); inst(sc, [(tr, 1000)])
    V("dues_not_yet", sc, "the last dues declaration's period has not begun: the earlier one is not fallen back on", "out-of-scope")
    a_d = dict(dues(sc.g), note_md="first"); b_d = dict(dues(sc.g, bps=500), note_md="second")
    sc = Sc(); sc.covenant(); sc.gdoc(20, a_d); sc.gdoc(25, b_d); sc.gdoc(30, a_d); sc.seat(40); inst(sc, [(tr, 500)])
    V("dues_republished", sc, "an earlier dues declaration published again stays at its first place", "registered-as-declared", bps=500)
    # ---- 9.1: the later versions ----
    def line(*later, seat_e=3 * DAY, until=DROP):
        sc = Sc(); sc.covenant()
        d1 = sc.ref(20, schedule=sched((3000, 1), (2000, 30)))
        sc.note(22, d1, until=until)
        ids, prev, b = [d1], d1, 44
        for kw in later:
            dn = sc.ref(b, replaces=prev, **kw); sc.consent(b + 1, prev, dn, emitter=sc.broker_of(prev))
            ids.append(dn); prev = dn; b += 2
        sc.seat(40, ts=ts_of(22) + seat_e)
        return sc, ids
    Sc.broker_of = lambda self, did: [x for x in self.docs if x["id"] == did][0]["d"]["broker"]
    sc, ids = line(dict(schedule=sched((700, None)), broker=b2)); inst(sc, [(b2, 700)])
    V("later_version_own_broker_and_segment", sc, "a later version names another broker and has one segment: its own row is the destination", "registered-as-declared", inForce=ids[0], segment=1, bps=2000)
    sc, ids = line(dict(schedule=sched((700, None)), broker=b2)); inst(sc, [(br, 700)])
    V("later_version_own_broker_wrong", sc, "the later version's bps under the earlier version's broker is no destination", "broken", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, None)), broker=b2)); inst(sc, [(b2, 2000)])
    V("later_version_own_segment_wrong", sc, "the later version's broker at the earlier version's bps is no destination", "broken", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, 30), (600, None)))); inst(sc, [(br, 700)])
    V("later_version_other_segment_index", sc, "the seat reads the second segment of the version in force and the first of a later version", "registered-as-declared", inForce=ids[0], segment=1)
    sc, ids = line(dict(schedule=sched((700, 30), (600, None)))); inst(sc, [(br, 600)])
    V("later_version_segment_index_reused", sc, "the later version's segment of the same index is no destination", "broken", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, None)), split={"guildPayee": tr, "guildBps": 500})); inst(sc, [(br, 700), (tr, 500)])
    V("later_version_own_guild_share", sc, "a later version carries the guild's share: its two rows are the destination", "registered-as-declared", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, None)), split={"guildPayee": tr, "guildBps": 500})); inst(sc, [(br, 700)])
    V("later_version_guild_share_missing", sc, "the later version's table without its guild row is no destination", "broken", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, 1))), until=ts_of(22) + 3 * DAY); inst(sc, [(br, 700)])
    i = V("later_version_by_until", sc, "the later version's schedule has run out for this seat and the note's until has not", "registered-as-declared", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, 1))), until=ts_of(22) + 3 * DAY - 1); inst(sc, [(br, 700)])
    o = V("later_version_until_passed", sc, "the later version's schedule has run out and the note's until lies one second back", "broken", inForce=ids[0])
    bound("s9.1 a later version gives a destination where the seat has a segment under it", i, o)
    sc, ids = line(dict(schedule=sched((700, 1))), dict(schedule=sched((600, None)))); inst(sc, [(br, 600)])
    V("later_version_third", sc, "the second version gives this seat no segment; the third is a destination all the same", "registered-as-declared", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, 1))), dict(schedule=sched((600, None)))); inst(sc, [(br, 700)])
    V("later_version_middle_none", sc, "a version under which the seat has no segment is no destination", "broken", inForce=ids[0])
    sc, ids = line(dict(schedule=sched((700, 1)), split=DROP, payout=A("vault"))); sc.seatd["payout"] = A("vault"); sc.terms([])
    V("later_version_payout_run_out", sc, "a later version to an address whose one segment has run out is no destination", "broken", inForce=ids[0])
    # ---- 10.1 ----
    sc, d, n = gbase(); sc.seat(40, payout=A("instance")); sc.splitd = {"codeHash": EMPTY_HASH, "terms": None}
    i = V("split_absent_terms_null", sc, "no code at the standard's address and no reading of terms: the code is decided first", "undetermined", "SPLIT_ABSENT")
    bound("s10.1 the standard's code is decided before the terms' reading", [c["path"] for c in MANIFEST if c["path"].endswith("split_terms_unread.json")][0], i)
    sc, d, n = gbase(); sc.seat(40, payout=br); sc.terms([])
    V("registered_to_broker_address", sc, "a split declaration is not met by registering the broker's own address", "broken")
    sc, d, n = gbase(split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.seat(40, payout=A("vault"), others=[3])
    V("address_registered_other_seat", sc, "a destination that is an address is met whatever other seat came earlier", "registered-as-declared")
    sc, d, n = gbase(); sc.seat(40, payout=A("instance"), others=[3]); sc.splitd = {"codeHash": None, "terms": None}
    V("split_unread_before_earlier_seat", sc, "the split's readings are decided before the earlier seat", "undetermined", "SPLIT_UNREAD")
    sc, d, n = gbase(); sc.seat(40, payout=A("instance"), others=[3]); sc.splitd = {"codeHash": EMPTY_HASH, "terms": None}
    V("split_absent_before_earlier_seat", sc, "the standard's absence is decided before the earlier seat", "undetermined", "SPLIT_ABSENT")
    sc, d, n = gbase(); sc.seat(40, payout=A("instance"), accepted=0)
    V("split_unread_before_not_accepted", sc, "the split's readings are decided before the unaccepted seat", "undetermined", "SPLIT_UNREAD")
    # the unaccepted seat
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), accepted=0); sc.terms([])
    o = V("not_accepted_mismatch", sc, "the judge has not accepted the seat: a registration that is no destination is not read against it", "undetermined", "NOT_ACCEPTED")
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), accepted=1); sc.terms([])
    i = V("accepted_mismatch", sc, "accepted at second 1", "broken")
    bound("s10.1 a seat the judge accepted", i, o)
    sc, d, n = gbase(); sc.seat(40, accepted=0)
    V("not_accepted_pending", sc, "an unaccepted seat with no payout registered is pending", "pending")
    sc, d, n = gbase(); sc.seat(40, accepted=0); inst(sc, [(br, 3000)])
    V("not_accepted_registered", sc, "an unaccepted seat registered as declared", "registered-as-declared")
    sc, d, n = gbase(); sc.seat(40, payout=A("wallet"), accepted=0, others=[3]); sc.terms([])
    V("not_accepted_before_earlier_seat", sc, "the unaccepted seat is decided before the earlier seat", "undetermined", "NOT_ACCEPTED")
    sc = Sc(); sc.covenant(); sc.gdoc(20, dues(sc.g)); sc.seat(40, payout=A("wallet"), accepted=0); sc.terms([])
    V("not_accepted_dues", sc, "under dues as well", "undetermined", "NOT_ACCEPTED")
    # ---- 10.3: rounding ----
    sc, d, n = gbase(); sc.seat(40, credited=("4", "0")); inst(sc, [(br, 3000)])
    i = V("numbers_first_unit", sc, "four units at 3000 basis points leave one due", "registered-as-declared", credited="4", due="1")
    bound("s10.3 due is rounded down", i, [c["path"] for c in MANIFEST if c["path"].endswith("numbers_round_down.json")][0])


def build_judge_more():
    br = A("broker")
    low = sched((1000, None))
    S2 = lambda: kaddr("judge2")
    succ = lambda: {"to": kaddr("judge2"), "kind": "keyrotation", "effective": T0, "statement_md": "a new key"}

    def base():
        sc = Sc(judge=True); sc.amanah(); d = sc.ref(20)
        return sc, d
    # ---- 5.2: a record places what the ledger held when it was made ----
    # a second key anchors early; the succession that names it is carried only after the seat
    sc, d = base(); n = sc.note(30, d)
    e_s, s_id = sc.entry_at(sc.seq, sc.prev, "succession", succ())
    e_d, d_id = sc.entry_at(sc.seq + 1, s_id, KIND, referral(split=DROP, payout=A("wallet"), schedule=sched((1, None))), k="judge2")
    e_n, n_id = sc.entry_at(sc.seq + 2, d_id, KIND, client(declaration=d_id, client=A("client")), k="judge2")
    sc.senders.append(S2())
    sc.anchor(e_d, 21, sender=S2()); sc.anchor(e_n, 22, sender=S2()); sc.anchor(e_s, 60)
    sc.seat(40, payout=A("wallet")); sc.terms([])
    o = V("judge_succession_carried_late", sc, "a second key anchored a declaration and a note before the seat; the succession naming it reached the chain after: neither is placed", "broken", note=n)
    sc, d = base()
    e_s, s_id = sc.entry_at(sc.seq, sc.prev, "succession", succ())
    e_n, n_id = sc.entry_at(sc.seq + 1, s_id, KIND, client(declaration=d, client=A("client")), k="judge2")
    sc.senders.append(S2())
    sc.anchor(e_s, 25); sc.anchor(e_n, 30, sender=S2()); sc.model(n_id, (30, sc.seq + 1, n_id), "client", client(declaration=d, client=A("client")))
    sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_succession_carried_first", sc, "the succession is carried first, then the new key anchors a note", "registered-as-declared", note=n_id)
    bound("s5.2 a record places an entry the ledger held when the record was made: the signer", i, o)
    # the same, one block: the succession and the new key's record share a block
    sc, d = base()
    e_s, s_id = sc.entry_at(sc.seq, sc.prev, "succession", succ())
    e_n, n_id = sc.entry_at(sc.seq + 1, s_id, KIND, client(declaration=d, client=A("client")), k="judge2")
    sc.senders.append(S2())
    sc.anchor(e_s, 30); sc.anchor(e_n, 30, sender=S2()); sc.model(n_id, (30, sc.seq + 1, n_id), "client", client(declaration=d, client=A("client")))
    sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_succession_same_block", sc, "the succession and the new key's note are carried in one block", "registered-as-declared")
    # bytes first carried after a bare hash
    nd = lambda dd: client(declaration=dd, client=A("client"))
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 21, carry=False); sc.anchor(e, 33); sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(30)
    o = V("judge_hash_then_bytes", sc, "a record carrying the note's hash alone, then one carrying its bytes: the second places it, after the seat", "out-of-scope")
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 21); sc.anchor(e, 33, carry=False); sc.model(nid, (21, seq, nid), "client", nd(d)); sc.seat(30); inst(sc, [(br, 3000)])
    i = V("judge_bytes_then_hash", sc, "a record carrying the note's bytes, then one carrying its hash alone: the first places it", "registered-as-declared")
    bound("s5.2 a record places an entry the ledger held when the record was made: the bytes", i, o)
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 10, chain=2); sc.anchor(e, 21, carry=False); sc.seat(30)
    V("judge_hash_after_bytes_elsewhere", sc, "the bytes were carried on another chain earlier and on this one never: a record of the hash alone places nothing here", "out-of-scope")
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 21, carry=False); sc.anchor(e, 60, chain=2); sc.seat(30)
    V("judge_hash_before_bytes_elsewhere", sc, "the bytes are carried on another chain alone, later: the record of the hash places nothing here", "out-of-scope")
    # records that are not the entry's
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.senders.append(A("anyone")); sc.anchor(e, 21, sender=A("anyone")); sc.anchor(e, 33); sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(30)
    o = V("judge_stranger_record_earlier", sc, "a stranger anchored the judge's note earlier: that record is discarded, and the judge's own places it", "out-of-scope")
    bound("s5.2 a record of a sender outside the lineage places nothing", [c["path"] for c in MANIFEST if c["path"].endswith("judge_bytes_then_hash.json")][0], o)
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 21, verdict="UNPROVEN"); sc.anchor(e, 33); sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(30)
    V("judge_unproven_record_earlier", sc, "the note's earlier record is unproven and its later one counted: the counted one places it", "out-of-scope")
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 21, verdict="VOID"); sc.anchor(e, 33); sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_void_record_earlier", sc, "the note's earlier record is void and its later one counted", "registered-as-declared")
    # a record that is not among the entry's records, though the entry is already in the ledger
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.senders.append(A("anyone")); sc.anchor(e, 10, chain=2); sc.anchor(e, 21, sender=A("anyone")); sc.anchor(e, 33)
    sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(30)
    V("judge_stranger_record_of_ledger_entry", sc, "the note's bytes ride another chain as well; a stranger's record of it on this chain places nothing, and the judge's own lies after the seat", "out-of-scope")
    sc, d = base(); e, nid, seq = sc.entry(KIND, nd(d))
    sc.anchor(e, 10, chain=2); sc.anchor(e, 21, verdict="UNPROVEN"); sc.anchor(e, 33)
    sc.model(nid, (33, seq, nid), "client", nd(d)); sc.seat(30)
    V("judge_unproven_record_of_ledger_entry", sc, "the note's bytes ride another chain as well; its unproven record on this chain places nothing, and the counted one lies after the seat", "out-of-scope")
    # a key that has retired
    sc, d = base()
    e_n, n_id = sc.entry_at(sc.seq, sc.prev, KIND, nd(d))
    e_s, s_id = sc.entry_at(sc.seq + 1, n_id, "succession", succ())
    sc.senders.append(S2()); sc.anchor(e_s, 25); sc.anchor(e_n, 30); sc.seat(40)
    o = V("judge_retired_key_record", sc, "the old key anchors its note after the succession was carried: a retired key's record is discarded", "out-of-scope")
    sc, d = base()
    e_n, n_id = sc.entry_at(sc.seq, sc.prev, KIND, nd(d))
    e_s, s_id = sc.entry_at(sc.seq + 1, n_id, "succession", succ())
    sc.senders.append(S2()); sc.anchor(e_n, 24); sc.anchor(e_s, 25); sc.model(n_id, (24, sc.seq, n_id), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_key_record_before_retiring", sc, "the old key anchors its note before the succession is carried", "registered-as-declared")
    bound("s5.2 a record at which its sender has retired places nothing", i, o)
    sc, d = base()
    e_n, n_id = sc.entry_at(sc.seq, sc.prev, KIND, nd(d))
    e_s, s_id = sc.entry_at(sc.seq + 1, n_id, "succession", succ())
    sc.senders.append(S2()); sc.anchor(e_s, 25); sc.anchor(e_n, 25); sc.model(n_id, (25, sc.seq, n_id), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_retiring_second_earlier_seq", sc, "the note and the succession are carried in one second and the note's seq is the lower: the key has not retired at it", "registered-as-declared")
    sc, d = base()
    e_s, s_id = sc.entry_at(sc.seq, sc.prev, "succession", succ())
    e_n, n_id = sc.entry_at(sc.seq + 1, s_id, KIND, nd(d))                  # the old key signs past its own succession
    sc.senders.append(S2()); sc.anchor(e_s, 25); sc.anchor(e_n, 25); sc.seat(40)
    V("judge_retiring_second_later_seq", sc, "carried in one second with the succession and signed by the old key at a later seq: the key has retired at it", "out-of-scope")
    # an entry signed outside the lineage, carried by the judge
    sc, d = base()
    e_n, n_id = sc.entry_at(sc.seq, sc.prev, KIND, nd(d), k="stranger")
    sc.anchor(e_n, 30); sc.seat(40)
    V("judge_entry_signed_outside", sc, "the judge carries a note a stranger signed: no entry of the ledger", "out-of-scope")
    # the seated address is a key that has retired
    sc, d = base(); n = sc.note(22, d); sc.entry("succession", succ(), block=25); sc.senders.append(S2())
    sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_seated_retired_key", sc, "the seated address is the key the ledger was opened with, retired since: it lies in the lineage", "registered-as-declared")
    # ---- 5.2: the chain a record is on ----
    sc = Sc(judge=True, chain=5); sc.amanah(); d = sc.ref(20)
    e, nid, seq = sc.entry(KIND, nd(d)); sc.anchor(e, 10, chain=2); sc.anchor(e, 33); sc.model(nid, (33, seq, nid), "client", nd(d))
    sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_chain_five_lower_chain_first", sc, "on chain 5: the note's first record lies on chain 2, earlier; its record on chain 5 places it", "registered-as-declared")
    sc = Sc(judge=True, chain=5); sc.amanah(); d = sc.ref(20)
    e, nid, seq = sc.entry(KIND, nd(d)); sc.anchor(e, 33, chain=2); sc.seat(40)
    o = V("judge_chain_five_only_elsewhere", sc, "on chain 5: the note is carried on chain 2 alone", "out-of-scope")
    bound("s5.2 the placing record lies on the chain", i, o)
    # ---- 5.2: the triple ----
    def pair(want_first_smaller):
        """Two notes in one block at seq s and s + 1, drawn until their ids
        compare as asked."""
        for t in range(400):
            sc = Sc(judge=True); sc.amanah()
            d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
            na = sc.note(30, d1, until=T0 + t); nb = sc.note(30, d2)
            if (na < nb) == want_first_smaller:
                return sc, d1, d2
        raise AssertionError("no pair drawn")
    sc, d1, d2 = pair(False); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_seq_before_entry_id", sc, "two notes in one block: the lower seq decides though its id is the greater", "registered-as-declared", declaration=d1)

    def twins(first_smaller):
        """Two notes at one seq in one block: a fork of the ledger."""
        for t in range(400):
            sc = Sc(judge=True); sc.amanah()
            d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
            ea, na = sc.entry_at(sc.seq, sc.prev, KIND, client(declaration=d1, client=A("client"), until=T0 + t))
            eb, nb = sc.entry_at(sc.seq, sc.prev, KIND, client(declaration=d2, client=A("client")))
            if (na < nb) == first_smaller:
                sc.anchor(ea, 30); sc.anchor(eb, 30)
                sc.model(na, (30, sc.seq, na), "client", client(declaration=d1, client=A("client"), until=T0 + t))
                sc.model(nb, (30, sc.seq, nb), "client", client(declaration=d2, client=A("client")))
                return sc, d1, d2
        raise AssertionError("no twins drawn")
    sc, d1, d2 = twins(True); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_twins_first_smaller", sc, "two notes at one seq in one block: the smaller id decides", "registered-as-declared", declaration=d1)
    sc, d1, d2 = twins(False); sc.seat(40); inst(sc, [(br, 3000)])
    o = V("judge_twins_second_smaller", sc, "two notes at one seq in one block: the smaller id decides, the other note's", "broken", declaration=d2)
    bound("s5.2 at one block and one seq the lesser entry_id is the earlier", i, o)
    # ---- 5.4: the judge's covenant entry ----
    sc = Sc(judge=True); sc.amanah(block=50); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_amanah_after_seat", sc, "the covenant entry is carried after the seat: the judge's track asks no order of it", "registered-as-declared")
    sc = Sc(judge=True); body = {"version": 1, "text_md": "I rule as follows.", "venues": [{"chainId": 1, "contract": A("anywhere"), "codeHash": sc.code}]}
    _e, w, _s = sc.entry("amanah", body, block=2, chain=2); sc.word = w
    d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)]); sc.track = False
    o = V("judge_amanah_other_chain", sc, "the covenant entry is carried on another chain alone: on this chain the ledger holds none, and the seat is off the track", "out-of-scope")
    bound("s5.4 the covenant entry is carried on the chain", V_OK["judge"], o)
    sc = Sc(judge=True); sc.amanah()
    venues = [{"chainId": 1, "contract": A("anywhere"), "codeHash": sc.code}]
    d = sc.jdoc(20, dict(referral(), venues=venues)); sc.note(30, d); sc.seat(40, word=d); sc.track = False
    o = V("judge_word_payout_entry_with_venues", sc, "the seat's word names a payout entry that carries venues naming the deployment: no covenant entry", "out-of-scope")
    bound("s5.4 the entry the seat's word names is of type amanah", V_OK["judge"], o)
    # ---- 6.2: a judge's effective position ----
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20)
    e2, d2 = sc.entry_at(sc.seq, sc.prev, KIND, referral(replaces=d1, schedule=low)); seq2 = sc.seq; sc.seq += 1; sc.prev = d2
    sc.consent(21, d1, d2); n = sc.note(23, d1)
    sc.anchor(e2, 26); sc.model(d2, (26, seq2, d2), "referral", referral(replaces=d1, schedule=low))
    sc.seat(40); inst(sc, [(br, 1000)])
    i = V("judge_consent_note_declaration", sc, "a judge's replacement: consent, a note under the first version, then the new declaration is carried: the note counts", "registered-as-declared", declaration=d1, inForce=d2)
    bound("s6.2 a judge's replacement stands at the greater of the two blocks", i, [c["path"] for c in MANIFEST if c["path"].endswith("judge_note_at_consent_block_later_seq.json")][0])
    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20); d2 = sc.ref(20, replaces=d1, schedule=low); sc.consent(21, d1, d2); sc.note(30, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("judge_replace_same_block", sc, "a judge's new declaration shares the block of the one it names and carries the later seq", "registered-as-declared", inForce=d2)


def build_docs_more():
    g = A("guild")
    D("dues_from_absent", g, dues(g, **{"from": DROP}), "from absent", bad("E_PERIOD"))
    D("dues_chain_string", g, dues(g, chainId="1"), "chainId a string", bad("E_CHAIN"))
    i = D("dues_period_one_second", g, dues(g, **{"from": 5, "until": 6}), "until one second after from", shown(dues(g, **{"from": 5, "until": 6}), True))
    bound("s3.3 until greater than from", i, [c["path"] for c in MANIFEST if c["path"].endswith("dues_period_equal.json")][0])
    # two faults: the earlier step names the token
    D("client_guild_before_issued", g, client(g, guild=A("stranger"), issued=DROP), "client: guild decided before issued", bad("E_GUILD"))
    D("client_issued_before_table", g, client(g, issued=DROP, declaration=DROP), "client: issued decided before the table", bad("E_ISSUED"))
    D("dues_guild_before_issued", g, dues(g, guild=A("stranger"), issued=DROP), "dues: guild decided before issued", bad("E_GUILD"))
    D("dues_issued_before_table", g, dues(g, issued=DROP, chainId=DROP), "dues: issued decided before the table", bad("E_ISSUED"))
    D("consent_kind_before_table", A("broker"), consent(kind="x", replaces=DROP), "consent: kind decided before the table", bad("E_KIND"))
    B("referral_chain_before_broker", referral(chainId=DROP, broker=DROP), "body: chainId decided before broker", bad("E_CHAIN"))
    B("referral_broker_before_period", referral(broker=DROP, until=DROP), "body: broker decided before the period", bad("E_BROKER"))
    B("referral_period_before_schedule", referral(until=DROP, schedule=[]), "body: the period decided before the schedule", bad("E_PERIOD"))
    B("referral_schedule_before_target", referral(schedule=[], split=DROP), "body: the schedule decided before the target", bad("E_SCHEDULE"))
    B("referral_target_before_replaces", referral(split=DROP, replaces=5), "body: the target decided before replaces", bad("E_TARGET"))
    B("referral_replaces_before_note", referral(replaces=5, note_md=5), "body: replaces decided before note_md", bad("E_REPLACES"))
    B("referral_note", referral(note_md=5), "body: note_md not a string", bad("E_NOTE"))
    B("client_declaration_before_client", client(declaration=DROP, client=DROP), "body: declaration decided before client", bad("E_DECLARATION"))
    B("client_client_before_until", client(client=DROP, until="x"), "body: client decided before until", bad("E_CLIENT"))
    B("client_until", client(until="x"), "body: until not an int", bad("E_UNTIL"))
    B("act_before_table", referral(act="x", chainId=DROP), "body: act decided before the table", bad("E_ACT"))
    ok_body = jbytes(referral())
    MANIFEST.append({"cmd": "read-body", "args": [write("bodies", "misuse_twice", ok_body), "bodies/absent.json"], "path": "(read-body with two arguments)",
                     "note": "an argument beyond the list", "predicted": None, "absent": ["bodies/absent.json"]})


def build_forms():
    """The tables of section 3 condition by condition: a document that fails
    one condition and none before it, for the conditions the earlier cases
    left without one under a guild's carrier, and for every condition of the
    two acts a ledger carries under a judge's."""
    g = A("guild")
    one = sched((2500, None))
    referral_forms = (     # slug, what fails, token, the change, already under the guild's carrier
        ("chain_string", "chainId a string", "E_CHAIN", dict(chainId="1"), True),
        ("broker_number", "broker a number", "E_BROKER", dict(broker=7), False),
        ("broker_short", "broker of another length", "E_BROKER", dict(broker="0x" + "ab" * 19), True),
        ("from_absent", "from absent", "E_PERIOD", {"from": DROP}, True),
        ("from_string", "from a string of digits", "E_PERIOD", {"from": "1700000000"}, True),
        ("until_string", "until a string of digits", "E_PERIOD", dict(until="1734560000"), False),
        ("until_null", "until present as null", "E_PERIOD", dict(until=None), False),
        ("period_equal", "until equal to from", "E_PERIOD", {"from": 9, "until": 9}, True),
        ("schedule_absent", "schedule absent", "E_SCHEDULE", dict(schedule=DROP), True),
        ("schedule_object", "schedule an object", "E_SCHEDULE", dict(schedule={}), True),
        ("schedule_element_number", "a segment that is no object", "E_SCHEDULE", dict(schedule=[7]), True),
        ("schedule_bps_absent", "a segment without bps", "E_SCHEDULE", dict(schedule=[{"days": 10}]), True),
        ("schedule_bps_string", "a segment's bps a string", "E_SCHEDULE", dict(schedule=[{"bps": "1000"}]), True),
        ("schedule_bps_0", "a segment's bps 0", "E_SCHEDULE", dict(schedule=[{"bps": 0}]), True),
        ("schedule_bps_10001", "a segment's bps 10001", "E_SCHEDULE", dict(schedule=[{"bps": 10001}]), True),
        ("schedule_days_string", "a segment's days a string", "E_SCHEDULE", dict(schedule=[{"bps": 1000, "days": "10"}]), True),
        ("schedule_days_0", "a segment's days 0", "E_SCHEDULE", dict(schedule=[{"bps": 1000, "days": 0}]), True),
        ("schedule_days_36501", "a segment's days 36501", "E_SCHEDULE", dict(schedule=[{"bps": 1000, "days": 36501}]), True),
        ("schedule_inner_without_days", "a segment before the last without days", "E_SCHEDULE", dict(schedule=[{"bps": 1000}, {"bps": 500}]), True),
        ("target_both", "split and payout both", "E_TARGET", dict(payout=A("vault"), schedule=one), True),
        ("payout_number", "payout a number", "E_TARGET", dict(split=DROP, payout=7, schedule=one), False),
        ("payout_short", "payout of another length", "E_TARGET", dict(split=DROP, payout="0x12", schedule=one), False),
        ("payout_zero", "payout the zero address", "E_TARGET", dict(split=DROP, payout=ZERO, schedule=one), True),
        ("payout_two_segments", "payout with two segments", "E_TARGET", dict(split=DROP, payout=A("vault"), schedule=sched((2500, 10), (1000, None))), True),
        ("split_array", "split an array", "E_TARGET", dict(split=[]), True),
        ("replaces_short", "replaces of another length", "E_REPLACES", dict(replaces="0x12"), True),
    )
    for slug, what, token, ch, have in referral_forms:
        if not have:
            D("referral_" + slug, g, referral(g, **ch), what, bad(token))
        B("referral_" + slug, referral(**ch), "body: " + what, bad(token))
    # the guild's share is read in a guild's document alone
    D("referral_split_payee_number", g, referral(g, split={"guildPayee": 7, "guildBps": 500}), "guildPayee a number", bad("E_TARGET"))
    D("referral_split_payee_short", g, referral(g, split={"guildPayee": "0x12", "guildBps": 500}), "guildPayee of another length", bad("E_TARGET"))
    client_forms = (
        ("declaration_number", "declaration a number", "E_DECLARATION", dict(declaration=7), False),
        ("declaration_short", "declaration of another length", "E_DECLARATION", dict(declaration="0x" + "ab" * 20), True),
        ("client_number", "client a number", "E_CLIENT", dict(client=7), False),
        ("client_short", "client of another length", "E_CLIENT", dict(client="0x12"), False),
    )
    for slug, what, token, ch, have in client_forms:
        if not have:
            D("client_" + slug, g, client(g, **ch), what, bad(token))
        B("client_" + slug, client(**ch), "body: " + what, bad(token))
    for slug, what, token, ch in (
            ("from_string", "from a string of digits", "E_PERIOD", {"from": "1700000000"}),
            ("until_string", "until a string of digits", "E_PERIOD", dict(until="1734560000")),
            ("payout_number", "payout a number", "E_TARGET", dict(split=DROP, payout=7)),
            ("payout_short", "payout of another length", "E_TARGET", dict(split=DROP, payout="0x12")),
            ("split_payee_number", "payee a number", "E_TARGET", dict(split={"payee": 7})),
            ("split_payee_short", "payee of another length", "E_TARGET", dict(split={"payee": "0x12"}))):
        D("dues_" + slug, g, dues(g, **ch), what, bad(token))
    D("consent_replaces_number", A("broker"), consent(replaces=7), "replaces a number", bad("E_REPLACES"))
    D("consent_by_number", A("broker"), consent(by=7), "by a number", bad("E_BY"))


def build_misuse_more():
    sc, d, n = gbase(); sc.seat(40)
    good = sc.data()
    cover = {"act": "referral", "bps": 3000, "declaration": d, "inForce": d, "note": n, "segment": 0}

    def M(slug, note, fn, predicted=None):
        data = json.loads(json.dumps(good))
        fn(data)
        return case("verdict", [write("inputs", ("misuse_" if predicted is None else "form_") + slug, data)], note, predicted)
    pend = {"ok": True, "verdict": "pending", "cover": cover, "credited": "0", "due": "0"}
    M("seat_no_accepted", "seat.accepted absent", lambda x: x["seat"].pop("accepted"))
    M("status_active", "a status whose active is no boolean", lambda x: x["logs"]["statuses"].append({"emitter": A("a"), "blockNumber": 1, "logIndex": 9, "active": 1}))
    M("status_shares_position", "a status shares a publication's position", lambda x: x["logs"]["statuses"].append({"emitter": A("a"), "blockNumber": x["logs"]["publications"][0]["blockNumber"], "logIndex": x["logs"]["publications"][0]["logIndex"], "active": True}))
    M("declaration_shares_position", "a declaration shares a publication's position", lambda x: x["logs"]["declarations"].append({"emitter": A("a"), "blockNumber": x["logs"]["publications"][0]["blockNumber"], "logIndex": x["logs"]["publications"][0]["logIndex"], "to": A("b")}))
    M("accession_shares_position", "an accession shares a publication's position", lambda x: x["logs"]["accessions"].append({"emitter": A("a"), "blockNumber": x["logs"]["publications"][0]["blockNumber"], "logIndex": x["logs"]["publications"][0]["logIndex"], "holder": A("b"), "root": A("b")}))
    M("publisher_member_beyond", "a member beyond the one inside publisher is ignored", lambda x: x["publisher"].__setitem__("memo", 1), pend)
    M("document_hex_upper", "uppercase digits in a publication's document are the transport's", lambda x: x["logs"]["publications"][0].__setitem__("document", "0x" + x["logs"]["publications"][0]["document"][2:].upper()), pend)
    M("judge_null", "a judge member that is null is no audit input", lambda x: x.__setitem__("publisher", {"judge": None}), {"ok": False, "reason": "NO_LABEL"})
    M("judge_string", "a judge member that is a string is no audit input", lambda x: x.__setitem__("publisher", {"judge": "root"}), {"ok": False, "reason": "NO_LABEL"})
    M("judge_array", "a judge member that is an array is no audit input", lambda x: x.__setitem__("publisher", {"judge": []}), {"ok": False, "reason": "NO_LABEL"})
    sc, d, n = gbase(); sc.seat(40); inst(sc, [(A("broker"), 3000)])
    p = predict(sc)
    data = json.loads(json.dumps(sc.data())); data["split"]["terms"]["fixed"][0]["memo"] = "x"
    case("verdict", [write("inputs", "form_fixed_row_member", data)], "a member beyond the two in a row of fixed is ignored", p)
    sc, d, n = gbase(); sc.seat(40); inst(sc, [(A("broker"), 30000)])
    case("verdict", [write("inputs", "form_fixed_bps_large", sc.data())], "a bps above 10000 in a row of fixed is in form and equals no table", predict(sc))
    sc, d, n = gbase(); sc.seat(40); inst(sc, [(ZERO, 3000)])
    case("verdict", [write("inputs", "form_fixed_payee_zero", sc.data())], "the zero address in a row of fixed is in form and equals no table", predict(sc))
    ok_in = [c["path"] for c in MANIFEST if c["path"].endswith("guild_registered.json")][0]
    MANIFEST.append({"argv": ["verdict", ok_in, ok_in], "path": "(verdict with two arguments)", "note": "an argument beyond the list", "predicted": None})
    ok_list = [c["path"] for c in MANIFEST if c["path"].endswith("single_0.json")][0]
    MANIFEST.append({"argv": ["overall", ok_list, ok_list], "path": "(overall with two arguments)", "note": "an argument beyond the list", "predicted": None})


# --------------------------------------------------------------------------
# witnesses: one input for each misreading the corpus must tell apart
# --------------------------------------------------------------------------

def path_of(slug):
    hits = [c["path"] for c in MANIFEST if re.match(r"^inputs/i\d{4}_%s\.json$" % re.escape(slug), c["path"])]
    assert len(hits) == 1, (slug, hits)
    return hits[0]


def build_witness():
    """Rules that do not turn on the carrier are built once and shown for a
    guild and for a judge; the rest are a guild's or a judge's own."""
    br, tr, cl, w = A("broker"), A("treasury"), A("client"), A("wallet")
    k0, k1 = A("guild"), A("guild2")
    low = sched((1000, None))
    S2, S3 = kaddr("judge2"), kaddr("judge3")
    RAD, OOS = "registered-as-declared", "out-of-scope"
    succ = lambda to="judge2": {"to": kaddr(to), "kind": "keyrotation", "effective": T0, "statement_md": "a new key"}
    nd = lambda d, **k: client(declaration=d, client=cl, **k)

    def wallet(sc):
        sc.seatd["payout"] = w
        sc.terms([])

    def absent(sc):
        sc.splitd = {"codeHash": EMPTY_HASH, "terms": None}

    def start(judge):
        sc = Sc(judge=judge)
        if judge:
            sc.amanah()
        else:
            sc.covenant()
        return sc

    def both(slug, text, build, expect, reason=None):
        """`build` under each carrier; it returns the cover members the
        answer must show.  The guild's case first, then the judge's."""
        out = []
        for judge in (False, True):
            sc = start(judge)
            more = build(sc) or {}
            out.append(V(("both_judge_" if judge else "both_guild_") + slug, sc,
                         ("a judge: " if judge else "a guild: ") + text, expect, reason, **more))
        return out

    # ---- s6.2 under both carriers ----
    def s_ok(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
        sc.consent(26, d, d2); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    i_ok = both("consent_broker", "a replacement the broker of the replaced version consented to", s_ok, RAD)

    def s_stranger(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
        sc.consent(26, d, d2, emitter=A("stranger")); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d}
    o = both("consent_stranger", "a replacement with a stranger's consent replaces nothing", s_stranger, "broken")
    bound("s6.2 the consent's emitter is the broker of the replaced version, under a judge", i_ok[1], o[1])

    def s_other(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
        sc.consent(26, H32(), d2); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d}
    o = both("consent_names_another", "the consent names another declaration as the replaced one", s_other, "broken")
    bound("s6.2 the consent's replaces is the replaced version's id, under a judge", i_ok[1], o[1])

    def s_by_other(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
        sc.consent(26, d, H32()); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d}
    o = both("consent_by_another", "the consent names another declaration as the new one", s_by_other, "broken")
    bound("s6.2 the consent's by is the candidate's id, under a judge", i_ok[1], o[1])

    def s_consents(first, second):
        def build(sc):
            d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
            sc.consent(second, d, d2); sc.consent(first, d, d2); sc.seat(40); inst(sc, [(br, 1000)])
            return {"inForce": d2 if first < 40 else d}
        return build
    i = both("consent_earliest", "two consents to one replacement, the earlier before the seat: the earliest decides", s_consents(30, 45), RAD)
    o = both("consent_both_after_seat", "two consents to one replacement, both after the seat: the new version is in force for no seat seated before", s_consents(45, 50), RAD)
    bound("s6.2 a candidate's effective position takes its earliest consent", i[0], o[0])
    bound("s6.2 a candidate's effective position takes its earliest consent, under a judge", i[1], o[1])

    def s_candidates(a_block):
        def build(sc):
            d = sc.ref(20); sc.note(22, d)
            da = sc.ref(a_block, replaces=d, schedule=low); db = sc.ref(28, replaces=d, schedule=sched((500, None)))
            sc.consent(26, d, da); sc.consent(30, d, db); sc.seat(50); inst(sc, [(br, 500)])
            return {"inForce": db if a_block > 30 else da}
        return build
    i = both("candidates_least_effective", "two candidates: the one consented to first is placed last; the other, of the lesser effective position, replaces", s_candidates(40), RAD)
    o = both("candidates_first_consented_wins", "two candidates: the one consented to first is also placed first and replaces; the other's table is no destination", s_candidates(27), "broken")
    bound("s6.2 among the candidates the one of least effective position replaces", i[0], o[0])
    bound("s6.2 among the candidates the one of least effective position replaces, under a judge", i[1], o[1])

    def s_names_nothing(sc):
        sc.ref(20); dx = sc.ref(24, replaces=H32(), schedule=low); sc.note(30, dx); sc.seat(40)
    both("replacement_names_nothing_noted", "a declaration whose replaces names no declaration, and a note that names it: it stands nowhere and covers nothing", s_names_nothing, OOS)

    def s_consent_first(sc):
        d = sc.ref(20); d2 = sc.ref(24, replaces=d, schedule=low); sc.consent(10, d, d2); sc.note(22, d)
        sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    both("consent_before_both", "the consent lies before both declarations", s_consent_first, RAD)

    def s_broker_moved(consenter):
        def build(sc):
            d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low)
            sc.declare(25, br, A("bnew")); sc.accede(26, br, A("bnew"), br)
            sc.consent(28, d, d2, emitter=consenter); sc.seat(40); inst(sc, [(br, 1000)])
            return {"inForce": d2 if consenter == br else d}
        return build
    i = both("broker_moved_declared_address_consents", "the broker moved its key on the succession book; the declared address consents all the same", s_broker_moved(br), RAD)
    o = both("broker_moved_new_key_consents", "the broker moved its key on the succession book; its new key's consent is none", s_broker_moved(A("bnew")), "broken")
    bound("s5.3 a consent is read from the address that published it and through no record", i[0], o[0])

    # ---- s7, s9 under both carriers ----
    def s_later(consented):
        def build(sc):
            d = sc.ref(20); sc.note(22, d); d2 = sc.ref(50, replaces=d, schedule=low)
            if consented:
                sc.consent(51, d, d2)
            sc.seat(40); inst(sc, [(br, 1000)])
            return {"inForce": d}
        return build
    i = both("later_version_after_seat", "a version that came to stand after the seat was seated is a destination", s_later(True), RAD)
    o = both("later_version_unconsented", "a later declaration nobody consented to is no destination", s_later(False), "broken")
    bound("s9.1 a later version of the line is a destination, under a judge", i[1], o[1])

    def s_later_second_segment(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(5000, replaces=d, schedule=sched((800, 1), (700, None))); sc.consent(5001, d, d2)
        sc.seat(40, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 700)])
        return {"inForce": d}
    both("later_version_second_segment", "a later version's second segment, by the note's own elapsed time", s_later_second_segment, RAD)

    def s_note_seat_block(sc):
        d = sc.ref(20); sc.note(40, d); sc.seat(40)
    o = both("note_in_seat_block", "the note lies in the seat's own block", s_note_seat_block, OOS)
    bound("s7.1 the note's block is before the seat's, under a judge", V_OK["judge"], o[1])

    def s_before_period(sc):
        d = sc.ref(20, **{"from": ts_of(31), "until": ts_of(90)}); sc.note(30, d); sc.seat(40)
    both("note_before_period", "the note's time lies before the period of the declaration it names", s_before_period, OOS)

    def s_other_chain(sc):
        d = sc.ref(20, chainId=9); sc.note(30, d); sc.seat(40)
    both("declaration_governs_another_chain", "the declaration governs another chain and is placed on this one", s_other_chain, OOS)

    def s_seventh(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, parties=[A("p%d" % k) for k in range(6)] + [cl]); inst(sc, [(br, 3000)])
    both("client_seventh_party", "the noted client is the seventh party", s_seventh, RAD)

    def s_rest_broker(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)], rest=br)
    both("rest_payee_is_broker", "the rest payee is the broker: the rest is no part of the destination", s_rest_broker, RAD)

    # ---- s10.1 under both carriers ----
    def s_unaccepted(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, accepted=0); wallet(sc)
    o_un = both("unaccepted_elsewhere", "registered elsewhere while the judge has not accepted the seat", s_unaccepted, "undetermined", "NOT_ACCEPTED")

    def s_accepted_later(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, accepted=ts_of(60)); wallet(sc)
    i = both("accepted_after_seating", "registered elsewhere; the judge accepted after the seat was seated, and that is acceptance", s_accepted_later, "broken")
    bound("s10.1 step 7 asks whether accepted is zero and nothing of when", i[0], o_un[0])
    bound("s10.1 step 7 asks whether accepted is zero and nothing of when, under a judge", i[1], o_un[1])

    def s_earlier(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, others=[3]); wallet(sc)
    o = both("earlier_seat", "registered elsewhere with an earlier seat of the judge on the deployment", s_earlier, "undetermined", "EARLIER_SEAT")
    bound("s10.1 step 8, under a judge", i[1], o[1])

    def s_unaccepted_earlier(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, others=[3], accepted=0); wallet(sc)
    o2 = both("unaccepted_and_earlier_seat", "unaccepted and with an earlier seat: the acceptance is asked first", s_unaccepted_earlier, "undetermined", "NOT_ACCEPTED")
    bound("s10.1 step 7 is decided before step 8", o2[0], o[0])

    def s_unaccepted_absent(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, payout=A("instance"), accepted=0); absent(sc)
    i = both("unaccepted_standard_absent", "a table to meet, the standard absent, the seat unaccepted: the split's reading comes first", s_unaccepted_absent, "undetermined", "SPLIT_ABSENT")

    def s_unaccepted_address(sc):
        d = sc.ref(20, split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.note(30, d); sc.seat(40, accepted=0); wallet(sc); absent(sc)
    o = both("unaccepted_address_destination", "a declaration to an address, registered elsewhere, unaccepted, the standard absent: no table to meet, so the acceptance decides", s_unaccepted_address, "undetermined", "NOT_ACCEPTED")
    bound("s10.1 step 6 is decided before step 7, and only where some destination is a table", i[0], o[0])

    def s_addr_broken(sc):
        d = sc.ref(20, split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.note(22, d)
        sc.seat(40, payout=w); absent(sc)
    i = both("address_elsewhere_standard_absent", "a declaration to an address, registered elsewhere, on a chain without the standard", s_addr_broken, "broken")

    def s_addr_then_split(sc):
        d = sc.ref(20, split=DROP, payout=A("vault"), schedule=sched((2000, None))); sc.note(22, d)
        d2 = sc.ref(44, replaces=d, schedule=low); sc.consent(45, d, d2)
        sc.seat(40, payout=w); absent(sc)
        return {"inForce": d}
    o = both("address_then_split_version_standard_absent", "the same, and the broker consented to a later version that names a split: the standard's absence now decides", s_addr_then_split, "undetermined", "SPLIT_ABSENT")
    bound("s10.2 a consent to a split version on a chain without the standard moves broken to undetermined", o[0], i[0])

    def s_mixed_absent(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(44, replaces=d, split=DROP, payout=A("vault"), schedule=low); sc.consent(45, d, d2)
        sc.seat(40, payout=w); absent(sc)
        return {"inForce": d}
    both("table_and_address_standard_absent", "one destination a table, another an address, registered to neither, the standard absent", s_mixed_absent, "undetermined", "SPLIT_ABSENT")

    # ---- a guild's own: s5.1 ----
    sc = start(False); d = sc.ref(20); sc.pub(A("stranger"), 30, dict(nd(d), kind=KIND, guild=k0, issued=T0)); sc.gdoc(45, nd(d)); sc.seat(40)
    o = V("guild_stranger_same_bytes_first", sc, "a stranger publishes the note's bytes before the seat and the guild after it: the stranger's publication places nothing", OOS)
    bound("s5.1 a publication of the same bytes that is not the guild's places nothing", V_OK["guild"], o)
    sc = start(False); dd = referral(k0); d = kec(jbytes(dd)); sc.gdoc(20, nd(d), idx=2); sc.gdoc(20, nd(d), idx=0); sc.gdoc(20, dd, idx=1); sc.seat(40)
    V("guild_note_twice_around_declaration", sc, "the note is published twice in the declaration's block, before it and after it: its position is the earlier, before the declaration stands", OOS)
    sc = start(False); du = dues(k1); wd = kec(jbytes(du))
    sc.pub(k0, 9, du); sc.model(wd, (9, 0), "dues", du, ok=False); sc.declare(10, k0, k1); sc.accede(11, k0, k1, k0); sc.pub(k1, 20, du); sc.seat(40)
    V("guild_dues_two_keys_unread_first", sc, "one dues declaration from two keys in turn: at its position it names another guild and does not read, and it stands in the place", OOS)
    # the book's records before the publication's position, and none after it in its block
    sc = start(False); d = sc.ref(20); sc.declare(25, k0, k1); sc.gdoc(30, nd(d), idx=1); sc.accede(30, k0, k1, k0, idx=2); sc.seat(40); wallet(sc)
    i = V("guild_accession_after_note_in_block", sc, "the old key's note and the accession share a block, the note first: the old key is in office at the note", "broken")
    sc = start(False); d = sc.ref(20); sc.declare(25, k0, k1); sc.accede(30, k0, k1, k0, idx=0); sc.gdoc(30, nd(d), idx=1, model=False); sc.seat(40); wallet(sc)
    o = V("guild_accession_before_note_in_block", sc, "the old key's note and the accession share a block, the accession first: the old key has handed the record on", OOS)
    bound("s5.1 the book's records before the publication's position decide, within one block too", i, o)
    sc = Sc(); sc.declare(3, k0, k1); sc.accede(4, k0, k1, k0); sc.query = k1; sc.covenant(emitter=k1)
    d = sc.gdoc(20, referral(), emitter=k1); sc.gdoc(30, nd(d), emitter=k1); sc.seat(40); inst(sc, [(br, 3000)])
    V("guild_named_by_second_key_own_term", sc, "the guild named by its second key, everything published in that key's term", RAD)
    sc = start(False); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)]); sc.statuses.append({"emitter": k0, "blockNumber": 35, "logIndex": 0, "active": False})
    V("guild_retired_status", sc, "the guild has retired: no status is read", RAD)
    # ---- a guild's own: s5.5 ----
    sc = Sc(); sc.covenant(venues=None, quotes={"1:%s" % sc.code: None}); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("guild_quotes_key_null_value", sc, "a quotes key that names the deployment and carries null: the value is not read", RAD)
    sc = Sc(); sc.covenant(venues=[{"chainId": 1, "contract": A("a"), "codeHash": sc.code}, {"chainId": 1, "contract": A("b"), "codeHash": H32()}])
    d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)])
    V("guild_venues_first_of_two", sc, "the first of two venues elements names the deployment", RAD)
    # ---- a guild's own: s7 ----
    sc = start(False); d = sc.ref(20); sc.gdoc(40, nd(d), ts=ts_of(39)); sc.seat(40)
    V("guild_note_seat_block_earlier_time", sc, "a note in the seat's block that reports an earlier time: the block decides", OOS)
    sc = start(False); sc.gdoc(39, dues(k0)); sc.seat(40, ts=ts_of(39)); inst(sc, [(tr, 1000)])
    V("guild_dues_block_before_same_second", sc, "the dues declaration lies in the block before the seat's and in the same second", RAD, act="dues")
    sc = start(False); sc.gdoc(20, dues(k0)); sc.gdoc(25, dues(k0, issued=DROP, note_md="second"), ok=False); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_last_without_issued", sc, "the last dues declaration carries no issued: unread, it stands in the place", OOS)

    def junk_after_dues(slug, text, fn):
        sc = start(False); sc.gdoc(20, dues(k0)); fn(sc); sc.seat(40); inst(sc, [(tr, 1000)])
        V(slug, sc, text, RAD, act="dues")

    def bad_word(sc):
        sc.pub(k0, 25, dues(k0, bps=500)); sc.pubs[-1]["word"] = "0x" + "77" * 32
    junk_after_dues("guild_dues_then_wrong_word", "a later dues document whose word is not the keccak256 of its bytes is of no act and takes no place", bad_word)
    junk_after_dues("guild_dues_then_unreadable", "unreadable bytes after the dues declaration take no place",
                    lambda sc: sc.pub(k0, 25, None, raw=b'{"kind":"galeed.payout/1","act":"dues",'))
    junk_after_dues("guild_dues_then_no_act", "a document of the kind and of none of the four acts takes no place",
                    lambda sc: sc.pub(k0, 25, dues(k0, act="fees")))
    sc = start(False); d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low); sc.consent(25, d, d2, model=False); sc.pubs[-1]["word"] = "0x" + "77" * 32
    sc.seat(40); inst(sc, [(br, 1000)])
    V("guild_consent_wrong_word", sc, "a consent whose word is not the keccak256 of its bytes is no consent", "broken", inForce=d)
    sc = start(False); d = sc.ref(20); sc.note(30, d); sc.seat(40, parties=[A("seller")], judge=cl)
    V("guild_client_is_judge_no_party", sc, "the noted client is the seat's judge and no party", OOS)
    # ---- a guild's own: s9 ----
    sc = start(False); d = sc.ref(20, split={"guildPayee": br, "guildBps": 500}); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000), (br, 500)])
    V("guild_share_payee_is_broker", sc, "the guild's payee is the broker: two rows all the same", RAD)
    sc = start(False); d = sc.ref(20, split={"guildPayee": tr, "guildBps": 1000}); sc.note(30, d); sc.seat(40, credited=("10000", "0")); inst(sc, [(br, 3000), (tr, 1000)])
    V("guild_due_is_brokers_part", sc, "due is the broker's part alone where the guild has a share", RAD, due="3000")
    sc = start(False); sc.gdoc(20, dues(k0)); sc.gdoc(45, dues(k0, bps=500)); sc.seat(40); inst(sc, [(tr, 500)])
    V("guild_dues_registered_to_later_terms", sc, "registered to the terms of a dues declaration placed after the seat: no later one reaches it", "not-as-declared", act="dues", bps=1000)
    sc = start(False); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, [(br, 3000)] * 9)
    V("guild_fixed_nine_rows", sc, "nine rows in fixed: in form, and equal to no table", "broken")

    # ---- a judge's own: s5.2, the input at a record ----
    def new_key_note(succ_block, succ_ts=None, note_block=30, verdict="counted", chain=None):
        """The second key's note at `note_block`; the succession that names
        the key carried as given."""
        sc = start(True); d = sc.ref(20)
        es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ())
        en, nid = sc.entry_at(sc.seq + 1, sid, KIND, nd(d), k="judge2")
        sc.senders.append(S2)
        sc.anchor(es, succ_block, ts=succ_ts, verdict=verdict, chain=chain); sc.anchor(en, note_block, sender=S2)
        return sc, d, nid, sc.seq + 1
    sc, d, nid, seq = new_key_note(31, ts_of(30)); sc.seat(40)
    o = V("judge_succession_next_block_same_second", sc, "the succession is carried one block after the new key's note and in the same second: the input at the note's record ends with its block", OOS)
    bound("s5.2 the input at a record holds the chain's records up to its block, whatever second a later block reports", path_of("judge_succession_same_block"), o)
    sc, d, nid, seq = new_key_note(25, ts_of(33)); sc.model(nid, (30, seq, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_succession_lower_block_later_time", sc, "the succession lies in a lower block that reports a later time: the block decides", RAD, note=nid)
    sc, d, nid, seq = new_key_note(25, verdict="UNPROVEN"); sc.model(nid, (30, seq, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_succession_unproven_record", sc, "the succession is carried by an unproven record alone: it extends the lineage all the same (galeed/1 s7.4)", RAD, note=nid)
    # placed at the record, out of the ledger of the whole view
    sc = start(True); d = sc.ref(20)
    es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); en, nid = sc.entry_at(sc.seq + 1, sid, KIND, nd(d))
    sc.senders.append(S2); sc.anchor(en, 30); sc.anchor(es, 31, ts=ts_of(30)); sc.model(nid, (30, sc.seq + 1, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_placed_then_out_of_ledger", sc, "the old key signs past its own succession; its note is carried one block before the succession and in the same second: placed at its record, it stays placed", RAD, note=nid)
    bound("s5.2 an entry a record placed stays placed, whatever a later block does to the ledger", i, path_of("judge_retiring_second_later_seq"))
    # the old key's note carried by the new key
    sc = start(True); d = sc.ref(20)
    en, nid = sc.entry_at(sc.seq, sc.prev, KIND, nd(d)); es, sid = sc.entry_at(sc.seq + 1, nid, "succession", succ())
    sc.senders.append(S2); sc.anchor(es, 25); sc.anchor(en, 30, sender=S2); sc.model(nid, (30, sc.seq, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_old_keys_note_carried_by_new_key", sc, "the old key's note, signed before its succession, is carried by the new key after it", RAD, note=nid)
    # a key that had retired names no successor
    def two_successions(sc):
        s1, i1 = sc.entry_at(sc.seq, sc.prev, "succession", succ()); s2, i2 = sc.entry_at(sc.seq + 1, i1, "succession", succ("judge3"))
        sc.senders.extend([S2, S3]); sc.anchor(s1, 22); sc.anchor(s2, 24)
        return i2
    sc = start(True); d = sc.ref(20); i2 = two_successions(sc); en, nid = sc.entry_at(sc.seq + 2, i2, KIND, nd(d), k="judge3"); sc.anchor(en, 26, sender=S3); sc.seat(40); wallet(sc)
    V("judge_retired_key_names_no_successor", sc, "the first key hands on to a second and then names a third: retired, it names nobody, and the third key's note is no entry of the ledger", OOS)
    sc = start(True); d = sc.ref(20); sc.note(21, d); two_successions(sc); sc.seat(40, judge=S3); wallet(sc); sc.track = False
    V("judge_seated_key_named_by_retired_key", sc, "the seated address is a key a retired key named: it lies outside the lineage", OOS)
    sc = start(True); d = sc.ref(20); sc.note(22, d); sc.entry("succession", succ(), block=25); sc.entry("succession", succ("judge3"), block=26, k="judge2", sender=S2); sc.senders.extend([S2, S3])
    sc.seat(40, judge=S3); inst(sc, [(br, 3000)])
    V("judge_seated_third_key", sc, "the seated address is the third key of the ledger, by two successions", RAD)
    sc = start(True); d = sc.ref(20); sc.note(22, d); sc.entry("succession", succ(), block=60); sc.senders.append(S2); sc.seat(40, judge=S2); inst(sc, [(br, 3000)])
    V("judge_seated_key_joins_after_seat", sc, "the seated address joins the lineage after the seat: the view on the chain is taken whole", RAD)
    # bytes by an unproven record, the hash by a counted one
    sc = start(True); d = sc.ref(20); e, nid, seq = sc.entry(KIND, nd(d)); sc.anchor(e, 21, verdict="UNPROVEN"); sc.anchor(e, 25, carry=False); sc.seat(40); wallet(sc)
    V("judge_bytes_unproven_hash_counted", sc, "the note's bytes ride an unproven record and a counted record carries its hash alone: no ledger entry", OOS)
    # an entry of another kind
    sc = start(True); _e, d, _s = sc.entry("galeed.payout/2", referral(), block=20); sc.note(30, d); sc.seat(40)
    V("judge_declaration_entry_type_two", sc, "the declaration is an entry of type galeed.payout/2: no document of this law", OOS)
    # ---- a judge's own: s5.2, another chain's records are not read ----
    sc = start(True); d = sc.ref(20); n = sc.note(30, d); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.append(S2)
    sc.anchor(es, 3, chain=777, ts=1); sc.seat(40); wallet(sc)
    o = V("judge_succession_elsewhere_early", sc, "after the fact the judge carries a succession on another chain under a block time before everything here: nothing on this chain moves", "broken", note=n)
    sc = start(True); d = sc.ref(20); sc.jdoc(30, nd(d), model=False); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.append(S2)
    sc.anchor(es, 3); sc.seat(40); wallet(sc)
    i = V("judge_succession_here_early", sc, "the same succession carried on this chain before the declaration: the key had retired, and its later records are discarded", OOS)
    bound("s5.2 a record enters the chain's input iff its chainId is the chain: a succession", i, o)
    sc = start(True); d = sc.ref(20); n = sc.note(30, d)
    es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ())
    ed, did = sc.entry_at(sc.seq + 1, sid, KIND, referral(split=DROP, payout=w, schedule=sched((1, None))), k="judge2")
    en, nid = sc.entry_at(sc.seq + 2, did, KIND, client(declaration=did, client=cl), k="judge2")
    sc.senders.append(S2); sc.anchor(ed, 21, sender=S2); sc.anchor(en, 22, sender=S2); sc.anchor(es, 9, chain=10); sc.seat(40); wallet(sc)
    V("judge_second_key_planted_succession_elsewhere", sc, "a second key planted a declaration to the wallet and a note before the seat; the succession that names it is carried on another chain alone: the key is none of the ledger's here", "broken", note=n)
    sc, d, nid, seq = new_key_note(9000, ts_of(10), chain=2); sc.seat(40)
    o = V("judge_new_key_succession_elsewhere", sc, "the new key's note on this chain, its succession on another chain alone, earlier in time: no key of the ledger here", OOS)
    bound("s5.2 a key joins the lineage on the chain by a succession carried on the chain", path_of("judge_succession_carried_first"), o)
    sc = start(True); d = sc.ref(20); en, nid = sc.entry_at(sc.seq, sc.prev, KIND, nd(d)); es, sid = sc.entry_at(sc.seq + 1, nid, "succession", succ())
    sc.senders.append(S2); sc.anchor(es, 25, chain=2); sc.anchor(en, 30); sc.model(nid, (30, sc.seq, nid), "client", nd(d)); sc.seat(40); inst(sc, [(br, 3000)])
    i = V("judge_retired_elsewhere_in_office_here", sc, "the key's succession is carried on another chain alone: on this chain the key is in office, and its later note counts", RAD, note=nid)
    bound("s5.2 a key retires on the chain by a succession carried on the chain", i, path_of("judge_retired_key_record"))
    sc = start(True); d = sc.ref(20, schedule=sched((3000, 1), (2000, None))); e, nid, seq = sc.entry(KIND, nd(d), block=22, chain=2)
    sc.anchor(e, 30); sc.model(nid, (30, seq, nid), "client", nd(d)); sc.seat(40, ts=ts_of(22) + DAY); inst(sc, [(br, 3000)])
    V("judge_note_elsewhere_first_time_from_here", sc, "the note is carried on another chain first: its time is that of its record on this one", RAD, note=nid, segment=0)
    # ---- a judge's own: s5.4, the covenant entry is a ledger entry of the view on the chain ----
    def amanah_entry(sc, by=None):
        body = {"version": 1, "text_md": "I rule as follows.", "venues": [{"chainId": 1, "contract": A("anywhere"), "codeHash": sc.code}]}
        e, wd = sc.entry_at(sc.seq, sc.prev, "amanah", body, k=by)
        sc.seq += 1; sc.prev = wd; sc.word = wd
        return e
    sc = Sc(judge=True); e = amanah_entry(sc); sc.anchor(e, 2, verdict="UNPROVEN"); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    o = V("judge_amanah_unproven_only", sc, "the covenant entry's only record is unproven: no ledger entry", OOS)
    bound("s5.4 the covenant entry is a ledger entry of the view on the chain", V_OK["judge"], o)
    sc = Sc(judge=True); e = amanah_entry(sc); sc.anchor(e, 2, verdict="UNPROVEN"); sc.anchor(e, 3, carry=False); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("judge_amanah_bytes_unproven_hash_counted", sc, "the covenant entry's bytes ride an unproven record and a counted record carries its hash alone", OOS)
    sc = Sc(judge=True); e = amanah_entry(sc); sc.senders.append(A("anyone")); sc.anchor(e, 2, sender=A("anyone")); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("judge_amanah_stranger_record", sc, "the covenant entry is carried by a stranger's record alone", OOS)
    sc = Sc(judge=True); e = amanah_entry(sc); d = sc.ref(20); sc.note(21, d); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.append(S2)
    sc.anchor(es, 22); sc.anchor(e, 25); sc.seat(40); sc.track = False
    V("judge_amanah_carried_after_retiring", sc, "the old key carries its covenant entry after its succession was carried: the record is discarded", OOS)
    sc = Sc(judge=True); e = amanah_entry(sc, by="stranger"); sc.anchor(e, 2); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("judge_amanah_foreign_signer", sc, "the covenant entry is signed by a key outside the lineage and carried by the judge", OOS)
    # ---- a judge's own: s6.2, one block and one seq ----
    def twin_declarations(first_smaller):
        for t in range(600):
            sc = start(True)
            e1, d1 = sc.entry_at(sc.seq, sc.prev, KIND, referral(note_md="t%d" % t)); e2, d2 = sc.entry_at(sc.seq, sc.prev, KIND, referral(replaces=d1, schedule=low))
            if (d1 < d2) == first_smaller:
                seq = sc.seq; sc.seq += 1; sc.prev = d1
                sc.anchor(e1, 20); sc.anchor(e2, 20)
                sc.model(d1, (20, seq, d1), "referral", referral(note_md="t%d" % t)); sc.model(d2, (20, seq, d2), "referral", referral(replaces=d1, schedule=low))
                sc.consent(21, d1, d2); sc.note(30, d2); sc.seat(40); inst(sc, [(br, 1000)])
                return sc, d1, d2
        raise AssertionError("no twins drawn")
    sc, d1, d2 = twin_declarations(True)
    i = V("judge_twin_replacement_greater_id", sc, "a declaration and its replacement at one seq in one block, the replacement of the greater id: placed after what it names came to stand", RAD, inForce=d2)
    sc, d1, d2 = twin_declarations(False)
    o = V("judge_twin_replacement_lesser_id", sc, "a declaration and its replacement at one seq in one block, the replacement of the lesser id: placed before what it names, it replaces nothing", OOS)
    bound("s6.2 the replaced version's standing position is less than the candidate's position, by entry_id at one block and seq", i, o)
    sc = start(True); da = sc.ref(20); db = sc.ref(21, schedule=sched((500, None))); sc.jdoc(30, nd(da), ts=ts_of(35)); sc.jdoc(31, nd(db), ts=ts_of(33)); sc.seat(40); inst(sc, [(br, 3000)])
    V("judge_note_lower_block_later_time", sc, "two notes: the one of the lower block reports the later time and decides", RAD, declaration=da)

    # ---- documents and the input's form ----
    D("client_note_md_is_data", k0, client(k0, note_md=5), "note_md is no member of a client note's table: data", shown(client(k0), True))
    D("consent_note_md_is_data", br, consent(note_md=5), "note_md is no member of a consent's table: data", shown(consent(), False))
    D("dues_replaces_is_data", k0, dues(k0, replaces=5), "replaces is no member of a dues declaration's table: data", shown(dues(k0), True))
    D("dues_split_member_beyond", k0, dues(k0, split={"payee": tr, "memo": 1}), "a member beyond payee in a dues split: data", shown(dues(k0), True))
    D("referral_issued_zero", k0, referral(k0, issued=0), "issued zero is an int", shown(referral(k0, issued=0), True))
    D("referral_from_zero", k0, referral(k0, **{"from": 0}), "from zero is an int", shown(referral(k0, **{"from": 0}), True))
    D("kind_other_case", k0, referral(k0, kind="GALEED.payout/1"), "the kind in another case is another kind", bad("E_KIND"))
    sc = start(False); d = sc.ref(20); sc.note(30, d); sc.seat(40)
    for slug, v in (("seat_accepted_true", True), ("seat_accepted_null", None), ("seat_accepted_string", "1")):
        data = json.loads(json.dumps(sc.data())); data["seat"]["accepted"] = v
        case("verdict", [write("inputs", "misuse_" + slug, data)], "seat.accepted is %s: no int" % json.dumps(v), None)
    # ---- registered beside cases the corpus already carried ----
    bound("s6.2 the consent's replaces is the replaced version's id", i_ok[0], path_of("both_guild_consent_names_another"))
    bound("s6.2 the consent's by is the candidate's id", i_ok[0], path_of("both_guild_consent_by_another"))
    bound("s5.1 a document's position is the least among its publications", V_OK["guild"], path_of("guild_note_twice_around_declaration"))
    bound("s5.2 a record that is not counted places nothing", path_of("judge_bytes_then_hash"), path_of("judge_unproven_record_earlier"))

    # ---- s7.1, s7.3: which document decides ----
    def s_two_notes(first):
        def build(sc):
            d1 = sc.ref(20); d2 = sc.ref(21, schedule=sched((500, None)), note_md="second")
            sc.note(30 if first else 31, d1); sc.note(31 if first else 30, d2, until=T0 + 300 * DAY)
            sc.seat(40); inst(sc, [(br, 3000)])
            return {"declaration": d1 if first else d2}
        return build
    i = both("two_notes_first_decides", "two notes cover the seat: the one of least position decides, and the instance carries its table", s_two_notes(True), RAD)
    o = both("two_notes_other_first", "the same two notes in the other order: the other declaration decides, and the instance carries the wrong table", s_two_notes(False), "broken")
    bound("s7.1 where several notes cover the seat the one of least position decides", i[0], o[0])
    bound("s7.1 where several notes cover the seat the one of least position decides, under a judge", i[1], o[1])

    def two_dues(first_bps, second_bps):
        sc = start(False); sc.gdoc(20, dues(k0, bps=first_bps, note_md="first")); sc.gdoc(25, dues(k0, bps=second_bps, note_md="second")); sc.seat(40); inst(sc, [(tr, 500)])
        return sc
    i = V("guild_two_dues_last_decides", two_dues(1000, 500), "two dues declarations before the seat: the one of greatest position decides, and the instance carries its terms", RAD, act="dues", bps=500)
    o = V("guild_two_dues_other_last", two_dues(500, 1000), "the same two in the other order: the other decides, and the instance carries the earlier one's terms", "not-as-declared", act="dues", bps=1000)
    bound("s7.3 among the dues declarations before the seat the one of greatest position decides", i, o)

    # ---- s5.2: the bytes in the next block of the same second ----
    def hash_then_bytes_same_second(seat_block):
        sc = start(True); d = sc.ref(20); e, nid, seq = sc.entry(KIND, nd(d))
        sc.anchor(e, 30, carry=False); sc.anchor(e, 31, ts=ts_of(30)); sc.model(nid, (31, seq, nid), "client", nd(d), time=ts_of(30))
        sc.seat(seat_block, ts=ts_of(40)); inst(sc, [(br, 3000)])
        return sc, nid
    sc, nid = hash_then_bytes_same_second(32)
    i = V("judge_bytes_next_block_same_second_seat_after", sc, "a bare hash, then the bytes in the next block of the same second, the seat one block later: the bytes' record places the note", RAD, note=nid)
    sc, nid = hash_then_bytes_same_second(31)
    o = V("judge_bytes_next_block_same_second_seat_there", sc, "the same, the seat in the block of the bytes: the note lies in the seat's own block", OOS)
    bound("s5.2 the record that places an entry is the first whose block holds the bytes, whatever second the blocks share", i, o)

    # ---- s5.2: the first placing record by (blockNumber, tx), where one block reports two times ----
    def two_times(lesser_tx_late):
        sc = start(True); d = sc.ref(20); e, nid, seq = sc.entry(KIND, nd(d))
        sc.anchor(e, 30, ts=ts_of(30)); sc.anchor(e, 30, ts=ts_of(30) + 2 * DAY)
        a, b = sc.anch[-2:]
        lo, hi = sorted((a["tx"], b["tx"]))
        a["tx"], b["tx"] = (hi, lo) if lesser_tx_late else (lo, hi)
        t = ts_of(30) + 2 * DAY if lesser_tx_late else ts_of(30)
        sc.model(nid, (30, seq, nid), "client", nd(d), time=t)
        sc.seat(40, ts=ts_of(30) + DAY); inst(sc, [(br, 3000)])
        return sc, nid
    sc, nid = two_times(False)
    i = V("judge_two_times_lesser_tx_early", sc, "two records of the note in one block report two times; the record of the lesser tx reports the earlier, before the seat's", RAD, note=nid)
    sc, nid = two_times(True)
    o = V("judge_two_times_lesser_tx_late", sc, "two records of the note in one block report two times; the record of the lesser tx reports the later, after the seat's", OOS)
    bound("s5.2 the document's time is that of the first placing record, ascending by block and then by tx bytewise", i, o)

    bound("s5.4 the covenant is a publication of the guild's", V_OK["guild"], path_of("track_covenant_stranger"))
    bound("s5.4 the covenant's guild is the address that published it", V_OK["guild"], path_of("track_covenant_guild_mismatch"))
    bound("s5.4 the covenant's chainId is the chain", V_OK["guild"], path_of("track_covenant_chain"))

    # ---- s5.2: the placing record is one of the entry's records ----
    def two_records(first):
        """One block: by the lesser tx a record of the note's hash reporting
        a time before the seat's, and by the greater tx the judge's counted
        record with the bytes, reporting a time after it."""
        sc = start(True); d = sc.ref(20); e, nid, seq = sc.entry(KIND, nd(d))
        if first == "stranger":
            sc.senders.append(A("anyone")); sc.anchor(e, 30, ts=ts_of(30), sender=A("anyone"))
        elif first == "unproven":
            sc.anchor(e, 30, ts=ts_of(30), verdict="UNPROVEN")
        else:
            sc.anchor(e, 30, ts=ts_of(30), carry=False)
        sc.anchor(e, 30, ts=ts_of(30) + 2 * DAY)
        a, b = sc.anch[-2:]
        a["tx"], b["tx"] = sorted((a["tx"], b["tx"]))
        sc.model(nid, (30, seq, nid), "client", nd(d), time=ts_of(30) if first == "hash" else ts_of(30) + 2 * DAY)
        sc.seat(40, ts=ts_of(30) + DAY); inst(sc, [(br, 3000)])
        return sc, nid
    sc, nid = two_records("hash")
    i = V("judge_first_record_bare_hash_same_block", sc, "one block, two times: the lesser tx carries the hash alone and is one of the note's records; its time is the note's", RAD, note=nid)
    sc, nid = two_records("stranger")
    o = V("judge_first_record_stranger_same_block", sc, "one block, two times: the lesser tx is a stranger's record and none of the note's; the judge's own record places it, after the seat's time", OOS)
    bound("s5.2 the placing record is one of the entry's records: a stranger's is none", i, o)
    sc, nid = two_records("unproven")
    o = V("judge_first_record_unproven_same_block", sc, "one block, two times: the lesser tx is an unproven record and none of the note's", OOS)
    bound("s5.2 the placing record is one of the entry's records: an unproven one is none", i, o)

    # ---- s6.2: least effective position, where the first placed is consented to last ----
    def s_candidates_b(sc):
        d = sc.ref(20); sc.note(22, d)
        da = sc.ref(24, replaces=d, schedule=low); db = sc.ref(28, replaces=d, schedule=sched((500, None)))
        sc.consent(45, d, da); sc.consent(30, d, db); sc.seat(50); inst(sc, [(br, 500)])
        return {"inForce": db}
    both("candidates_first_placed_consented_last", "two candidates: the one placed first is consented to last; the other, of the lesser effective position, replaces", s_candidates_b, RAD)

    # ---- s7.3: an unread dues declaration stands in the place, whatever makes it unread ----
    sc = start(False); sc.gdoc(20, dues(k0)); sc.gdoc(25, dues(k0, **{"from": T0 + 10, "until": T0 + 5}), ok=False); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_last_period_reversed", sc, "the last dues declaration's until lies before its from: unread, it stands in the place", OOS)

    # ---- s6.2: each replacement is consented to by the broker of the version it replaces ----
    b2 = A("broker2")

    def s_second_broker(consenter):
        def build(sc):
            d1 = sc.ref(20); sc.note(22, d1)
            d2 = sc.ref(24, replaces=d1, broker=b2, schedule=low); sc.consent(25, d1, d2)
            d3 = sc.ref(28, replaces=d2, broker=b2, schedule=sched((500, None))); sc.consent(29, d2, d3, emitter=consenter)
            sc.seat(40); inst(sc, [(b2, 500)])
            return {"inForce": d3 if consenter == b2 else d2}
        return build
    i = both("second_replacement_second_broker", "a line whose second version names another broker: that broker consents to the third", s_second_broker(b2), RAD)
    o = both("second_replacement_first_broker", "the same, and the line's first broker consents to the third version: no consent of the version replaced", s_second_broker(br), "broken")
    bound("s6.2 the consent comes from the broker of the version replaced, the line's first broker or not", i[0], o[0])

    # ---- s7.1: the segment is the version in force's ----
    def s_segment(named_finite):
        def build(sc):
            d1 = sc.ref(20, schedule=sched((3000, 1)) if named_finite else sched((3000, None))); sc.note(22, d1)
            d2 = sc.ref(24, replaces=d1, schedule=sched((1000, None)) if named_finite else sched((1000, 1))); sc.consent(25, d1, d2)
            sc.seat(40, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
            return {"inForce": d2} if named_finite else {}
        return build
    i = both("segment_under_version_in_force", "the named version's schedule has ended for the seat and the version in force's has not: the note covers", s_segment(True), RAD)
    o = both("no_segment_under_version_in_force", "the named version's schedule is open and the version in force's has ended for the seat: no note covers", s_segment(False), OOS)
    bound("s7.1 the seat's segment is taken under the version in force", i[0], o[0])
    bound("s7.1 the seat's segment is taken under the version in force, under a judge", i[1], o[1])

    # ---- s7.3: only a document of act dues stands in the dues' place ----
    sc = start(False); sc.gdoc(20, dues(k0)); sc.gdoc(25, referral(schedule=sched((0, None))), ok=False); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_then_unread_referral", sc, "an unread referral declaration after the dues declaration takes no place among the dues", RAD, act="dues")
    sc = start(False); sc.gdoc(20, dues(k0)); sc.gdoc(25, client(declaration="0x12", client=cl), ok=False); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_then_unread_client", sc, "an unread client note after the dues declaration takes no place among the dues", RAD, act="dues")

    # ---- s10.1 step 6: the code's reading, then the code, then the terms' reading ----
    def s_split(code, reason):
        def build(sc):
            d = sc.ref(20); sc.note(30, d); sc.seat(40, payout=A("instance")); sc.splitd = {"codeHash": code, "terms": None}
        return build
    both("split_code_and_terms_unread", "the code at the standard's address unread and the terms unread: the code's reading is asked first", s_split(None, "SPLIT_UNREAD"), "undetermined", "SPLIT_UNREAD")
    both("split_code_absent_terms_unread", "no code at the standard's address and the terms unread: the standard's absence is decided before the terms' reading", s_split(EMPTY_HASH, "SPLIT_ABSENT"), "undetermined", "SPLIT_ABSENT")
    both("split_code_standard_terms_unread", "the standard on the chain and the terms unread", s_split(STD_HASH, "SPLIT_UNREAD"), "undetermined", "SPLIT_UNREAD")

    # ======== round 3 ========
    def raw(slug, text, sc, mutate, predicted):
        """A case whose input is `sc`'s with `mutate` applied to the data."""
        data = json.loads(json.dumps(sc.data()))
        mutate(data)
        return case("verdict", [write("inputs", slug, data)], text, predicted)

    def jo(slug, text, build, expect, reason=None):
        """`build` in a judge's ledger alone: the guild's side of the rule has its cases above."""
        sc = start(True)
        more = build(sc) or {}
        return V("judge_" + slug, sc, "a judge: " + text, expect, reason, **more)

    def docp(slug):
        hits = [c["path"] for c in MANIFEST if re.match(r"^docs/d\d{4}_%s\.json$" % re.escape(slug), c["path"])]
        assert len(hits) >= 1, slug
        return hits[0]
    R3 = [(br, 3000)]
    vault = A("vault")
    mig = {"spec": "galeed/2", "statement_md": "I move."}

    # ---- s2.2: the judge member is tested whole ----
    def judge_base():
        sc = start(True); d = sc.ref(20); n = sc.note(30, d); sc.seat(40); inst(sc, R3)
        return sc, n
    sc, n = judge_base(); good = predict(sc)
    nolabel = {"ok": False, "reason": "NO_LABEL"}

    def add_chain(x):
        q = x["publisher"]["judge"]
        q["basis"]["chains"].append(dict(q["basis"]["chains"][0], chainId=2))
        return q

    def elsewhere_good(x):
        q = add_chain(x); q["anchors"].append(dict(q["anchors"][-1], chainId=2))
    i = raw("judge_elsewhere_well_formed", "a well-formed record of another chain rides in the input: not read", sc, elsewhere_good, good)

    def elsewhere_unreached(x):
        q = x["publisher"]["judge"]; q["anchors"].append(dict(q["anchors"][-1], chainId=99))
    o = raw("judge_elsewhere_out_of_reach", "a record of another chain that the basis does not reach: the judge member, whole, is no audit input", sc, elsewhere_unreached, nolabel)
    bound("s2.2 the judge member is an audit input whole, the records of other chains among it", i, o)

    def elsewhere_two_times(x):
        q = add_chain(x); r = dict(q["anchors"][-1], chainId=2); q["anchors"] += [r, dict(r, blockTimestamp=r["blockTimestamp"] + 1)]
    raw("judge_elsewhere_two_records_disagree", "two records of another chain at one key that differ in their block time: no audit input", sc, elsewhere_two_times, nolabel)

    def elsewhere_wrong_bytes(x):
        q = add_chain(x); q["anchors"].append(dict(q["anchors"][-1], chainId=2, entry=q["anchors"][0]["entry"]))
    raw("judge_elsewhere_hash_not_the_bytes", "a record of another chain whose bytes are not its hash's: no audit input", sc, elsewhere_wrong_bytes, nolabel)

    def all_elsewhere(with_chain):
        def f(x):
            q = x["publisher"]["judge"]
            if with_chain:
                add_chain(x)
            else:
                q["basis"]["chains"][0]["chainId"] = 2
            for a in q["anchors"]:
                a["chainId"] = 2
        return f
    raw("judge_every_record_elsewhere", "the basis covers the chain and every record lies on another: a view of the root alone, and a verdict", sc, all_elsewhere(True), p_answer("out-of-scope"))
    raw("judge_basis_without_the_chain", "the basis and every record are another chain's: a view of the root alone, and a verdict", sc, all_elsewhere(False), p_answer("out-of-scope"))
    raw("form_judge_member_beyond", "the judge member carries a member beyond its three: ignored", sc, lambda x: x["publisher"]["judge"].__setitem__("label", "mine"), good)
    raw("form_judge_record_twice", "the anchor set lists one record twice: one record", sc, lambda x: x["publisher"]["judge"]["anchors"].append(x["publisher"]["judge"]["anchors"][-1]), good)

    def no_input_and_bad_seat(x):
        x["publisher"]["judge"] = 7; x["seat"]["blockNumber"] = "40"
    raw("misuse_judge_no_input_and_seat_out_of_form", "the judge member is no audit input and seat.blockNumber is a string: the input's form is tested first", sc, no_input_and_bad_seat, None)
    raw("misuse_seat_block_number_true", "seat.blockNumber is true: no int", sc, lambda x: x["seat"].__setitem__("blockNumber", True), None)

    # ---- s5.2, s5.4: another chain, in the places round 2 left ----
    sc = Sc(judge=True); e = amanah_entry(sc); sc.anchor(e, 2, carry=False); sc.anchor(e, 2, chain=2); d = sc.ref(20); sc.note(30, d); sc.seat(40); sc.track = False
    V("judge_amanah_hash_here_bytes_elsewhere", sc, "the covenant entry's hash is on this chain and its bytes on another alone", OOS)
    sc = Sc(judge=True, chain=5); sc.amanah(); d = sc.ref(20); n = sc.note(30, d); es, _sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.append(S2)
    sc.anchor(es, 3, chain=2, ts=1); sc.seat(40); wallet(sc)
    V("judge_succession_on_lower_chain_id", sc, "on chain 5: a succession carried on chain 2, of the lower id, earlier than everything: not read", "broken", note=n)
    sc = start(True); d = sc.ref(20); sc.note(22, d); es, _sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.append(S2)
    sc.anchor(es, 25, chain=2); sc.seat(40, judge=S2); sc.track = False
    o = V("judge_seated_key_succession_elsewhere", sc, "the seated address is named by a succession carried on another chain alone: outside the lineage here", OOS)
    bound("s5.4 the seated address lies in the lineage of the view on the chain", path_of("judge_seated_key_joins_after_seat"), o)

    # ---- s5.2: what carries a succession, and what a migration does ----
    sc, d, nid, seq = new_key_note(25, verdict="VOID"); sc.model(nid, (30, seq, nid), "client", nd(d)); sc.seat(40); inst(sc, R3)
    V("judge_succession_void_record", sc, "the succession is carried by a void record alone: it extends the lineage all the same", RAD, note=nid)
    sc = start(True); d = sc.ref(20); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); en, nid = sc.entry_at(sc.seq + 1, sid, KIND, nd(d), k="judge2")
    sc.senders.extend([S2, A("anyone")]); sc.anchor(es, 25, sender=A("anyone")); sc.anchor(en, 30, sender=S2); sc.model(nid, (30, sc.seq + 1, nid), "client", nd(d)); sc.seat(40); inst(sc, R3)
    V("judge_succession_strangers_record", sc, "the succession is carried by a stranger's record alone: it extends the lineage all the same", RAD, note=nid)
    sc = start(True); d = sc.ref(20); sc.jdoc(30, nd(d), model=False); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.extend([S2, A("anyone")])
    sc.anchor(es, 25, sender=A("anyone")); sc.seat(40); wallet(sc)
    V("judge_succession_strangers_record_retires", sc, "a stranger carries the key's succession before the key's note: the key had retired at the note", OOS)
    sc = start(True); d = sc.ref(20); sc.entry("migration", mig, block=25); sc.jdoc(30, nd(d), model=False); sc.seat(40)
    o = V("judge_migration_then_note", sc, "the key carried a migration before its note: retired (galeed/1 s7.4)", OOS)
    bound("s5.2 a key that signed a carried migration has retired", V_OK["judge"], o)
    sc = start(True); d = sc.ref(20); es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); en, nid = sc.entry_at(sc.seq + 1, sid, KIND, nd(d))
    sc.senders.append(S2); sc.anchor(es, 25); sc.anchor(en, 30, sender=S2); sc.model(nid, (30, sc.seq + 1, nid), "client", nd(d)); sc.seat(40); inst(sc, R3)
    V("judge_old_key_signs_past_succession_new_key_carries", sc, "the old key signs a note past its own succession and the new key carries it: an entry of the ledger, whatever the audit finds in it", RAD, note=nid)
    sc = start(True); d = sc.ref(20); e, nid, seq = sc.entry(KIND, nd(d)); sc.anchor(e, 30, ts=ts_of(30), verdict="VOID"); sc.anchor(e, 30, ts=ts_of(30) + 2 * DAY)
    a, b = sc.anch[-2:]; a["tx"], b["tx"] = sorted((a["tx"], b["tx"]))
    sc.model(nid, (30, seq, nid), "client", nd(d), time=ts_of(30) + 2 * DAY); sc.seat(40, ts=ts_of(30) + DAY); inst(sc, R3)
    o = V("judge_first_record_void_same_block", sc, "one block, two times: the lesser tx is a void record and none of the note's", OOS)
    bound("s5.2 the placing record is one of the entry's records: a void one is none", path_of("judge_first_record_bare_hash_same_block"), o)

    # ---- s5.4: the view on the chain is taken whole, the retiring second in it ----
    def ousted(seat_judge, late=0):
        """The first key signs seq s to the third key and seq s+1 to the
        second; the later one is carried first, the earlier one two blocks
        on, in the same second or `late` seconds after it."""
        sc = start(True); d = sc.ref(20); s = sc.seq
        e1, i1 = sc.entry_at(s, sc.prev, "succession", succ("judge3")); e2, i2 = sc.entry_at(s + 1, i1, "succession", succ()); en, nid = sc.entry_at(s + 2, i2, KIND, nd(d), k="judge2")
        sc.senders.extend([S2, S3]); t = ts_of(30)
        sc.anchor(e2, 30, ts=t); sc.anchor(en, 31, ts=t, sender=S2); sc.anchor(e1, 32, ts=t + late)
        sc.model(nid, (31, s + 2, nid), "client", nd(d), time=t)
        sc.seat(40, judge=seat_judge); inst(sc, R3)
        return sc, nid
    sc, nid = ousted(None)
    V("judge_signer_joins_and_falls_out_note_stays", sc, "the note's signer joins the lineage in one block and falls out of it two blocks later in the same second: the note stays placed", RAD, note=nid)
    sc, nid = ousted(S3)
    i = V("judge_seated_key_named_at_retiring_seq", sc, "the seated address is the key named at the retiring seq: in the lineage of the view on the chain", RAD, note=nid)
    sc, nid = ousted(S2); sc.track = False
    o = V("judge_seated_key_named_past_retiring_seq", sc, "the seated address is the key named past the retiring seq in the retiring second: the view is taken whole, and the address is outside it", OOS)
    bound("s5.4 the lineage is that of the view on the chain taken whole: a key named past the retiring seq in the retiring second is outside it", i, o)
    sc, nid = ousted(S2, late=1)
    i = V("judge_seated_key_earlier_seq_succession_next_second", sc, "the same, the succession of the lower seq carried one second later: the first key had retired, it names nobody, and the seated key stays", RAD, note=nid)
    bound("s5.4 a succession carried in a later second than the key's retirement takes no key out of the lineage", i, o)

    def covenant_and_succession(covenant_first, succession_block):
        """The covenant entry and the first key's succession carried in one
        second; the covenant entry's seq below the succession's or above it."""
        sc = Sc(judge=True)
        body = {"version": 1, "text_md": "I rule as follows.", "venues": [{"chainId": 1, "contract": A("anywhere"), "codeHash": sc.code}]}
        if covenant_first:
            e, wd = sc.entry_at(sc.seq, sc.prev, "amanah", body); sc.seq += 1; sc.prev = wd; sc.word = wd
            d = sc.ref(20); sc.note(22, d)
            es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ())
        else:
            es, sid = sc.entry_at(sc.seq, sc.prev, "succession", succ())
            e, wd = sc.entry_at(sc.seq + 1, sid, "amanah", body); sc.seq += 2; sc.prev = wd; sc.word = wd
            d = sc.ref(20); sc.note(22, d)
            sc.track = False
        sc.senders.append(S2); sc.anchor(e, 30); sc.anchor(es, succession_block, ts=ts_of(30))
        sc.seat(40); wallet(sc)
        return sc
    i = V("judge_covenant_below_retiring_seq_next_block", covenant_and_succession(True, 31), "the covenant entry, of a seq below the succession's, and the succession one block later in the same second: the entry stays in the ledger", "broken")
    o = V("judge_covenant_past_retiring_seq_next_block", covenant_and_succession(False, 31), "the covenant entry, of a seq past the succession's, was in the ledger at its record and left it one block later in the same second", OOS)
    bound("s5.4 the covenant entry is a ledger entry of the view on the chain taken whole: one carried in the retiring second past the retiring seq is none", i, o)
    V("judge_covenant_below_retiring_seq_same_block", covenant_and_succession(True, 30), "the covenant entry, of a seq below the succession's, and the succession in one block", "broken")
    V("judge_covenant_past_retiring_seq_same_block", covenant_and_succession(False, 30), "the covenant entry, of a seq past the succession's, and the succession in one block", OOS)
    sc = Sc(judge=True); sc.entry("succession", succ(), block=2); sc.senders.append(S2); sc.jk = "judge2"; sc.amanah(block=3); d = sc.ref(20); n = sc.note(30, d)
    sc.seat(40, judge=S2); inst(sc, R3)
    V("judge_covenant_of_second_key", sc, "the covenant entry is the second key's", RAD, note=n)
    sc = start(True); wd = sc.word; e, wd2 = sc.entry_at(sc.seq, sc.prev, "amanah", {"version": 2, "text_md": "I rule otherwise.", "venues": [{"chainId": 1, "contract": A("anywhere"), "codeHash": sc.code}]})
    sc.seq += 1; sc.prev = wd2; sc.anchor(e, 10); d = sc.ref(20); n = sc.note(30, d); sc.seat(40, word=wd); inst(sc, R3)
    V("judge_word_names_first_of_two_covenants", sc, "the seat's word names the ledger's first covenant entry; a later one stands beside it", RAD, note=n)

    # ---- s6.2 in a judge's ledger: seq against position ----
    sc = start(True); s = sc.seq
    ev, vid = sc.entry_at(s + 2, sc.prev, KIND, referral()); en, nid = sc.entry_at(s + 1, sc.prev, KIND, nd(vid)); ed, did = sc.entry_at(s, sc.prev, KIND, referral(replaces=vid, schedule=low))
    sc.anchor(ev, 20); sc.anchor(ed, 24); sc.anchor(en, 24)
    sc.model(vid, (20, s + 2, vid), "referral", referral()); sc.model(did, (24, s, did), "referral", referral(replaces=vid, schedule=low)); sc.model(nid, (24, s + 1, nid), "client", nd(vid))
    sc.consent(24, vid, did); sc.seat(40)
    V("judge_replacement_lower_seq_note_between", sc, "the replacement carries a lower seq than the version it replaces, and the note, in the replacement's block, a seq between: placed after the replacement stood", OOS)

    def two_candidates_one_block(sc):
        d = sc.ref(20); sc.note(22, d); s = sc.seq
        for t in range(600):
            ra = referral(replaces=d, schedule=low, note_md="t%d" % t); rb = referral(replaces=d, schedule=sched((500, None)))
            ea, ia = sc.entry_at(s, sc.prev, KIND, ra); eb, ib = sc.entry_at(s + 1, ia, KIND, rb)
            if ia > ib:
                break
        else:
            raise AssertionError("no pair drawn")
        sc.anchor(eb, 24); sc.anchor(ea, 24)
        sc.model(ia, (24, s, ia), "referral", ra); sc.model(ib, (24, s + 1, ib), "referral", rb)
        sc.consent(30, d, ia); sc.consent(30, d, ib); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": ia}
    jo("candidates_one_effective_block_lesser_seq", "two candidates of one effective block: the lesser seq replaces", two_candidates_one_block, RAD)

    # ---- rules that do not turn on the carrier, in a judge's ledger ----
    def simple(seat=None, rows=R3, ref=None, note=None, after=None):
        def f(sc):
            d = sc.ref(20, **(ref or {})); sc.note(30, d, **(note or {})); sc.seat(40, **(seat or {}))
            if rows is not None:
                inst(sc, rows)
            if after:
                after(sc)
        return f
    jo("note_at_period_from", "the note at the period's from", simple(ref={"from": ts_of(30)}), RAD)
    jo("note_at_period_until", "the note at the period's until", simple(ref={"until": ts_of(30)}), RAD)

    def f(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low); sc.consent(40, d, d2); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d}
    jo("consent_in_seat_block", "the consent lies in the seat's own block: the first version is in force", f, RAD)

    def f(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low); sc.consent(25, d, d2); sc.seat(40); inst(sc, R3)
        return {"inForce": d2}
    jo("registered_to_replaced_versions_table", "registered to the table of the version that was replaced before the seat", f, "broken")
    jo("other_seat_same_block", "another seat of the judge in the seat's own block", simple(seat={"others": [40]}, rows=[]), "undetermined", "EARLIER_SEAT")
    jo("other_seat_earlier_listed_second", "an earlier seat listed second among the others", simple(seat={"others": [90, 3]}, rows=[]), "undetermined", "EARLIER_SEAT")
    jo("other_seat_later", "another seat, later", simple(seat={"others": [41]}, rows=[]), "broken")

    def f(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low, **{"from": ts_of(35)}); sc.consent(25, d, d2); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    jo("version_in_force_period_after_note", "the period of the version in force opens after the note: the note's time is read against the version it names", f, RAD)
    adr = dict(split=DROP, payout=vault, schedule=low)

    def absent_after(sc):
        sc.splitd.update(codeHash=EMPTY_HASH, terms=None)
    jo("address_met_earlier_seat", "a declared address, met, with an earlier seat", simple(ref=adr, seat={"payout": vault, "others": [3]}, rows=None), RAD)
    jo("address_met_standard_absent", "a declared address, met, on a chain without the standard", simple(ref=adr, seat={"payout": vault}, rows=None, after=absent_after), RAD)

    def f(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(50, replaces=d, **adr); sc.consent(51, d, d2); sc.seat(40, payout=vault); absent_after(sc)
        return {"inForce": d}
    jo("table_and_address_address_met_standard_absent", "a table and an address to meet, the address met, the standard absent", f, RAD)

    def later(vs, until=DROP, pay=None):
        def f(sc):
            d = sc.ref(20); sc.note(22, d, **({} if until is DROP else {"until": until})); p = d
            for k, v in enumerate(vs):
                q = sc.ref(50 + 2 * k, replaces=p, **v); sc.consent(51 + 2 * k, p, q); p = q
            sc.seat(40, ts=ts_of(22) + 3 * DAY, payout=pay if isinstance(pay, str) else ZERO)
            if isinstance(pay, str):
                sc.terms([])
            else:
                inst(sc, pay)
            return {"inForce": d}
        return f
    sh = dict(schedule=sched((800, 1))); op = dict(schedule=sched((700, None)))
    jo("later_version_over_until_holds", "a later version whose schedule is over, the note's until holding", later([sh], until=ts_of(22) + 4 * DAY, pay=[(br, 800)]), RAD)
    jo("later_version_without_segment_then_one_with", "a later version under which the seat has no segment, then one under which it has", later([sh, op], pay=[(br, 700)]), RAD)
    jo("second_later_version", "the second later version's table", later([dict(schedule=sched((600, None))), op], pay=[(br, 700)]), RAD)
    jo("later_version_address_over", "a later version to an address whose schedule is over for the seat: no destination", later([dict(split=DROP, payout=vault, schedule=sched((800, 1)))], pay=vault), "broken")
    jo("later_version_other_broker", "a later version that names another broker: its table carries that broker", later([dict(broker=b2, schedule=low)], pay=[(b2, 1000)]), RAD)
    jo("registered_to_the_broker", "registered to the broker's own address where a table is declared", simple(seat={"payout": br}, rows=None, after=lambda sc: sc.terms([])), "broken")
    jo("declared_share_other_payee", "the declared share to another payee", simple(rows=[(A("x"), 3000)]), "broken")

    def f(sc):
        d = sc.ref(20); sc.note(21, d); d2 = sc.ref(22, replaces=d, schedule=low); d3 = sc.ref(24, replaces=d2, schedule=sched((500, None)))
        sc.consent(26, d, d2); sc.consent(27, d2, d3); sc.seat(40); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    jo("replacement_placed_before_its_target_stood", "a declaration placed after the one it names and before that one came to stand replaces nothing", f, RAD)

    def f(sc):
        d = sc.ref(20); sc.note(22, d); d2 = sc.ref(24, replaces=d, broker=b2, schedule=low); sc.consent(26, d, d2, emitter=b2); sc.seat(40); inst(sc, R3)
        return {"inForce": d}
    jo("consent_of_new_declarations_broker", "the consent comes from the broker the new declaration names: no consent", f, RAD)
    jo("table_met_other_code", "the table is met and the code at the standard's address is another", simple(after=lambda sc: sc.splitd.update(codeHash=EMPTY_HASH)), "undetermined", "SPLIT_ABSENT")
    jo("code_unread_terms_met", "the code unread, the terms read and met", simple(after=lambda sc: sc.splitd.update(codeHash=None)), "undetermined", "SPLIT_UNREAD")
    jo("accepted_is_one", "accepted is 1: not zero", simple(seat={"accepted": 1}, rows=[]), "broken")

    def line4(sc):
        d = sc.ref(20); sc.note(21, d); p = d
        for k, bps in enumerate((500, 600, 700)):
            q = sc.ref(22 + 2 * k, replaces=p, schedule=sched((bps, None))); sc.consent(23 + 2 * k, p, q); p = q
        sc.seat(40); inst(sc, [(br, 700)])
        return {"inForce": p}
    both("line_of_four_versions", "a line of four versions", line4, RAD)

    def twice(sc):
        d = sc.ref(20); sc.note(30, d); sc.seat(40, parties=[cl, cl]); inst(sc, R3)
    both("client_twice_among_parties", "the client stands twice among the parties", twice, RAD)

    # ---- a guild's own ----
    sc = start(False); sc.gdoc(20, dues(k0)); sc.pub(k0, 25, consent(replaces=H32(), by=H32())); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_then_own_consent", sc, "the guild publishes a consent after its dues declaration: no place among the dues", RAD, act="dues")
    sc = start(False); sc.gdoc(20, dues(k0)); sc.pub(k0, 25, consent(replaces="0x12")); sc.seat(40); inst(sc, [(tr, 1000)])
    V("guild_dues_then_own_unread_consent", sc, "the guild publishes a consent that does not read after its dues declaration: no place among the dues", RAD, act="dues")
    sc = Sc(); sc.covenant(venues=None, quotes={"1": "0x00", "1:%s" % sc.code: "0x00"}); d = sc.ref(20); sc.note(30, d); sc.seat(40); inst(sc, R3)
    V("guild_quotes_second_key_names", sc, "two quotes keys, the second names the deployment", RAD)
    sc = start(False); sc.gdoc(20, dues(k0)); sc.seat(40); inst(sc, [(tr, 1000), (A("member"), 9000)])
    V("guild_dues_instance_second_row", sc, "dues: the instance carries the declared row and a second", "not-as-declared", act="dues")
    sc = start(False); d = sc.ref(20, split=DROP, payout=A("member"), schedule=low); sc.note(30, d); sc.seat(40, payout=A("member"))
    V("guild_declared_address_is_the_judge", sc, "the declared address is the seated judge's own", RAD)
    sc = start(False); d = sc.ref(20, split=DROP, payout=STD_ADDR, schedule=low); sc.note(30, d); sc.seat(40, payout=STD_ADDR)
    V("guild_declared_address_is_the_standard", sc, "the declared address is the standard's own: an address like any other", RAD)
    sc = start(False); sc.gdoc(20, dues(k0, bps=1000, note_md="first"), idx=5); sc.gdoc(25, dues(k0, bps=500, note_md="second"), idx=0); sc.seat(40); inst(sc, [(tr, 500)])
    V("guild_two_dues_block_before_log_index", sc, "two dues declarations: the later block decides though the earlier carries the greater log index", RAD, act="dues", bps=500)
    D("referral_note_null", k0, referral(k0, note_md=None), "note_md is null", bad("E_NOTE"))
    D("referral_payout_null_beside_split", k0, referral(k0, payout=None), "payout is null beside a split", bad("E_TARGET"))
    B("referral_broker_zero_body", referral(broker=ZERO), "a judge's body whose broker is the zero address", bad("E_BROKER"))
    D("referral_two_segments_36500", k0, referral(k0, schedule=sched((3000, 36500), (1000, 36500))), "two segments of 36500 days each", shown(referral(k0, schedule=sched((3000, 36500), (1000, 36500))), True))

    # ---- boundaries the corpus carried cases for ----
    bound("s1 the zero address is no address", docp("referral_ok"), docp("referral_broker_zero"))
    bound("s3.1 only the last segment may lack days", docp("referral_ok"), docp("referral_schedule_inner_without_days"))
    bound("s3.1 one of split and payout is present", docp("referral_ok"), docp("referral_target_neither"))
    bound("s3.1 one of split and payout is absent", docp("referral_ok"), docp("referral_target_both"))
    bound("s3.1 guildPayee comes with guildBps", docp("referral_split_guild_share"), docp("referral_split_payee_alone"))
    bound("s3.1 guildBps comes with guildPayee", docp("referral_split_guild_share"), docp("referral_split_bps_alone"))
    bound("s5.5 a venues element's chainId is the chain", V_OK["guild"], path_of("venue_code_other_chain"))
    bound("s5.5 a venues element's codeHash is the deployment's", V_OK["guild"], path_of("venue_address_other_code"))
    bound("s5.5 a quotes key that names the chain alone names no deployment", path_of("venue_quote_code"), path_of("venue_quote_chain_alone"))
    bound("s5.5 the third part of a quotes key is a hex20", path_of("venue_quote_code_token"), path_of("venue_quote_token_bad"))
    bound("s9.2 a registered address is a declared address", path_of("address_needs_no_split"), path_of("address_other"))
    bound("s10.1 step 3: the payout was read", path_of("address_pending"), path_of("payout_unread"))
    bound("s10.1 step 4: a payout is registered", V_OK["guild"], path_of("address_pending"))
    bound("s10.1 step 6: the code at the standard's address was read", path_of("table_exact"), path_of("split_code_unread"))
    bound("s5.2 the entry's type is the kind", V_OK["judge"], path_of("judge_declaration_entry_type_two"))
    bound("s5.2 the entry's bytes are carried on the chain", path_of("judge_bytes_then_hash"), path_of("judge_hash_after_bytes_elsewhere"))

    # ---- s5.4: the lineage is the chain's, though the key retired earlier elsewhere ----
    sc = start(True); d = sc.ref(20); sc.note(22, d); s = sc.seq
    e3, i3 = sc.entry_at(s, sc.prev, "succession", succ("judge3")); e2, i2 = sc.entry_at(s + 1, i3, "succession", succ())
    sc.senders.extend([S2, S3]); sc.anchor(e3, 5, chain=3, ts=ts_of(5)); sc.anchor(e2, 25)
    sc.seat(40, judge=S2); wallet(sc)
    V("judge_seated_key_named_here_key_retired_elsewhere", sc, "the first key retired on another chain by an earlier succession, and names the seated key on this chain later: the lineage here is this chain's", "broken")

    # ======== round 4 ========
    # ---- s6.4: what has run out has run out ----
    def lapse(stood_late):
        """The named version's one day runs out one second after the
        replacement comes to stand, or in the second it does."""
        def build(sc):
            d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
            d2 = sc.ref(24, replaces=d1, schedule=sched((1000, None)))
            sc.consent(26, d1, d2, ts=sc.clock(22) + DAY - (0 if stood_late else 1))
            sc.seat(9000, ts=sc.clock(22) + 3 * DAY); inst(sc, [(br, 1000)])
            return {} if stood_late else {"inForce": d2}
        return build
    i = both("replaced_one_second_before_note_ran_out", "the replacement came to stand in the last second the note had a segment under the version it names: it takes that version's place", lapse(False), RAD)
    o = both("replaced_the_second_the_note_ran_out", "the replacement came to stand in the second the note ran out under the version it names: the note has run out, and no later version revives it", lapse(True), OOS)
    bound("s6.4 a later version takes the place of the one before it while the note has a segment under that one", i[0], o[0])
    bound("s6.4 a later version takes the place of the one before it while the note has a segment under that one, under a judge", i[1], o[1])

    def lapse_two_brokers(stood_late):
        """A second broker's declaration and note for the same client after
        the first note; the first declaration is then replaced by one to the
        wallet."""
        def build(sc):
            d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
            db = sc.ref(30, broker=b2, schedule=sched((2500, None)), note_md="second"); sc.note(31, db)
            d2 = sc.ref(32, replaces=d1, split=DROP, payout=w, schedule=sched((1, None)))
            sc.consent(33, d1, d2, ts=sc.clock(22) + DAY - (0 if stood_late else 1))
            sc.seat(9000, ts=sc.clock(22) + 3 * DAY); inst(sc, [(b2, 2500)])
            return {"declaration": db} if stood_late else {"declaration": d1, "inForce": d2}
        return build
    i = both("lapsed_note_later_brokers_note_decides", "the first note had run out when its declaration was replaced: no later version revives it, and the later broker's note decides", lapse_two_brokers(True), RAD)
    o = both("live_note_replaced_comes_first", "the first note had one second left when its declaration was replaced: it reads the new version and, of the least position, decides", lapse_two_brokers(False), "broken")
    bound("s6.4 a note that has run out is revived by no later version", i[0], o[0])
    bound("s6.4 a note that has run out is revived by no later version, under a judge", i[1], o[1])

    # ---- s6.2, s6.4: the standing time, the later steps of the walk, the note's until ----
    def at_times(sc, when):
        """Blocks whose block time the scenario fixes."""
        base = sc.clock
        sc.clock = lambda b: when[b] if b in when else base(b)

    def consent_then(sc, cblock, dblock, d1, cts=None, **kw):
        """The consent first, the replacement it names in a later block."""
        if sc.judge:
            d2 = sc.ref(dblock, replaces=d1, **kw); sc.consent(cblock, d1, d2, ts=cts)
            return d2
        dd = dict(referral(replaces=d1, **kw), kind=KIND, guild=sc.g, issued=T0)
        sc.consent(cblock, d1, kec(jbytes(dd)), ts=cts)
        return sc.gdoc(dblock, dd)

    def declared_late(ran_out):
        """The consent while the note ran; the new declaration one second
        before the named version's one day ends, or in the second it ends."""
        def build(sc):
            d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
            at_times(sc, {24: ts_of(22) + DAY - (0 if ran_out else 1)})
            d2 = consent_then(sc, 23, 24, d1, schedule=sched((1000, None)))
            sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
            return {} if ran_out else {"inForce": d2}
        return build
    i = both("consent_first_declared_one_second_before_note_ran_out", "the consent came first and the new declaration in the last second the note had a segment: the replacement stands at the declaration's time and takes the place", declared_late(False), RAD)
    o = both("consent_first_declared_the_second_the_note_ran_out", "the consent came first, while the note ran, and the new declaration in the second the note ran out: the replacement stands at the declaration's time, and the note has run out", declared_late(True), OOS)
    bound("s6.2 a replacement placed after its consent stands at its own time", i[0], o[0])
    bound("s6.2 a replacement placed after its consent stands at its own time, under a judge", i[1], o[1])

    def consented_twice(sc):
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=sched((1000, None)))
        sc.consent(26, d1, d2, ts=ts_of(22) + DAY - 1); sc.consent(27, d1, d2, ts=ts_of(22) + 2 * DAY)
        sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    both("consent_again_after_note_ran_out", "the broker's consent was published again after the note had run out: the replacement stood at the first, while the note ran", consented_twice, RAD)

    def third_version(days):
        """Replaced twice: the note runs under the first when the second
        comes; the second gives `days` days, and the third comes on the
        eighth day."""
        def build(sc):
            tn = ts_of(22)
            d1 = sc.ref(20, schedule=sched((3000, 5))); sc.note(22, d1)
            d2 = sc.ref(24, replaces=d1, schedule=sched((2000, days))); sc.consent(26, d1, d2, ts=tn + 2 * DAY)
            d3 = sc.ref(28, replaces=d2, schedule=sched((1000, None))); sc.consent(30, d2, d3, ts=tn + 8 * DAY)
            sc.seat(9000, ts=tn + 9 * DAY); inst(sc, [(br, 1000)])
            return {"inForce": d3} if days > 8 else {}
        return build
    i = both("third_version_while_note_ran_under_second", "replaced twice: when the third came the note had run out under the version it names and still ran under the second, which is the one asked: the third is in force", third_version(20), RAD)
    o = both("third_version_after_note_ran_out_under_second", "replaced twice: the note ran under the first when the second came, and had run out under the second when the third came: the third does not take its place", third_version(8), OOS)
    bound("s6.4 at every step the note is asked of the version reached", i[0], o[0])
    bound("s6.4 at every step the note is asked of the version reached, under a judge", i[1], o[1])

    def until_carries(past):
        """The named version's one day is over; the note's until keeps its
        last segment open to the second the replacement comes to stand, or
        to the second before."""
        def build(sc):
            tn = ts_of(22)
            d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1, until=tn + 3 * DAY)
            d2 = sc.ref(24, replaces=d1, schedule=sched((1000, 10)))
            sc.consent(26, d1, d2, ts=tn + 3 * DAY + (1 if past else 0))
            sc.seat(9000, ts=tn + 5 * DAY); inst(sc, [(br, 1000)])
            return {} if past else {"inForce": d2}
        return build
    i = both("replaced_at_the_notes_until", "the named version's days were over and the note's until kept its last segment open to the very second the replacement came to stand: it takes the place, and the seat, after the until, reads the new version's days", until_carries(False), RAD)
    o = both("replaced_one_second_after_the_notes_until", "the named version's days were over and the replacement came to stand one second after the note's until: the note had run out", until_carries(True), OOS)
    bound("s6.4 the note's until is asked at the standing time", i[0], o[0])
    bound("s6.4 the note's until is asked at the standing time, under a judge", i[1], o[1])

    def noted_again(sc):
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        at_times(sc, {30: ts_of(22) + 2 * DAY})
        n2 = sc.note(30, d1, until=ts_of(22) + 300 * DAY)
        sc.seat(9000, ts=ts_of(22) + 2 * DAY + 50); inst(sc, [(br, 3000)])
        return {"note": n2}
    both("second_note_after_first_ran_out", "the client's first note had run out; a second note under the same declaration, placed later, covers the seat from its own time", noted_again, RAD)

    def noted_anew(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=sched((1000, None))); sc.consent(26, d1, d2, ts=tn + 2 * DAY)
        at_times(sc, {30: tn + 2 * DAY + 100})
        n2 = sc.note(30, d2)
        sc.seat(9000, ts=tn + 3 * DAY); inst(sc, [(br, 1000)])
        return {"note": n2, "declaration": d2, "inForce": d2}
    both("lapsed_note_then_new_note_under_new_version", "the note had run out when its declaration was replaced; the publisher placed a new note under the new version, which covers the seat", noted_anew, RAD)

    # block times that do not follow the blocks: the positions decide which time is read
    def clocks_back_walk(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=sched((2000, None))); sc.consent(26, d1, d2, ts=tn + DAY)
        d3 = sc.ref(28, replaces=d2, schedule=sched((1000, None))); sc.consent(30, d2, d3, ts=tn + DAY - 1)
        sc.seat(9000, ts=tn + DAY - 1); inst(sc, [(br, 3000)])
        return {"inForce": d1}
    both("clocks_back_walk_stops_at_first_failure", "block times that run backwards: by the first replacement's standing time the note had run out, so the walk stops there, whatever the time of the second; the version reached is read at the seat's own time, at which it gives a segment", clocks_back_walk, RAD)

    def consents_clocks_back(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=sched((1000, None)))
        sc.consent(26, d1, d2, ts=tn + DAY); sc.consent(27, d1, d2, ts=tn + DAY - 1)
        sc.seat(9000, ts=tn + 3 * DAY); inst(sc, [(br, 1000)])
        return {}
    both("consents_clocks_back_first_by_position", "two publications of the consent whose block times run backwards: the earlier by position gives the standing time, at which the note had run out", consents_clocks_back, OOS)

    def consent_first_clock_later(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        d2 = consent_then(sc, 23, 24, d1, cts=tn + DAY, schedule=sched((1000, None)))
        sc.seat(9000, ts=tn + 3 * DAY); inst(sc, [(br, 1000)])
        return {"inForce": d2}
    both("consent_first_with_the_later_clock", "the consent lies before the new declaration and carries a later block time, at which the note had run out: the standing time is the declaration's, the later of the two by position", consent_first_clock_later, RAD)

    sc = Sc(judge=True); sc.amanah()
    d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
    d2 = sc.ref(26, replaces=d1, schedule=sched((1000, None))); sc.consent(26, d1, d2, ts=ts_of(22) + DAY)
    sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
    V("judge_replace_one_block_two_clocks", sc, "the new declaration's record and the consent lie in one block and carry different block times: the declaration's is the standing time", RAD, inForce=d2)

    # ---- s5.1: a later key replaces an earlier key's declaration ----
    sc = Sc(); sc.covenant(); d1 = sc.ref(20); sc.note(22, d1); sc.declare(23, k0, k1); sc.accede(23, k0, k1, k0)
    d2 = sc.ref(24, replaces=d1, schedule=low, emitter=k1); sc.consent(26, d1, d2); sc.seat(40); inst(sc, [(br, 1000)])
    V("guild_second_key_replaces_first_keys_declaration", sc, "the guild's record moved; the second key, in its term, replaced the first key's declaration with the broker's consent: the new version is in force", RAD, inForce=d2)

    # ======== round 5 ========
    # ---- s9.1 beside s6.4: the walk's stop is no stop on the destinations ----
    def later_after_run_out(days):
        """The seat is seated on the fifth of the named version's ten days;
        the note has run out when a later version, of `days` days, comes to
        stand, and the seat is registered to that version's table."""
        def build(sc):
            tn = ts_of(22)
            at_times(sc, {40: tn + 5 * DAY, 50: tn + 19 * DAY, 60: tn + 20 * DAY})
            d1 = sc.ref(20, schedule=sched((3000, 10))); n = sc.note(22, d1); sc.seat(40)
            d2 = sc.ref(50, replaces=d1, schedule=sched((1000, days))); sc.consent(60, d1, d2); inst(sc, [(br, 1000)])
            return {"note": n, "inForce": d1}
        return build
    i = both("later_version_after_seat_and_after_note_ran_out", "the seat was seated while the note ran; a later version came to stand after the note had run out, its days over for the note by then and not for the seat's own elapsed time: it is a destination, the walk's stop being no stop on the destinations", later_after_run_out(8), RAD)
    o = both("later_version_after_note_ran_out_without_a_segment_for_the_seat", "the seat was seated while the note ran; a later version came to stand after the note had run out, and its days end before the seat's elapsed time: it is no destination", later_after_run_out(2), "broken")
    bound("s9.1 a later version is a destination where the seat has a segment under it, whenever it came to stand", i[0], o[0])
    bound("s9.1 a later version is a destination where the seat has a segment under it, whenever it came to stand, under a judge", i[1], o[1])

    def two_later_after_run_out(sc):
        tn = ts_of(22)
        at_times(sc, {50: tn + 4 * DAY, 60: tn + 5 * DAY, 70: tn + 8 * DAY, 80: tn + 9 * DAY})
        d1 = sc.ref(20, schedule=sched((3000, 1))); n = sc.note(22, d1); sc.seat(40)
        d2 = sc.ref(50, replaces=d1, schedule=sched((2000, 2))); sc.consent(60, d1, d2)
        d3 = sc.ref(70, replaces=d2, schedule=low); sc.consent(80, d2, d3); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d1}
    both("two_later_versions_after_seat_and_after_note_ran_out", "two later versions, both after the seat and after the note had run out: the second of them is a destination", two_later_after_run_out, RAD)

    # ---- s6.4: what the walk asks and what it does not ----
    sc = Sc(); sc.covenant(); d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
    d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(26, d1, d2, ts=ts_of(22) + 2 * DAY)
    du = sc.gdoc(28, dues(sc.g)); sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(A("treasury"), 1000)])
    V("guild_note_ran_out_then_dues", sc, "the note had run out when its declaration was replaced: it covers nothing, and the pool's dues are read", RAD, act="dues")

    def walk_case(ref1, note_kw, sched2, expect_in_force):
        """One replacement on the third day; the seat on the fifth."""
        def build(sc):
            tn = ts_of(22)
            d1 = sc.ref(20, **ref1(tn)); n = sc.note(22, d1, **note_kw(tn))
            d2 = sc.ref(24, replaces=d1, schedule=sched2); sc.consent(26, d1, d2, ts=tn + 3 * DAY)
            sc.seat(9000, ts=tn + 5 * DAY); inst(sc, [(br, 1000)])
            return {"note": n, "inForce": d2} if expect_in_force else {}
        return build
    no = lambda tn: {}
    both("replaced_after_the_notes_until_while_its_days_ran", "the note's until had passed and the named version's days still ran when the replacement came to stand: an until shortens nothing, and the replacement takes the place", walk_case(lambda tn: {"schedule": sched((3000, 10))}, lambda tn: {"until": tn + DAY}, low, True), RAD)
    both("replaced_after_the_named_versions_period", "the named version's period was over and the note's days still ran when the replacement came to stand: the period is asked of the note's time alone", walk_case(lambda tn: {"schedule": sched((3000, 10)), "until": tn + DAY}, no, low, True), RAD)
    both("replaced_in_the_second_segment", "the note was in the named version's second segment when the replacement came to stand", walk_case(lambda tn: {"schedule": sched((3000, 1), (2000, 9))}, no, low, True), RAD)
    both("replaced_in_a_last_segment_without_days", "the note was in the named version's last segment, one without days, when the replacement came to stand", walk_case(lambda tn: {"schedule": sched((3000, 1), (2000, None))}, no, low, True), RAD)
    both("replaced_by_a_version_already_over", "the replacement's own days were over for the note from the moment it stood: it takes the place all the same, and the seat has no segment", walk_case(lambda tn: {"schedule": sched((3000, 10))}, no, sched((1000, 1)), False), OOS)

    def loser_later(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); n = sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=low); d3 = sc.ref(25, replaces=d1, schedule=sched((500, None)))
        sc.consent(26, d1, d2, ts=tn + DAY - 1); sc.consent(28, d1, d3, ts=tn + 2 * DAY)
        sc.seat(9000, ts=tn + 3 * DAY); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d2}
    both("two_candidates_the_loser_consented_after_note_ran_out", "two candidates: the one that replaces stood while the note ran, the other's consent came after it had run out: the standing time is the winner's", loser_later, RAD)

    def strangers_consent(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low)
        sc.consent(25, d1, d2, emitter=A("anyone"), model=False); sc.consent(26, d1, d2, ts=tn + 2 * DAY)
        sc.seat(9000, ts=tn + 3 * DAY); inst(sc, [(br, 1000)])
        return {}
    both("strangers_consent_while_note_ran_brokers_after", "a stranger's consent while the note ran, the broker's after it had run out: the standing time is the broker's consent's", strangers_consent, OOS)

    # block times that do not follow the blocks
    def before_the_note(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); n = sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low)
        sc.consent(26, d1, d2, ts=tn - 1); sc.seat(40); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d2}
    both("clocks_back_standing_time_before_the_notes", "block times that run backwards: the standing time lies one second before the note's time, the elapsed time is below zero, and the first segment holds it", before_the_note, RAD)

    def walk_from_named(sc):
        d1 = sc.ref(20, schedule=sched((3000, 1))); d2 = sc.ref(21, replaces=d1, schedule=sched((2000, 2)))
        sc.consent(22, d1, d2, ts=ts_of(24) + 5 * DAY); n = sc.note(24, d2); sc.seat(40); inst(sc, [(br, 2000)])
        return {"note": n, "inForce": d2, "declaration": d2}
    both("clocks_back_walk_begins_at_the_named_version", "block times that run backwards: the walk begins at the version the note names, and the standing time of that version itself is not asked", walk_from_named, RAD)

    def candidates_by_position(sc):
        tn = ts_of(22)
        d1 = sc.ref(20); n = sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low); d3 = sc.ref(25, replaces=d1, schedule=sched((500, None)))
        sc.consent(26, d1, d2, ts=tn + 500); sc.consent(27, d1, d3, ts=tn + 450); sc.seat(40); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d2}
    both("clocks_back_candidates_by_position", "block times that run backwards: two candidates are compared by position and never by time", candidates_by_position, RAD)

    def earlier_standing_time(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 5))); n = sc.note(22, d1)
        d2 = sc.ref(23, replaces=d1, schedule=sched((900, 1))); sc.consent(24, d1, d2, ts=tn + 3 * DAY)
        d3 = sc.ref(25, replaces=d2, schedule=low); sc.consent(26, d2, d3, ts=tn + 500)
        sc.seat(9000, ts=tn + 10 * DAY); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d3}
    both("clocks_back_standing_time_before_the_replaced_versions", "block times that run backwards: a standing time earlier than that of the version replaced is taken as it is", earlier_standing_time, RAD)

    def one_block_guild(decl_later):
        sc = Sc(); sc.covenant(); d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
        dd = dict(referral(replaces=d1, schedule=low), kind=KIND, guild=sc.g, issued=T0); h = kec(jbytes(dd))
        if decl_later:
            sc.consent(24, d1, h, ts=ts_of(22) + DAY); sc.gdoc(24, dd)
        else:
            sc.gdoc(24, dd); sc.consent(24, d1, h, ts=ts_of(22) + DAY)
        sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
        return sc, h
    sc, h = one_block_guild(True)
    i = V("guild_replace_one_block_two_clocks_declaration_later", sc, "a guild's declaration and the consent lie in one block with different block times, the consent first by log index and with a time at which the note had run out: the declaration's time is the standing time", RAD, inForce=h)
    sc, h = one_block_guild(False)
    o = V("guild_replace_one_block_two_clocks_consent_later", sc, "a guild's declaration and the consent lie in one block with different block times, the declaration first by log index: the consent's time is the standing time, at which the note had run out", OOS)
    bound("s6.2 within a block a guild's standing time is that of the later by log index", i, o)

    sc = Sc(judge=True); sc.amanah(); d1 = sc.ref(20, schedule=sched((3000, 1))); sc.note(22, d1)
    d2 = sc.ref(26, replaces=d1, schedule=low); sc.consent(26, d1, d2, ts=ts_of(22) + DAY, idx=90)
    sc.seat(9000, ts=ts_of(22) + 3 * DAY); inst(sc, [(br, 1000)])
    V("judge_replace_one_block_log_index_above_seq", sc, "a judge's declaration and the consent lie in one block, the consent's log index above the declaration's seq: the blocks alone are compared, and the declaration's time is the standing time", RAD, inForce=d2)

    # ---- the judge's side of three rules that do not turn on the carrier ----
    def other_chain_candidate(sc):
        d = sc.ref(20); n = sc.note(22, d); d2 = sc.ref(24, replaces=d, schedule=low, chainId=sc.chain + 1); d3 = sc.ref(25, replaces=d, schedule=sched((500, None)))
        sc.consent(26, d, d2); sc.consent(27, d, d3); sc.seat(40); inst(sc, [(br, 500)])
        return {"note": n, "inForce": d3}
    both("candidate_of_another_chain_takes_no_place", "two declarations name the same version, the one consented to first governing another chain: it is no candidate here, and the other replaces", other_chain_candidate, RAD)
    jo("not_accepted_registered", "an unaccepted seat registered as declared", simple(seat={"accepted": 0}, rows=[(br, 3000)]), RAD)

    def last_versions_period(sc):
        d = sc.ref(20); n = sc.note(22, d); sc.seat(40)
        d2 = sc.ref(50, replaces=d, schedule=low, **{"from": 1, "until": 2}); sc.consent(60, d, d2); inst(sc, [(br, 3000)])
        return {"note": n, "inForce": d}
    both("period_of_a_later_version_is_not_asked", "a later version of the line, standing after the seat, has a period the note's time lies outside: the note's time is asked of the version it names alone", last_versions_period, RAD)

    # ---- the note's until past where the last segment has no end; a version the walk stopped at ----
    both("replaced_after_the_notes_until_in_a_last_segment_without_days", "the note was in the named version's last segment, one without days, and its until had passed when the replacement came to stand: a segment without days has no end, whatever the until", walk_case(lambda tn: {"schedule": sched((3000, 1), (2000, None))}, lambda tn: {"until": tn + DAY}, low, True), RAD)

    def stopped_version_is_a_destination(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); n = sc.note(22, d1)
        d2 = sc.ref(24, replaces=d1, schedule=low); sc.consent(26, d1, d2, ts=tn + DAY)
        sc.seat(9000, ts=tn + DAY - 1); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d1}
    both("clocks_back_version_the_walk_stopped_at_is_a_destination", "block times that run backwards: the walk stops at the named version, which the seat's own time still finds running, and the later version, standing in a block before the seat's, is a destination", stopped_version_is_a_destination, RAD)

    # ======== round 6 ========
    # ---- s9.1: every version of the line from the one in force on ----
    def middle_of_two_later(sc):
        d1 = sc.ref(20); n = sc.note(22, d1, until=ts_of(45)); sc.seat(40, credited=("10000", "0"))
        d2 = sc.ref(50, replaces=d1, schedule=low); sc.consent(51, d1, d2)
        d3 = sc.ref(60, replaces=d2, schedule=sched((500, None))); sc.consent(61, d2, d3); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d1}
    both("middle_of_two_later_versions", "two later versions stand after the seat and after the note's until, 10000 credited; the seat is registered to the first of them: every version of the line from the one in force on is asked, and the due is counted at the bps of the version in force", middle_of_two_later, RAD)

    def later_period_after(sc):
        d1 = sc.ref(20); n = sc.note(22, d1); sc.seat(40)
        d2 = sc.ref(50, replaces=d1, schedule=low, **{"from": ts_of(45), "until": ts_of(90)}); sc.consent(60, d1, d2); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d1}
    both("later_version_whose_period_begins_after_note_and_seat", "a renewal whose period begins after the note and the seat, the seat registered to its table: the destinations ask the seat's segment and no period", later_period_after, RAD)

    # ---- s10.1: steps 7 and 8 whatever the destinations are ----
    def address_elsewhere(sc):
        d = sc.ref(20, split=DROP, payout=vault, schedule=sched((2000, None))); n = sc.note(22, d); sc.seat(40, others=[3]); wallet(sc)
        return {"note": n}
    both("address_destination_registered_elsewhere_behind_earlier_seat", "the only destination is an address, the seat is registered elsewhere, and the judge has an earlier seat on the deployment", address_elsewhere, "undetermined", "EARLIER_SEAT")

    def two_destinations(seat_kw):
        def build(sc):
            d1 = sc.ref(20); n = sc.note(22, d1); sc.seat(40, **seat_kw)
            d2 = sc.ref(50, replaces=d1, schedule=low); sc.consent(60, d1, d2); wallet(sc)
            return {"note": n, "inForce": d1}
        return build
    both("two_destinations_registered_to_neither_unaccepted", "the seat has two destinations, is registered to neither, and the judge has not accepted it", two_destinations({"accepted": 0}), "undetermined", "NOT_ACCEPTED")
    both("two_destinations_registered_to_neither_behind_earlier_seat", "the seat has two destinations, is registered to neither, and the judge has an earlier seat on the deployment", two_destinations({"others": [3]}), "undetermined", "EARLIER_SEAT")

    # ---- s6.2: the candidates ----
    def unconsented_first(sc):
        d1 = sc.ref(20); n = sc.note(22, d1); sc.ref(24, replaces=d1, schedule=sched((500, None))); d3 = sc.ref(25, replaces=d1, schedule=low)
        sc.consent(27, d1, d3); sc.seat(40); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d3}
    both("first_placed_replacement_unconsented_second_consented", "two declarations name one version, the one placed first without a consent: the other is the only candidate", unconsented_first, RAD)

    def note_under_the_loser(sc):
        d1 = sc.ref(20); d2 = sc.ref(24, replaces=d1, schedule=low); d3 = sc.ref(25, replaces=d1, schedule=sched((500, None)))
        sc.consent(26, d1, d2); sc.consent(27, d1, d3); sc.note(30, d3); sc.seat(40); inst(sc, [(br, 500)])
        return {}
    both("note_under_the_candidate_that_lost", "two candidates; the note names the one that lost, which stands nowhere: the note attaches to nothing", note_under_the_loser, OOS)

    def twin(small):
        """Two candidates at one seq of a forked ledger, in one block, both
        consented to before: drawn until the entry_id of the one of 1000 bps
        is the lesser, or the greater."""
        for t in range(600):
            sc = start(True); d1 = sc.ref(20); sc.note(22, d1)
            ra = referral(replaces=d1, schedule=low, note_md="t%da" % t); rb = referral(replaces=d1, schedule=sched((500, None)), note_md="t%db" % t)
            ea, a = sc.entry_at(sc.seq, sc.prev, KIND, ra); eb, b = sc.entry_at(sc.seq, sc.prev, KIND, rb)
            if (a < b) == small:
                q = sc.seq; sc.seq += 1; sc.prev = a
                sc.anchor(ea, 24); sc.anchor(eb, 24); sc.model(a, (24, q, a), "referral", ra); sc.model(b, (24, q, b), "referral", rb)
                sc.consent(10, d1, a); sc.consent(11, d1, b); sc.seat(40); inst(sc, [(br, 1000)])
                return sc, a, b
        raise AssertionError("no pair drawn")
    sc, a, b = twin(True)
    i = V("judge_twin_candidates_lesser_id", sc, "a judge: two candidates at one seq of a forked ledger, in one block, both consented to earlier: the lesser entry_id replaces", RAD, inForce=a)
    sc, a, b = twin(False)
    o = V("judge_twin_candidates_greater_id", sc, "a judge: two candidates at one seq of a forked ledger, in one block, the seat registered to the table of the one of the greater entry_id", "broken", inForce=b)
    bound("s6.2 a judge's candidates of one block and one seq: the lesser entry_id replaces", i, o)

    # ---- s7.1: the earliest note, whatever the order of the parties ----
    def party_listed_last(sc):
        d1 = sc.ref(20); d2 = sc.ref(21, broker=b2, schedule=low); n = sc.note(22, d1, who=A("seller")); sc.note(23, d2, who=A("client"))
        sc.seat(40, parties=[A("client"), A("seller")]); inst(sc, R3)
        return {"note": n, "declaration": d1}
    both("earlier_note_names_the_party_listed_last", "two notes name two parties of the case; the earlier one names the party listed last, and decides", party_listed_last, RAD)

    # ---- s10.1: the split's readings before the earlier seat, in a judge's ledger ----
    def unread_then_earlier(code):
        def build(sc):
            d = sc.ref(20); sc.note(30, d); sc.seat(40, payout=A("instance"), others=[3]); sc.splitd = {"codeHash": code, "terms": None}
        return build
    jo("split_unread_before_earlier_seat", "the split's readings are decided before the earlier seat", unread_then_earlier(None), "undetermined", "SPLIT_UNREAD")
    jo("split_absent_before_earlier_seat", "the standard's absence is decided before the earlier seat", unread_then_earlier(EMPTY_HASH), "undetermined", "SPLIT_ABSENT")

    # ---- an elapsed time far below zero; bytes no reader reads ----
    def far_before_the_note(sc):
        tn = ts_of(22)
        d1 = sc.ref(20, schedule=sched((3000, 1))); n = sc.note(22, d1); d2 = sc.ref(24, replaces=d1, schedule=low)
        sc.consent(26, d1, d2, ts=tn - 2 * DAY); sc.seat(40); inst(sc, [(br, 1000)])
        return {"note": n, "inForce": d2}
    both("clocks_back_standing_time_days_before_the_notes", "block times that run backwards: the standing time lies two days before the note's time, further than the named version's one day: an elapsed time below zero is held by the first segment, however far below", far_before_the_note, RAD)

    sc = Sc(); sc.gdoc(4, None, raw=b"{", model=False); sc.covenant(); d = sc.ref(20); sc.note(22, d); sc.seat(40); inst(sc, R3)
    V("guild_unreadable_bytes_before_the_covenant", sc, "the guild published bytes no reader reads before its covenant: they are nothing, and what follows reads as it would", RAD)

    # ---- s5.4: a covenant of a guild's later key ----
    sc = Sc(); sc.covenant(); sc.declare(8, k0, k1); sc.accede(8, k0, k1, k0)
    sc.covenant(block=12, text="The pool's second covenant.", emitter=k1, guild=k1); d = sc.ref(20, emitter=k1); n = sc.note(30, d, emitter=k1); sc.seat(40); inst(sc, R3)
    i = V("guild_second_key_covenant_in_its_term", sc, "the guild's record moved; the second key published a covenant of its own in its term, and the seat runs under it", RAD, note=n)
    sc = Sc(); sc.covenant(); sc.covenant(block=7, text="The pool's second covenant.", emitter=k1, guild=k1); sc.declare(8, k0, k1); sc.accede(8, k0, k1, k0)
    d = sc.ref(20, emitter=k1); sc.note(30, d, emitter=k1); sc.seat(40); inst(sc, R3); sc.track = False
    o = V("guild_second_key_covenant_before_accession", sc, "the second key published the covenant before it acceded, and the seat runs under it: no publication of the guild's", OOS)
    bound("s5.4 the covenant is a publication of the key in office at its own position, a later key's among them", i, o)
    sc = Sc(); sc.covenant(block=39); sc.gdoc(20, dues(k0)); sc.seat(40, ts=ts_of(39)); inst(sc, [(tr, 1000)])
    V("guild_covenant_block_before_same_second", sc, "the covenant lies in the block before the seat's and in the seat's second: the block decides", RAD, act="dues")
    sc = Sc(); sc.covenant(venues=[{"chainId": 1, "contract": A("anywhere"), "codeHash": H32()}, {"chainId": 2, "contract": A("anywhere"), "codeHash": sc.code}])
    sc.gdoc(20, dues(k0)); sc.seat(40); sc.track = False
    V("guild_venues_chain_and_code_apart", sc, "one venues element carries the chain and another the code: neither names the deployment", OOS)
    sc = Sc(); sc.covenant(); sc.gdoc(20, dues(k0)); sc.declare(22, k0, k1); sc.accede(22, k0, k1, k0); sc.gdoc(25, dict(dues(k1), bps=0), emitter=k1, ok=False); sc.seat(40)
    V("guild_last_dues_second_keys_unread", sc, "the last dues declaration is the second key's and does not read: it stands in the place", OOS)

    # ---- a judge's own ----
    sc = start(True); d = sc.ref(20); n = sc.note(21, d); sc.entry("succession", succ(), block=22); sc.senders.append(S2); sc.jk = "judge2"
    d2 = sc.ref(24, replaces=d, schedule=low); sc.consent(25, d, d2); sc.seat(40, judge=S2); inst(sc, [(br, 1000)])
    V("judge_second_key_replaces_first_keys_declaration", sc, "the ledger's second key replaces the first key's declaration with the broker's consent", RAD, note=n, inForce=d2)
    for slug, text, kw in (("void", "a void record", dict(verdict="VOID")), ("stranger", "a stranger's record", dict(sender=A("anyone")))):
        sc = start(True); d = sc.ref(20); n = sc.note(22, d); es, _sid = sc.entry_at(sc.seq, sc.prev, "succession", succ()); sc.senders.extend([S2, A("anyone")])
        sc.anchor(es, 25, **kw); sc.seat(40, judge=S2); inst(sc, R3)
        V("judge_seated_key_succession_carried_by_" + slug, sc, "the seated address is named by a succession that " + text + " alone carries: in the lineage all the same", RAD, note=n)
    sc = start(True); jk = kaddr("judge"); sc.pub(jk, 20, dues(jk)); sc.seat(40)
    V("judge_key_publishes_dues_on_registry", sc, "the judge's key published a dues declaration on the registry: a judge's seat reads none", OOS)
    sc = start(True); jk = kaddr("judge"); wd, _pos = sc.pub(jk, 20, referral(jk)); sc.pub(jk, 30, client(jk, declaration=wd, client=cl)); sc.seat(40); inst(sc, R3)
    V("judge_key_publishes_documents_on_registry", sc, "the judge's key published a declaration and a note on the registry and none in its ledger: a judge's documents are ledger entries", OOS)
    jo("note_after_period_until", "the note one second after the period of the declaration it names", simple(ref={"until": ts_of(30) - 1}), OOS)
    jo("no_party_is_the_client", "no party of the seat is the noted client", simple(seat={"parties": [A("seller")]}, rows=None), OOS)
    jo("table_with_a_row_more", "the registered table carries the declared row and one more", simple(rows=[(br, 3000), (A("x"), 1)]), "broken")
    jo("payout_unread", "the seat's payout could not be read", simple(seat={"payout": None}, rows=None), "undetermined", "PAYOUT_UNREAD")

    # ---- boundaries the corpus carried cases for ----
    def anyp(ref):
        d_, slug = ref.split(":")
        dirs = {"d": "docs", "b": "bodies", "i": "inputs", "l": "lists"}
        hits = [c["path"] for c in MANIFEST if re.match(r"^%s/[a-z]\d{4}_%s\.json$" % (dirs[d_], re.escape(slug)), c["path"])]
        assert len(hits) >= 1, ref
        return hits[0]
    for rule, a, b in (
        ("s4.1 step 1: the word is the keccak256 of the bytes", "d:referral_ok", "d:hash"),
        ("s4.1 step 2: the value is an object", "d:referral_ok", "d:json_array"),
        ("s4.1 step 3: the kind", "d:referral_ok", "d:kind_other"),
        ("s4.1 step 4: one of the four acts", "d:referral_ok", "d:act_other"),
        ("s4.1 step 5: guild is the emitter", "d:referral_ok", "d:guild_other"),
        ("s4.1 step 5: issued is an int", "d:referral_ok", "d:issued_absent"),
        ("s4.2 a judge's act is referral or client", "b:client_ok", "b:act_dues"),
        ("s3.1 the guild's share rides a guild's document alone", "d:referral_split_guild_share", "b:guild_share"),
        ("s3.1 the sum is tested on every segment", "d:referral_split_sum_10000", "d:referral_split_sum_later_segment"),
        ("s5.1 a key only offered the record publishes nothing of it", "i:record_note_by_successor", "i:record_note_by_pending_key"),
        ("s5.1 a consent is none of the guild's documents", "i:guild_dues_then_own_consent", "i:dues_current_unread"),
        ("s5.2 an entry whose body does not read is no document", "i:judge_registered", "i:judge_note_unread"),
        ("s5.4 a judge's track asks no order of the covenant, a guild's does", "i:judge_amanah_after_seat", "i:track_covenant_later"),
        ("s6.2 a declaration that replaced nothing does not stand", "i:replace_note_under_new", "i:replace_no_consent_note"),
        ("s7.1 a note is read before the dues", "i:dues_when_referral_misses", "i:dues_and_referral"),
        ("s7.3 a judge's seat is covered by no dues declaration", "i:dues_registered", "i:judge_key_publishes_dues_on_registry"),
        ("s9.1 a later version of the line is a destination", "i:both_guild_later_version_after_seat", "i:both_guild_later_version_unconsented"),
        ("s9.1 a version before the one in force is no destination", "i:replace_in_force_new", "i:replace_old_terms_broken"),
        ("s9.1 a dues declaration placed after the seat gives no destination", "i:dues_registered", "i:guild_dues_registered_to_later_terms"),
        ("s9.2 the instance's table has as many rows", "i:table_exact", "i:table_extra_row"),
        ("s9.2 the instance's table has the same payee", "i:table_exact", "i:table_payee_other"),
        ("s9.2 the instance's table has the same bps", "i:table_exact", "i:table_bps_other"),
        ("s10.1 step 5 is decided before step 6", "i:judge_table_and_address_address_met_standard_absent", "i:both_judge_table_and_address_standard_absent"),
        ("s10.1 step 6: the terms were read", "i:table_exact", "i:split_terms_unread"),
        ("s10.1 step 6 is decided before step 8", "i:other_seat_earlier", "i:split_unread_before_earlier_seat"),
        ("s10.4 an empty list is out-of-scope", "l:single_4", "l:empty"),
        ("s3.1 broker is a hex20", "d:referral_ok", "d:referral_broker_short"),
        ("s3.1 from is an int", "d:referral_ok", "d:referral_from_string"),
        ("s3.1 until is an int", "d:referral_ok", "d:referral_until_string"),
        ("s3.1 schedule is an array", "d:referral_ok", "d:referral_schedule_object"),
        ("s3.1 a segment is an object", "d:referral_ok", "d:referral_schedule_element_number"),
        ("s3.1 a segment's bps is an int", "d:referral_ok", "d:referral_schedule_bps_string"),
        ("s3.1 a segment's days is an int", "d:referral_ok", "d:referral_schedule_days_string"),
        ("s3.1 guildBps is an int", "d:referral_split_guild_share", "d:referral_split_guildbps_string"),
        ("s3.1 guildPayee is a hex20", "d:referral_split_guild_share", "d:referral_split_payee_short"),
        ("s3.1 payout is a hex20", "d:referral_payout_ok", "d:referral_payout_short"),
        ("s3.2 client is a hex20", "d:client_ok", "d:client_client_short"),
        ("s3.3 chainId is an int", "d:dues_ok_split", "d:dues_chain_string"),
        ("s3.3 bps is an int", "d:dues_ok_split", "d:dues_bps_string"),
        ("s3.3 from is an int", "d:dues_ok_split", "d:dues_from_string"),
        ("s3.3 until is an int", "d:dues_ok_split", "d:dues_until_string"),
        ("s3.3 payee is a hex20", "d:dues_ok_split", "d:dues_split_payee_short"),
        ("s3.3 payout is a hex20", "d:dues_ok_payout", "d:dues_payout_short"),
        ("s3.1 until is an int, in a judge's ledger", "b:referral_ok", "b:referral_until_string"),
        ("s3.1 from is an int, in a judge's ledger", "b:referral_ok", "b:referral_from_string"),
        ("s3.1 broker is a hex20, in a judge's ledger", "b:referral_ok", "b:referral_broker_short"),
        ("s3.1 payout is a hex20, in a judge's ledger", "b:referral_payout", "b:referral_payout_short"),
        ("s3.2 client is a hex20, in a judge's ledger", "b:client_ok", "b:client_client_short"),
        ("s3.2 declaration is a hex32, in a judge's ledger", "b:client_ok", "b:client_declaration_short"),
        ('s3.1 chainId is an int', "d:referral_ok", "d:referral_chain_string"),
        ("s3.1 the last segment's days, where present, are in form", "d:referral_ok", "d:referral_schedule_last_days_bad"),
        ('s3.1 payout is an address', "d:referral_payout_ok", "d:referral_payout_zero"),
        ('s3.1 split is an object', "d:referral_ok", "d:referral_split_array"),
        ('s3.1 guildPayee is an address', "d:referral_split_guild_share", "d:referral_split_payee_zero"),
        ('s3.1 replaces is a hex32', "d:referral_replaces_ok", "d:referral_replaces_short"),
        ('s3.1 note_md is a string', "d:referral_note_ok", "d:referral_note_number"),
        ('s3.2 declaration is a hex32', "d:client_ok", "d:client_declaration_short"),
        ('s3.2 client is an address', "d:client_ok", "d:client_client_zero"),
        ('s3.2 until is an int', "d:client_until", "d:client_until_string"),
        ('s3.3 one of split and payout is present', "d:dues_ok_split", "d:dues_target_neither"),
        ('s3.3 one of split and payout is absent', "d:dues_ok_split", "d:dues_target_both"),
        ('s3.3 payee is an address', "d:dues_ok_split", "d:dues_split_payee_zero"),
        ('s3.3 payout is an address', "d:dues_ok_payout", "d:dues_payout_zero"),
        ('s3.3 note_md is a string', "d:dues_note_ok", "d:dues_note_number"),
        ('s3.4 replaces is a hex32', "d:consent_ok", "d:consent_replaces_short"),
        ('s3.4 by is a hex32', "d:consent_ok", "d:consent_by_upper"),
        ('s5.1 a declaration that does not read is no declaration', "i:guild_registered", "i:declaration_unread"),
        ('s5.1 a note that does not read covers nothing', "i:guild_registered", "i:note_unread"),
        ('s5.3 a consent that does not read is none', "i:replace_in_force_new", "i:replace_consent_unread"),
        ("s5.4 a judge's covenant names the deployment", "i:judge_registered", "i:judge_venue_unnamed"),
        ("s5.5 a quotes key's chain is the chain", "i:venue_quote_code", "i:venue_quote_other_chain"),
        ("s5.5 a quotes key's code is the deployment's", "i:venue_quote_code", "i:venue_quote_other_code"),
        ("s6.1 the declaration's chainId is the chain, under a judge", "i:judge_registered", "i:both_judge_declaration_governs_another_chain"),
        ("s6.2 under a judge a declaration in the consent's block stands at its own time, one in an earlier block at the consent's", "i:judge_replace_one_block_two_clocks", "i:both_judge_replaced_the_second_the_note_ran_out"),
        ("s6.2 the standing time is the earliest consent's", "i:both_guild_consent_again_after_note_ran_out", "i:both_guild_replaced_the_second_the_note_ran_out"),
        ("s6.2 the standing time is the earliest consent's, under a judge", "i:both_judge_consent_again_after_note_ran_out", "i:both_judge_replaced_the_second_the_note_ran_out"),
        ('s6.3 from, under a judge', "i:judge_note_at_period_from", "i:both_judge_note_before_period"),
        ('s6.3 until, under a judge', "i:judge_note_at_period_until", "i:judge_note_after_period_until"),
        ("s6.4 the version in force stood in a block before the seat's, under a judge", "i:judge_replace", "i:judge_consent_in_seat_block"),
        ('s7.1 a party of the seat is the client, under a judge', "i:judge_registered", "i:judge_no_party_is_the_client"),
        ('s9.1 a version before the one in force is no destination, under a judge', "i:judge_replace", "i:judge_registered_to_replaced_versions_table"),
        ('s9.1 a later version gives a destination where the seat has a segment under it, under a judge', "i:judge_later_version_over_until_holds", "i:judge_later_version_address_over"),
        ('s9.2 as many rows, under a judge', "i:judge_registered", "i:judge_table_with_a_row_more"),
        ('s10.1 step 2 is decided before step 3', "i:payout_unread", "i:uncovered_reads_nothing"),
        ('s10.1 step 3, under a judge', "i:judge_pending", "i:judge_payout_unread"),
        ('s10.1 step 4 is decided before step 7', "i:not_accepted_pending", "i:not_accepted_mismatch"),
        ('s10.1 step 5 or 6 is decided before step 7', "i:not_accepted_registered", "i:not_accepted_mismatch"),
        ('s10.1 step 4 is decided before step 8', "i:other_seat_earlier_pending", "i:other_seat_earlier"),
        ('s10.1 step 6 is decided before step 8, where the table is met', "i:other_seat_earlier_registered", "i:other_seat_earlier"),
        ('s10.1 step 9: the word turns on which declaration covers', "i:broken_wallet", "i:dues_not_as_declared"),
    ):
        bound(rule, anyp(a), anyp(b))


# --------------------------------------------------------------------------
# random worlds
# --------------------------------------------------------------------------

def random_world(i, judge):
    r = RNG
    # a guild's chain may make three blocks a second; a judge's ledger may have passed to a second key
    # a chain may make three blocks a second; a judge's ledger may have passed to a second key, and to a third
    fast = r.random() < 0.3
    sc = Sc(judge=judge, chain=r.choice((1, 1, 5, 10, 31337)), clock=(lambda b: T0 + 40000 + b // 3) if fast else None)
    ts_of = sc.clock
    elsewhere = lambda: r.choice((sc.chain + 7, sc.chain + 3, sc.chain - 1 if sc.chain > 1 else sc.chain + 11))
    if judge:
        sc.amanah()
        t = r.random()
        if t < 0.3 and not fast:
            # the ledger passes on before any payout document; the earlier keys' holders stay in the lineage
            sc.entry("succession", {"to": kaddr("judge2"), "kind": "keyrotation", "effective": T0, "statement_md": "a new key"}, block=3)
            sc.jk = "judge2"
            sc.senders.append(kaddr("judge2"))
            if r.random() < 0.3:
                sc.entry("succession", {"to": kaddr("judge3"), "kind": "keyrotation", "effective": T0, "statement_md": "a third key"}, block=4)
                sc.jk = "judge3"
                sc.senders.append(kaddr("judge3"))
        elif t < 0.55:
            # a succession, and at times a migration, carried on another chain alone at a time of its own: no record of this chain
            es, _sid = sc.entry_at(sc.seq, sc.prev, "succession", {"to": kaddr("judge4"), "kind": "keyrotation", "effective": T0, "statement_md": "elsewhere"})
            sc.senders.append(kaddr("judge4"))
            sc.anchor(es, r.randrange(1, 9000), chain=elsewhere(), ts=r.choice((1, T0, T0 + 10 ** 6, T0 + 10 ** 8)))
            if r.random() < 0.4:
                em, _mid = sc.entry_at(sc.seq, sc.prev, "migration", {"spec": "galeed/2", "statement_md": "elsewhere"})
                sc.anchor(em, r.randrange(1, 9000), chain=elsewhere(), ts=r.choice((1, T0 + 10 ** 6)))
    else:
        sc.covenant()
    # a guild's record may move once; each document comes from the key in office when it is published
    K0, K1 = sc.g, A("guild2")
    mb = r.randrange(21, 58) if (not judge and r.random() < 0.4) else None
    office = lambda b: K0 if (mb is None or b <= mb) else K1
    other = lambda b: K1 if office(b) == K0 else K0

    def noise(b):
        """Records that place nothing: another chain's, a stranger's, an
        unproven one, a later bare hash."""
        if not judge:
            return
        e = sc.ents[-1]
        t = r.random()
        if t < 0.25:
            sc.anchor(e, r.choice((max(b - 5, 1), b + 40, 9000)), chain=elsewhere(), ts=r.choice((None, 1, T0 + 10 ** 8)))
        elif t < 0.4:
            if A("anyone") not in sc.senders:
                sc.senders.append(A("anyone"))
            sc.anchor(e, max(b - 3, 1), sender=A("anyone"))
        elif t < 0.5:
            sc.anchor(e, max(b - 2, 1), verdict="UNPROVEN")
        elif t < 0.6:
            sc.anchor(e, b + 4, carry=False)
        elif t < 0.7:
            sc.anchor(e, max(b - 4, 1), carry=False)        # the hash alone, before the bytes
        elif t < 0.78:
            sc.anchor(e, max(b - 1, 1), verdict="VOID")     # a void record, before the counted one
    brokers = [A("rb%d" % k) for k in range(2)]
    clients = [A("rc%d" % k) for k in range(3)]
    sb = r.randrange(60, 80)
    st = ts_of(sb) + r.choice((0, 0, 5 * DAY, 10 * DAY - 6000, 10 * DAY - 5000, 10 * DAY, 15 * DAY, 20 * DAY - 5000, 20 * DAY, 25 * DAY, 400 * DAY))
    roots = []
    live = []           # ids a note may sensibly name

    def new_decl(b, **more):
        kw = {"broker": r.choice(brokers),
              "schedule": r.choice((sched((3000, 10), (2000, 10)), sched((2500, None)), sched((4000, 10), (100, None)), sched((777, 20)),
                                    sched((3000, 5), (2000, 5), (1500, 5), (1000, None)))),
              "note_md": "w%d-%d-%d" % (i, b, len(live))}
        t = r.random()
        if t < 0.25:
            kw.update(split=DROP, payout=A("rv%d" % r.randrange(2)), schedule=sched((r.choice((1500, 2500)), r.choice((10, None)))))
        elif not judge and t < 0.5:
            kw.update(split={"guildPayee": A("treasury"), "guildBps": 500})
        if r.random() < 0.07:
            kw["chainId"] = sc.chain + 1
        if r.random() < 0.07:
            kw.update({"from": ts_of(b) + 5000})
        kw.update(more)
        if "payout" in kw and len(kw["schedule"]) > 1:
            kw["schedule"] = kw["schedule"][:1]         # a declaration to an address takes one segment
        if not judge and mb is not None and r.random() < 0.08:
            sc.ref(b, emitter=other(b), model=False, **kw)      # from the key that is not in office: no document
            return None
        d = sc.ref(b, emitter=None if judge else office(b), **kw)
        noise(b)
        live.append(d)
        return d
    for b in sorted(r.sample(range(6, 20), r.randrange(1, 4))):
        roots.append(new_decl(b))
    if not live:
        live.append(sc.ref(19, emitter=None if judge else office(19), note_md="w%d-root" % i))
    for b in sorted(r.sample(range(20, 58), r.randrange(0, 3))):
        old = r.choice(live)
        oldd = [x for x in sc.docs if x["id"] == old][0]["d"]
        new = new_decl(b, replaces=old, schedule=r.choice((sched((1000, None)), sched((1200, 10), (600, 10)))))
        if new is None:
            continue
        t = r.random()
        if t < 0.8:
            cb = b + r.choice((0, 0, 1, 3, -2, 4)) if t < 0.65 else sb + r.choice((-1, 0, 1, 7))
            cts = None
            if r.random() < 0.4:        # a standing time days after the notes, near the end of a segment
                cts = ts_of(r.randrange(8, sb + 3)) + r.choice((5 * DAY - 1, 5 * DAY, 10 * DAY - 1, 10 * DAY, 10 * DAY + 1, 15 * DAY,
                                                               20 * DAY - 1, 20 * DAY, 20 * DAY + 1, 30 * DAY))
            sc.consent(max(cb, 6), old, new, emitter=oldd["broker"] if r.random() < 0.9 else A("stranger"),
                       model=True, ts=cts)
            if sc.cons[-1][0] == A("stranger"):
                sc.cons[-1] = (A("stranger"),) + sc.cons[-1][1:]
    for b in sorted(r.randrange(8, sb + 3) for _ in range(r.randrange(1, 5))):
        if r.random() < 0.08:
            dd = client(declaration=r.choice(live), client=ZERO)
            if judge:
                sc.jdoc(b, dd, model=False)
            else:
                sc.gdoc(b, dd, model=False, emitter=office(b))
            continue
        kw = {}
        if r.random() < 0.3:
            kw["until"] = st + r.choice((-1, 0, 1, 50 * DAY))
        if not judge and mb is not None and r.random() < 0.08:
            sc.note(b, r.choice(live), who=r.choice(clients), emitter=other(b), model=False, **kw)
            continue
        sc.note(b, r.choice(live), who=r.choice(clients), emitter=None if judge else office(b), **kw)
        noise(b)
    if not judge:
        for b in sorted(r.sample(range(6, sb + 3), r.choice((0, 0, 1, 1, 2)))):
            ok = r.random() < 0.85
            dd = dues(office(b), bps=r.choice((300, 1000)), note_md="d%d-%d" % (i, b), chainId=sc.chain)
            if r.random() < 0.3:
                dd.pop("split")
                dd["payout"] = A("rv0")
            if r.random() < 0.1:
                dd["chainId"] = sc.chain + 1
            if r.random() < 0.1:
                dd["until"] = dd["from"] + 1
            if not ok:
                dd["bps"] = 0
            sc.gdoc(b, dd, ok=ok, emitter=office(b))
    if mb is not None:
        sc.declare(mb, K0, K1, idx=90); sc.accede(mb, K0, K1, K0, idx=91)
        if mb + 1 < sb and r.random() < 0.3:
            # the second key publishes a covenant of its own in its term, and the seat runs under it
            sc.covenant(block=mb + 1, text="w%d: the second key's covenant" % i, emitter=K1, guild=K1)
    parties = r.sample(clients, r.choice((1, 1, 2, 3) if judge else (0, 1, 1, 2, 3))) + [A("seller")]
    r.shuffle(parties)
    others = [r.randrange(1, 90) for _ in range(r.choice((0, 0, 0, 1, 2)))]
    t = r.random()
    accepted = 0 if t < 0.12 else (st + r.choice((1, 500, 5 * DAY)) if t < 0.4 else None)
    seated = None
    if judge and sc.jk != "judge" and r.random() < 0.6:
        seated = kaddr(r.choice(("judge2", sc.jk)))
    sc.seat(sb, ts=st, parties=parties, others=others, credited=(str(r.randrange(10 ** 9)), str(r.randrange(10 ** 9))),
            accepted=accepted, judge=seated)
    # the registration: what the law asks for, something else, or nothing
    p = predict(sc)
    choice = r.random()
    if "cover" in p and choice < 0.75:
        decls, stand, nxt, _stime = p_lines(sc)
        if p["cover"]["act"] == "referral":
            n = [x for x in sc.docs if x["id"] == p["cover"]["note"]][0]
            cur = p["cover"]["inForce"]
            line = [cur]
            while cur in nxt:
                cur = nxt[cur]
                line.append(cur)
            pick = decls[r.choice(line)]["d"]
            j = p_segment(pick["schedule"], st - n["time"], n["d"].get("until"), st)
            if j is None:
                sc.seatd["payout"] = A("wallet")
            elif "payout" in pick:
                sc.seatd["payout"] = pick["payout"]
            else:
                rows = [(pick["broker"], pick["schedule"][j]["bps"])]
                if "guildPayee" in pick["split"]:
                    rows.append((pick["split"]["guildPayee"], pick["split"]["guildBps"]))
                if r.random() < 0.15:
                    rows = rows[::-1] + [(A("x"), 1)]
                inst(sc, rows)
        else:
            dd = [x for x in sc.docs if x["id"] == p["cover"]["declaration"]][0]["d"]
            if "payout" in dd:
                sc.seatd["payout"] = dd["payout"]
            else:
                inst(sc, [(dd["split"]["payee"], dd["bps"] if r.random() < 0.85 else 1)])
    elif choice < 0.85:
        sc.seatd["payout"] = A("wallet"); sc.terms([])
    elif choice < 0.9:
        sc.seatd["payout"] = None
    if r.random() < 0.08:
        sc.splitd["codeHash"] = r.choice((None, EMPTY_HASH))
    if r.random() < 0.05:
        sc.splitd["terms"] = None
    p = predict(sc)
    case("verdict", [write("inputs", "world_%s_%03d" % ("judge" if judge else "guild", i), sc.data())],
         "a drawn %s world: %s" % ("judge's" if judge else "guild's", p.get("verdict")), p)


def build_random(n_guild, n_judge):
    for i in range(n_guild):
        random_world(i, False)
    for i in range(n_judge):
        random_world(i, True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    RNG.seed(a.seed)
    for cat in ("docs", "bodies", "inputs", "lists"):
        shutil.rmtree(os.path.join(HERE, cat), ignore_errors=True)
        os.makedirs(os.path.join(HERE, cat))
    build_docs()
    build_track()
    build_verdict()
    build_cover()
    build_schedule()
    build_replace()
    build_dues()
    build_judge()
    build_misuse()
    build_overall()
    build_guild_more()
    build_judge_more()
    build_docs_more()
    build_misuse_more()
    build_forms()
    build_witness()
    build_schedule(True)
    build_random(120, 60)
    paths = set(c["path"] for c in MANIFEST)
    for b in BOUNDS:
        assert b["in"] in paths and b["out"] in paths, b
    files = {}
    for cat in ("docs", "bodies", "inputs", "lists"):
        for name in sorted(os.listdir(os.path.join(HERE, cat))):
            with open(os.path.join(HERE, cat, name), "rb") as f:
                files[cat + "/" + name] = hashlib.sha256(f.read()).hexdigest()
    with open(os.path.join(HERE, "manifest.json"), "w") as f:
        json.dump({"seed": a.seed, "cases": MANIFEST, "boundaries": BOUNDS, "files": files}, f, indent=1, ensure_ascii=False)
    verdicts = {}
    for c in MANIFEST:
        if c.get("cmd") == "verdict" and c["predicted"]:
            k = c["predicted"].get("verdict", c["predicted"].get("reason"))
            verdicts[k] = verdicts.get(k, 0) + 1
    print("cases:", len(MANIFEST), dict(_n), "boundaries:", len(BOUNDS))
    print("verdicts:", verdicts)


if __name__ == "__main__":
    main()
