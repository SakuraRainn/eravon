"""galeed.payout/1: the payout law's predicates, over the frozen galeed/1 core
in ../impl-py and the frozen galeed.roster/1 core in ../roster-py."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "impl-py"))
sys.path.insert(0, os.path.join(HERE, "..", "roster-py"))

from glcanon import Fault as EntryFault, Obj, canon      # noqa: E402
from glcrypto import keccak256, sha256                    # noqa: E402
from glentry import is_hex, is_int, validate              # noqa: E402
import glaudit                                            # noqa: E402
import grolaw                                             # noqa: E402

KIND = "galeed.payout/1"
ACTS = ("referral", "client", "dues", "consent")
ZERO = "0x" + "00" * 20
MOST = 8                # segments of a schedule; rows of a fixed table
MAX_BPS = 10000
MAX_DAYS = 36500
DAY = 86400
MAX_UINT = 2 ** 256 - 1

# s8.3: the public split's standard, as CODEHASH.md records it
STANDARD = "0xefcbf02574be70dbe44d03bcb68317589a48b7bf"
STANDARD_CODE_HASH = "0xca4ff74f4caca2c377ee1e6122ae83940a87ee31f5447aa1f3c0675ec32b456c"

WORST_FIRST = ("broken", "not-as-declared", "undetermined", "pending",
               "registered-as-declared", "out-of-scope")


class Fault(Exception):
    def __init__(self, token):
        super().__init__(token)
        self.token = token


class NoLabel(Exception):
    pass


def _addr(v):
    return is_hex(v, 20) and v != ZERO


def is_uint(v):
    return (isinstance(v, str) and 1 <= len(v) <= 78 and all(c in "0123456789" for c in v)
            and not (len(v) > 1 and v[0] == "0") and int(v) <= MAX_UINT)


# --------------------------------------------------------------------------
# s3: the four tables
# --------------------------------------------------------------------------

def _period(d):
    if "from" not in d or not is_int(d["from"]) or "until" not in d or not is_int(d["until"]) \
            or not d["until"] > d["from"]:
        raise Fault("E_PERIOD")


def _schedule(d):
    v = d.get("schedule")
    if "schedule" not in d or not isinstance(v, list) or not 1 <= len(v) <= MOST:
        raise Fault("E_SCHEDULE")
    out = []
    for i, el in enumerate(v):
        if not isinstance(el, Obj):
            raise Fault("E_SCHEDULE")
        ed = el.dict()
        if "bps" not in ed or not is_int(ed["bps"]) or not 1 <= ed["bps"] <= MAX_BPS:
            raise Fault("E_SCHEDULE")
        if "days" in ed:
            if not is_int(ed["days"]) or not 1 <= ed["days"] <= MAX_DAYS:
                raise Fault("E_SCHEDULE")
            out.append((ed["bps"], ed["days"]))
        elif i == len(v) - 1:
            out.append((ed["bps"], None))
        else:
            raise Fault("E_SCHEDULE")
    return out


def _note(d):
    if "note_md" in d and not isinstance(d["note_md"], str):
        raise Fault("E_NOTE")


def read_referral(d, guild):
    """s3.1.  `guild` says the carrier is a guild's document."""
    if "chainId" not in d or not is_int(d["chainId"]):
        raise Fault("E_CHAIN")
    if "broker" not in d or not _addr(d["broker"]):
        raise Fault("E_BROKER")
    _period(d)
    sched = _schedule(d)
    r = {"chainId": d["chainId"], "broker": d["broker"], "from": d["from"], "until": d["until"],
         "schedule": sched}
    if ("split" in d) == ("payout" in d):
        raise Fault("E_TARGET")
    if "payout" in d:
        if not _addr(d["payout"]) or len(sched) != 1:
            raise Fault("E_TARGET")
        r["payout"] = d["payout"]
    else:
        if not isinstance(d["split"], Obj):
            raise Fault("E_TARGET")
        sd = d["split"].dict()
        if ("guildPayee" in sd) != ("guildBps" in sd):
            raise Fault("E_TARGET")
        r["split"] = {}
        if "guildPayee" in sd:
            if not guild or not _addr(sd["guildPayee"]) or not is_int(sd["guildBps"]) \
                    or sd["guildBps"] < 1:
                raise Fault("E_TARGET")
            for bps, _days in sched:
                if bps + sd["guildBps"] > MAX_BPS:
                    raise Fault("E_TARGET")
            r["split"] = {"guildPayee": sd["guildPayee"], "guildBps": sd["guildBps"]}
    if "replaces" in d:
        if not is_hex(d["replaces"], 32):
            raise Fault("E_REPLACES")
        r["replaces"] = d["replaces"]
    _note(d)
    if "note_md" in d:
        r["note_md"] = d["note_md"]
    return r


def read_client(d):
    """s3.2."""
    if "declaration" not in d or not is_hex(d["declaration"], 32):
        raise Fault("E_DECLARATION")
    if "client" not in d or not _addr(d["client"]):
        raise Fault("E_CLIENT")
    r = {"declaration": d["declaration"], "client": d["client"]}
    if "until" in d:
        if not is_int(d["until"]):
            raise Fault("E_UNTIL")
        r["until"] = d["until"]
    return r


def read_dues(d):
    """s3.3."""
    if "chainId" not in d or not is_int(d["chainId"]):
        raise Fault("E_CHAIN")
    if "bps" not in d or not is_int(d["bps"]) or not 1 <= d["bps"] <= MAX_BPS:
        raise Fault("E_BPS")
    _period(d)
    r = {"chainId": d["chainId"], "bps": d["bps"], "from": d["from"], "until": d["until"]}
    if ("split" in d) == ("payout" in d):
        raise Fault("E_TARGET")
    if "payout" in d:
        if not _addr(d["payout"]):
            raise Fault("E_TARGET")
        r["payout"] = d["payout"]
    else:
        if not isinstance(d["split"], Obj):
            raise Fault("E_TARGET")
        sd = d["split"].dict()
        if "payee" not in sd or not _addr(sd["payee"]):
            raise Fault("E_TARGET")
        r["split"] = {"payee": sd["payee"]}
    _note(d)
    if "note_md" in d:
        r["note_md"] = d["note_md"]
    return r


def read_consent(d):
    """s3.4."""
    if "replaces" not in d or not is_hex(d["replaces"], 32):
        raise Fault("E_REPLACES")
    if "by" not in d or not is_hex(d["by"], 32):
        raise Fault("E_BY")
    return {"replaces": d["replaces"], "by": d["by"]}


# --------------------------------------------------------------------------
# s4: reading a carrier
# --------------------------------------------------------------------------

def act_of(d):
    a = d.get("act")
    if "act" not in d or not isinstance(a, str) or a not in ACTS:
        raise Fault("E_ACT")
    return a


def read_document(pub):
    """s4.1: a registry publication.  Returns (act, doc); raises Fault.  A
    fault raised after the act was read carries the act as `fault.act`."""
    doc = pub["document"]
    if "0x" + keccak256(doc).hex() != pub["word"]:
        raise Fault("E_HASH")
    v = grolaw.read_document(doc)
    if v is None or not isinstance(v, Obj):
        raise Fault("E_JSON")
    d = v.dict()
    if "kind" not in d or d["kind"] != KIND:
        raise Fault("E_KIND")
    act = act_of(d)
    try:
        if act == "consent":
            return (act, read_consent(d))
        if "guild" not in d or d["guild"] != pub["emitter"]:
            raise Fault("E_GUILD")
        if "issued" not in d or not is_int(d["issued"]):
            raise Fault("E_ISSUED")
        if act == "referral":
            r = read_referral(d, True)
        elif act == "client":
            r = read_client(d)
        else:
            r = read_dues(d)
        r["guild"] = d["guild"]
        r["issued"] = d["issued"]
        return (act, r)
    except Fault as f:
        f.act = act
        raise


def read_body(body):
    """s4.2: the body of a ledger entry whose entryType is the kind.  Returns
    (act, doc); raises Fault."""
    d = body.dict()
    act = act_of(d)
    if act == "referral":
        return (act, read_referral(d, False))
    if act == "client":
        return (act, read_client(d))
    raise Fault("E_ACT")


def shown(act, r):
    """A read document as the harness spells it."""
    pairs = []
    for k, v in r.items():
        if k == "schedule":
            v = [Obj([("bps", b)] + ([("days", n)] if n is not None else [])) for b, n in v]
        elif k == "split":
            v = Obj(list(v.items()))
        pairs.append((k, v))
    return Obj([("act", act), ("doc", Obj(pairs)), ("ok", True)])


# --------------------------------------------------------------------------
# s5: a publisher's documents on the chain
# --------------------------------------------------------------------------

class Doc:
    __slots__ = ("id", "pos", "time", "act", "doc")

    def __init__(self, id_, pos, time, act, doc):
        self.id = id_
        self.pos = pos
        self.time = time
        self.act = act
        self.doc = doc          # None for a document of the act that did not read


def consents(logs):
    """s5.3: every consent document of the logs set, as (emitter, replaces,
    by, position, block time)."""
    out = []
    for p in logs.publications:
        try:
            act, r = read_document(p)
        except Fault:
            continue
        if act == "consent":
            out.append((p["emitter"], r["replaces"], r["by"], (p["blockNumber"], p["logIndex"]),
                        p["blockTimestamp"]))
    return out


def in_office(logs, g, keys, p):
    """s5.1: the publication comes from the current key of g's record at its
    own position, as the book's records before it have that record.  `keys`
    is every key g's record ever holds, the only addresses that can be it."""
    return p["emitter"] in keys and \
        grolaw.current_at(logs, g, (p["blockNumber"], p["logIndex"])) == p["emitter"]


def guild_documents(logs, g):
    """s5.1: the guild's documents, each id at its earliest position, read
    as the publication at that position reads."""
    keys = set(grolaw.record_keys(logs, g))
    best = {}
    for p in logs.publications:
        if not in_office(logs, g, keys, p):
            continue
        pos = (p["blockNumber"], p["logIndex"])
        try:
            act, r = read_document(p)
        except Fault as f:
            act = getattr(f, "act", None)
            r = None
            if act is None:
                continue
        if act == "consent":
            continue
        cur = best.get(p["word"])
        if cur is None or pos < cur.pos:
            best[p["word"]] = Doc(p["word"], pos, p["blockTimestamp"], act, r)
    return list(best.values())


class View:
    __slots__ = ("lineage", "ledger", "anchored", "records", "entries", "root", "basis")


def _view(raw):
    """What galeed/1 decides for the audit input `raw`: the lineage (s7.4),
    the ledger entries (s8.1), and each one's counted undiscarded records
    (s8.7 item 5).  Raises NoLabel."""
    try:
        (root, anchors, basis) = glaudit._read_inputs(glaudit.load_input(raw))
        report = glaudit.audit(raw)
    except glaudit.NoLabel:
        raise NoLabel()
    seen = set()
    entries = []
    for a in anchors:
        if a.entry is None or a.entry in seen:
            continue
        seen.add(a.entry)
        try:
            entries.append(validate(a.entry))
        except EntryFault:
            pass
    v = View()
    v.root = root
    v.basis = basis
    v.records = anchors
    v.entries = entries
    v.lineage = frozenset(glaudit._lineage(root, entries, anchors))
    v.anchored = dict((row.dict()["entry_id"], [x.dict() for x in row.dict()["anchors"]])
                      for row in report.dict()["anchored"])
    v.ledger = [e for e in entries if e.eid in v.anchored]
    return v


def _cut(view, keep):
    """The view of the same root and basis over the records `keep` holds."""
    rows = []
    for a in view.records:
        if keep(a):
            pairs = [("chainId", a.chainId), ("blockNumber", a.blockNumber),
                     ("blockTimestamp", a.blockTimestamp), ("tx", a.tx), ("sender", a.sender),
                     ("hash", a.hash), ("verdict", a.verdict)]
            if a.entry is not None:
                pairs.append(("entry", "0x" + a.entry.hex()))
            rows.append(Obj(pairs))
    return _view(canon(Obj([("root", view.root), ("anchors", rows), ("basis", view.basis)])))


def load_view(audit_value, chain):
    """s5.2: the view of the judge's audit input on `chain`: the same root
    and basis over the records of that chain alone.  Raises NoLabel where
    galeed/1 gives the input as it is carried no label."""
    return _cut(_view(canon(audit_value)), lambda a: a.chainId == chain)


def view_at(view, r):
    """s5.2: the view on the chain at the record `r`: over the chain's
    records in `r`'s block and in the blocks before it."""
    return _cut(view, lambda a: a.blockNumber <= r.blockNumber)


def judge_documents(view):
    """s5.2: the payout entries a record of the chain's view places, each at
    the first record that places it."""
    kind = dict((e.eid, e) for e in view.entries if e.etype == KIND)
    on = [a for a in view.records if a.hash in kind]
    on.sort(key=lambda a: (a.blockNumber, a.tx))
    placed = {}
    seen = {}
    for r in on:
        if r.hash in placed:
            continue
        if r.blockNumber not in seen:
            seen[r.blockNumber] = view_at(view, r)
        rows = seen[r.blockNumber].anchored.get(r.hash, ())
        if any(x["blockNumber"] == r.blockNumber and x["tx"] == r.tx for x in rows):
            placed[r.hash] = r
    out = []
    for eid, r in placed.items():
        e = kind[eid]
        try:
            act, d = read_body(e.body)
        except Fault:
            continue
        out.append(Doc(eid, (r.blockNumber, e.seq, eid), r.blockTimestamp, act, d))
    return out


# --------------------------------------------------------------------------
# s6: replacement
# --------------------------------------------------------------------------

class Lines:
    """s6: which declarations stand, where and at what block time each came
    to stand, and what replaced it."""

    def __init__(self, decls, consent_list, guild):
        self.by_id = dict((d.id, d) for d in decls)
        self.stand = {}
        self.time = {}
        self.next = {}
        work = []
        for d in decls:
            if "replaces" not in d.doc:
                self.stand[d.id] = d.pos
                self.time[d.id] = d.time
                work.append(d)
        while work:
            v = work.pop()
            best = None
            for d in decls:
                if d.doc.get("replaces") != v.id or not self.stand[v.id] < d.pos:
                    continue
                at = [(c[3], c[4]) for c in consent_list
                      if c[0] == v.doc["broker"] and c[1] == v.id and c[2] == d.id]
                if not at:
                    continue
                c, ct = min(at)
                if guild:
                    s, t = (d.pos, d.time) if d.pos > c else (c, ct)
                else:
                    s = (max(d.pos[0], c[0]), d.pos[1], d.pos[2])
                    t = d.time if d.pos[0] >= c[0] else ct
                if best is None or s < best[0]:
                    best = (s, d, t)
            if best is not None:
                self.stand[best[1].id] = best[0]
                self.time[best[1].id] = best[2]
                self.next[v.id] = best[1].id
                work.append(best[1])

    def after(self, v):
        """The versions of v's line from v on."""
        out = [v]
        while out[-1].id in self.next:
            out.append(self.by_id[self.next[out[-1].id]])
        return out


# --------------------------------------------------------------------------
# s7: the schedule
# --------------------------------------------------------------------------

def segment(schedule, e, until, seated):
    """s7.2: the index of the segment a seat reads, or None."""
    end = 0
    for i, (_bps, days) in enumerate(schedule):
        if days is None:
            return i
        end += days * DAY
        if e < end:
            return i
    if until is not None and seated <= until:
        return len(schedule) - 1
    return None


def table(v, bps):
    """s9.1: the fixed table a referral version asks for at `bps`."""
    rows = [(v.doc["broker"], bps)]
    if "guildPayee" in v.doc["split"]:
        rows.append((v.doc["split"]["guildPayee"], v.doc["split"]["guildBps"]))
    return rows


# --------------------------------------------------------------------------
# s5.4, s5.5: the seat's track and its venue
# --------------------------------------------------------------------------

def names(venues, quotes, chain, contract, code_hash):
    """s5.5: a covenant's `venues` and `quotes` name the deployment."""
    if venues is not None:
        for el in venues:
            ed = el.dict()
            if ed["chainId"] == chain and ed["codeHash"] == code_hash:
                return True
    if isinstance(quotes, Obj):
        for head in ("%d:%s" % (chain, contract), "%d:%s" % (chain, code_hash)):
            for k in quotes.keys():
                if k == head or (k.startswith(head + ":") and is_hex(k[len(head) + 1:], 20)):
                    return True
    return False


def guild_track(logs, g, chain, seat):
    """s5.4: the seat runs under a covenant the guild's record published
    before it was seated, and that covenant names the deployment."""
    keys = set(grolaw.record_keys(logs, g))
    for p in logs.publications:
        if not p["blockNumber"] < seat["blockNumber"] or not in_office(logs, g, keys, p):
            continue
        try:
            kind, c = grolaw.decode(p)
        except grolaw.Fault:
            continue
        if kind != "guildamanah" or c["guild"] != p["emitter"] or c["chainId"] != chain \
                or c["sha256"] != seat["amanahHash"]:
            continue
        if names(c.get("venues"), c.get("quotes"), chain, seat["contract"], seat["codeHash"]):
            return True
    return False


def named_track(view, chain, seat):
    """s5.4: the seat's judge is a key of the ledger, and the seat runs under
    an `amanah` entry of it that names the deployment."""
    if seat["judge"] not in view.lineage:
        return False
    for e in view.ledger:
        if e.etype == "amanah" and e.eid == seat["amanahHash"]:
            bd = e.body.dict()
            return names(bd.get("venues"), bd.get("quotes"), chain, seat["contract"], seat["codeHash"])
    return False


# --------------------------------------------------------------------------
# s7, s8, s9, s10: cover, destination, verdict
# --------------------------------------------------------------------------

def referral_cover(docs, consent_list, guild, chain, seat):
    """s7.1.  Returns None, or (note, named version, version in force,
    segment index, bps, lines)."""
    decls = [d for d in docs if d.act == "referral" and d.doc is not None
             and d.doc["chainId"] == chain]
    lines = Lines(decls, consent_list, guild)
    best = None
    for n in docs:
        if n.act != "client" or n.doc is None:
            continue
        v = lines.by_id.get(n.doc["declaration"])
        if v is None or v.id not in lines.stand or not lines.stand[v.id] < n.pos:
            continue
        nx = lines.next.get(v.id)
        if nx is not None and not n.pos < lines.stand[nx]:
            continue
        if not v.doc["from"] <= n.time <= v.doc["until"]:
            continue
        if not n.pos[0] < seat["blockNumber"]:
            continue
        if n.doc["client"] not in seat["parties"]:
            continue
        if seat["blockTimestamp"] < n.time:
            continue
        # s6.4: a later version takes the place of the one before it where it
        # stood before the seat's block and the note had not run out under
        # the one before it when it came to stand
        w = v
        for x in lines.after(v)[1:]:
            if not lines.stand[x.id][0] < seat["blockNumber"]:
                break
            t = lines.time[x.id]
            if segment(w.doc["schedule"], t - n.time, n.doc.get("until"), t) is None:
                break
            w = x
        i = segment(w.doc["schedule"], seat["blockTimestamp"] - n.time, n.doc.get("until"),
                    seat["blockTimestamp"])
        if i is None:
            continue
        if best is None or n.pos < best[0].pos:
            best = (n, v, w, i, w.doc["schedule"][i][0], lines)
    return best


def dues_cover(docs, chain, seat):
    """s7.3.  Returns None or the dues declaration."""
    before = [d for d in docs if d.act == "dues" and d.pos[0] < seat["blockNumber"]]
    if not before:
        return None
    d = max(before, key=lambda x: x.pos)
    if d.doc is None or d.doc["chainId"] != chain \
            or not d.doc["from"] <= seat["blockTimestamp"] <= d.doc["until"]:
        return None
    return d


def _answer(verdict, reason=None, cover=None, credited=None, bps=None):
    pairs = [("ok", True), ("verdict", verdict)]
    if reason is not None:
        pairs.append(("reason", reason))
    if cover is not None:
        pairs.append(("cover", cover))
        pairs.append(("credited", str(credited)))
        pairs.append(("due", str(credited * bps // MAX_BPS)))
    return Obj(pairs)


def verdict(inp):
    """s10 over a payout input (s2.1) already in form.  Raises NoLabel."""
    chain = inp["chain"]
    seat = inp["seat"]
    logs = inp["logs"]
    cons = consents(logs)
    if "guild" in inp["publisher"]:
        g = inp["publisher"]["guild"]
        if not guild_track(logs, g, chain, seat):
            return _answer("out-of-scope")
        docs = guild_documents(logs, g)
        guild = True
    else:
        view = load_view(inp["publisher"]["judge"], chain)
        if not named_track(view, chain, seat):
            return _answer("out-of-scope")
        docs = judge_documents(view)
        guild = False

    credited = int(seat["standbyCredited"]) + int(seat["rulingCredited"])
    addresses = []      # the destinations that are an address
    tables = []         # the destinations that are an instance, by its fixed table
    hit = referral_cover(docs, cons, guild, chain, seat)
    if hit is not None:
        n, v, w, i, bps, lines = hit
        e = seat["blockTimestamp"] - n.time
        for x in lines.after(w):
            j = segment(x.doc["schedule"], e, n.doc.get("until"), seat["blockTimestamp"])
            if j is None:
                continue
            if "payout" in x.doc:
                addresses.append(x.doc["payout"])
            else:
                tables.append(table(x, x.doc["schedule"][j][0]))
        cover = Obj([("act", "referral"), ("bps", bps), ("declaration", v.id),
                     ("inForce", w.id), ("note", n.id), ("segment", i)])
        wrong = "broken"
    else:
        d = dues_cover(docs, chain, seat) if guild else None
        if d is None:
            return _answer("out-of-scope")
        bps = d.doc["bps"]
        if "payout" in d.doc:
            addresses.append(d.doc["payout"])
        else:
            tables.append([(d.doc["split"]["payee"], bps)])
        cover = Obj([("act", "dues"), ("bps", bps), ("declaration", d.id)])
        wrong = "not-as-declared"

    def out(word, reason=None):
        return _answer(word, reason, cover, credited, bps)

    payout = seat["payout"]
    if payout is None:
        return out("undetermined", "PAYOUT_UNREAD")
    if payout == ZERO:
        return out("pending")
    if payout in addresses:
        return out("registered-as-declared")
    if tables:
        split = inp["split"]
        if split["codeHash"] is None:
            return out("undetermined", "SPLIT_UNREAD")
        if split["codeHash"] != STANDARD_CODE_HASH:
            return out("undetermined", "SPLIT_ABSENT")
        if split["terms"] is None:
            return out("undetermined", "SPLIT_UNREAD")
        if split["terms"] in tables:
            return out("registered-as-declared")
    if seat["accepted"] == 0:
        return out("undetermined", "NOT_ACCEPTED")
    if any(b <= seat["blockNumber"] for b in seat["others"]):
        return out("undetermined", "EARLIER_SEAT")
    return out(wrong)


def overall(words):
    """s10.4."""
    for w in WORST_FIRST:
        if w in words:
            return w
    return "out-of-scope"
