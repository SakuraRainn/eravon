# GALEED payout law v1 (`galeed.payout/1`)

The payout law: the law by which a judge or a guild declares, in public and
for good, where the fees of certain seats go, and by which any reader
decides from the chain alone whether a seat's registered payout is the one
declared, the same verdict for every reader. A **referral declaration**
shares the fees of a client's cases with the broker who brought the client;
a **dues declaration** takes a share of a pool's cases for the guild. The
destination is an instance of the public split (§8), whose terms carry the
declared shares, or an address the publisher names. Where
[`galeed/1`](galeed-v1.md) says what a ledger entry is,
[`galeed.roster/1`](galeed-roster-v1.md) what a registry document and a
record are, and [`galeed.venue/1`](galeed-venue-v1.md) what a venue reports
of a seat, this law says what the four payout documents are, whose documents
they are and where they stand, how a declaration is replaced, which seats a
declaration covers, where a covered seat's fees are to go, and which verdict
a reader gives. It is self-sufficient in the same sense as its parents:
every predicate a reader needs is stated here in full, and it consumes
`galeed/1` for the forms of that law's §1, the canonical form of its
answers, and that law's audit (§5.2), and `galeed.roster/1` for that law's
reader, its logs set, its decoding of a guild covenant, and its replay of
the succession book (§5.1, §5.4). `galeed/1` §6.8 leaves new entry types to
the family laws, and `galeed.roster/1` §9 lets one registry carry every
kind; this law adds one of each.

The law tests promises already made. It obliges nobody to declare, moves no
money, and reads no contract but the venue's three readings (§2.1) and the
standard's one (§8.1).

**Status.** The law is the set of total predicates in this text. A
conforming implementation agrees with the core named in §14.5 on every
input; until that core is named this text is the criterion. Evolution goes
through `galeed.payout/2`.

**Rule classes.** Three classes appear, and every rule below is marked:

- **[D]** document predicates: decided offline from one document's bytes and
  its carrier (§4), and nothing else.
- **[R]** resolution predicates: decided offline from a payout input (§2.1)
  and nothing else. No predicate of this law consults a chain or a clock;
  what the chain said is inside the input.
- **[O]** obligations: rules a producer or a consuming tool keeps, decided
  by no predicate of this law, carried in no answer, and measured by no
  corpus. §12 is the one section of this class.

---

## 1. Notation

`galeed/1` §1 applies: byte strings, `hex20`, `hex32`, `int`, bytewise
order, `keccak256`, `sha256`, UTF-8, Unix seconds; so do `galeed.roster/1`
§1's reader, publication, logs set, and its sense of a member being present,
and that law's §4.1 declarations and accessions. Where a rule says a member
equals an address or a digest it means the value is a string byte-equal to
that value's spelling under `galeed/1` §1's hex functions, and no predicate
of this law normalizes case. In addition:

- **the kind**: the string `galeed.payout/1`. It is the `kind` of a registry
  document of this law (§4.1) and the `entryType` of a ledger entry of this
  law (§4.2). It begins with no reserved prefix of `galeed.roster/1` §1, so
  a document of the kind is of another kind in every reading of that law;
  and it is none of the eight entry types of `galeed/1` §6, so an entry of
  the kind is an entry under that law's §6.8, and this law reads its body.
- **address**: a `hex20` other than the zero address, the `hex20` of forty
  zero digits.
- **uint**: a string of one to seventy-eight decimal digits, with no leading
  zero unless it is the single digit `0`, whose value is at most 2^256 − 1.
  It spells an amount a venue reports as a `uint256`.
- **block time**: the timestamp of a block in Unix seconds, as the chain
  reports it.
- **`chain`**: the `int` chain id of the chain the seat's deployment lives
  on. The logs set is that chain's, and so is every record, position, and
  block time this law reads: of a judge's audit input it reads the records
  whose `chainId` is `chain` and no other (§5.2), and the whole of it only
  for whether it is an audit input (§2.2).
- **the publisher**: the guild or the judge whose documents the reader asks
  about (§2.1). A verdict speaks of one publisher's documents and of no
  other's.
- **act**: one of the four strings `referral`, `client`, `dues`, `consent`.
  The member `act` says which of the four documents a document is.

---

## 2. The input and the answer

**[R] 2.1 The payout input.** Every resolution predicate is decided from a
**payout input** and nothing else: an object with these five members, one
seat and one publisher to an input.

| member | form | what it carries |
|---|---|---|
| `chain` | int | the chain (§1) |
| `publisher` | object with exactly one of the members `guild` and `judge` | `guild`: a `hex20`, the address the reader names the guild by (§5.1). `judge`: any value; an audit input of `galeed/1` §8 for the judge's ledger is the object of `root`, `anchors`, and `basis` that law's measuring contract spells, and §2.2 decides a value that is none |
| `logs` | a logs set of `galeed.roster/1` §1 scanned on `chain`, in which every publication carries, beside its five members, `blockTimestamp`, an int | the registry's publications and the succession book's declarations and accessions on `chain`; `blockTimestamp` is the block time of the block that carries the log |
| `seat` | object | the seat's facts (below) |
| `split` | object | what the reader read of the public split on `chain` (below) |

`seat` carries twelve members:

| member | form | what it carries |
|---|---|---|
| `contract` | hex20 | the address of the deployment the seat is on |
| `codeHash` | hex32 | `keccak256` of the runtime code at `contract` |
| `judge`, `amanahHash`, `parties` | hex20, hex32, array of hex20 | the members of that name `seatOf` returns for the seat (`galeed.venue/1` §2.3), `parties` in the venue's own order |
| `standbyCredited`, `rulingCredited` | uint | the two credited fields `seatOf` returns |
| `blockNumber`, `blockTimestamp` | int | the number of the block that carries the seat's `Seated` log (`galeed.venue/1` §2.2) and that block's block time |
| `accepted` | int | the `accepted` `seatOf` returns: the Unix second at which the venue counted the judge's acceptance of the seat, zero while the offer stands open (`galeed.venue/1` §2.3, §2.7) |
| `payout` | hex20 or `null` | the payout `accountOf(judge, token)` returns for the seat's `judge` and `token` (`galeed.venue/1` §3), the zero address where none is registered; `null` where the reader could not take the reading |
| `others` | array of int | the block number of every other `Seated` log of the deployment whose `judge` topic is the seat's `judge`, one element per log |

`split` carries two members:

| member | form | what it carries |
|---|---|---|
| `codeHash` | hex32 or `null` | `keccak256` of the code at the standard's address (§8.3) on `chain`, which is `keccak256` of the empty byte string where that address carries none; `null` where the reader could not take the reading |
| `terms` | `null`, or an object whose `fixed` is an array of objects each carrying `payee`, a hex20, and `bps`, an int | the fixed table the standard's `termsOf` (§8.1) answers for `seat.payout`, row for row in the order it answers, the empty array where it answers no terms; `null` where the reader did not or could not take the reading |

An object that lacks one of these members or carries one outside its form is
no payout input, and no predicate of this law is defined on it; members
beyond those named are ignored wherever the input carries an object: at the
root, inside `publisher`, `seat`, `split`, and `terms`, in every record of
`logs`, and in every row of `fixed`; inside `judge`, `galeed/1` §9.4 and
that law's measuring contract decide. The input transports sets where it
carries arrays of records, and the order of `logs`' arrays and of `others`
carries nothing; the order of `parties` and of `fixed` is the venue's and
the standard's.

**[R] 2.2 The answer.** For a payout input, the answer is decided by §10.
Where the publisher is a judge and its `judge` member is no audit input
under `galeed/1` §9.4 (that law's audit answers `NO_LABEL`), the ledger has
no view (§5.2) and the answer is the object
`{"ok":false,"reason":"NO_LABEL"}` and nothing else, whatever the other
members say. Every other answer is an object carrying `ok`, `true`;
`verdict`, one of the six words of §10.2; `reason`, exactly where the
verdict is `undetermined`; and `cover`, `credited`, and `due`, exactly where
a declaration covers the seat (§10.3).

---

## 3. The four documents

A payout document is an object. Each of the four has a table; a document
**reads** when its carrier's steps (§4) and its table's tests pass in the
order written, and otherwise fails with the token of the first test it
fails. Every table admits members beyond its own (§4.3).

**[D] 3.1 The referral declaration** (`act` is `referral`). A publisher's
standing promise to one broker: for every client the broker brings, a share
of the fees of that client's cases goes to the broker, by the schedule and
to the destination written here.

| member | presence | form | what it says |
|---|---|---|---|
| `chainId` | required | int | the chain the declaration governs |
| `broker` | required | address | the broker |
| `from`, `until` | required | int, `until` greater than `from` | the contract period in Unix seconds, both ends included: a client note counts under this declaration where it was placed within the period (§6.3) |
| `schedule` | required | array of one to eight objects | the segments, in order (below) |
| `split` | exactly one of `split` and `payout` | object | the destination is an instance of the public split (§9.1). In a guild's document it may carry `guildPayee`, an address, and `guildBps`, an int of at least 1, both or neither: the guild's own share. In a judge's entry it carries neither |
| `payout` | exactly one of `split` and `payout` | address | the destination is this address |
| `replaces` | optional | hex32 | the id (§5) of the declaration this one replaces (§6.2) |
| `note_md` | optional | string | the publisher's own words |

Each element of `schedule` is an object carrying `bps`, an int from 1 to
10000, the basis points of each case's fees that go to the broker during the
segment, and `days`, an int from 1 to 36500, the segment's length in days.
The last element may omit `days`: that segment has no end. Every other
element carries it.

Order of decision: `chainId` (`E_CHAIN`); `broker` (`E_BROKER`); `from` and
`until`, each present and an int, `until` greater than `from` (`E_PERIOD`);
`schedule`, present, an array of one to eight elements, every element an
object whose `bps` is present and in form and whose `days` is in form where
present and is present in every element but the last (`E_SCHEDULE`); the
destination (`E_TARGET`): exactly one of `split` and `payout` is present; a
`payout` is an address and the schedule then has exactly one element; a
`split` is an object carrying both or neither of `guildPayee` and
`guildBps`, and where it carries them the carrier is a guild's document,
`guildPayee` is an address, `guildBps` is an int of at least 1, and every
element's `bps` plus `guildBps` is at most 10000; `replaces`, where present
(`E_REPLACES`); `note_md`, where present (`E_NOTE`).

**[D] 3.2 The client note** (`act` is `client`). The publisher's record that
one client came through the broker of one declaration.

| member | presence | form | what it says |
|---|---|---|---|
| `declaration` | required | hex32 | the id of the referral declaration the note belongs to |
| `client` | required | address | the client; one note names one address |
| `until` | optional | int | Unix seconds: where the schedule has run out, the note still covers a seat seated at or before this second (§7.2). It lengthens and never shortens |

Order of decision: `declaration` (`E_DECLARATION`); `client` (`E_CLIENT`);
`until`, where present (`E_UNTIL`).

**[D] 3.3 The dues declaration** (`act` is `dues`). A guild's rule that a
share of the fees of its pool's cases goes to the guild. Only a guild
publishes one (§4.2).

| member | presence | form | what it says |
|---|---|---|---|
| `chainId` | required | int | the chain the declaration governs |
| `bps` | required | int from 1 to 10000 | the basis points of each case's fees that go to the guild |
| `from`, `until` | required | int, `until` greater than `from` | the period in Unix seconds, both ends included: the declaration covers a seat seated within it (§7.3) |
| `split` | exactly one of `split` and `payout` | object carrying `payee`, an address | the destination is an instance of the public split whose one fixed row pays `payee` (§9.1) |
| `payout` | exactly one of `split` and `payout` | address | the destination is this address |
| `note_md` | optional | string | the guild's own words |

Order of decision: `chainId` (`E_CHAIN`); `bps` (`E_BPS`); `from` and
`until` (`E_PERIOD`); the destination (`E_TARGET`): exactly one of `split`
and `payout` is present, a `payout` is an address, a `split` is an object
whose `payee` is present and an address; `note_md`, where present
(`E_NOTE`). A dues declaration has no schedule.

**[D] 3.4 The consent** (`act` is `consent`). A broker's word that one
declaration may replace another.

| member | presence | form | what it says |
|---|---|---|---|
| `replaces` | required | hex32 | the id of the declaration that is replaced |
| `by` | required | hex32 | the id of the declaration that replaces it |

Order of decision: `replaces` (`E_REPLACES`); `by` (`E_BY`).

**3.5 Meaning.** A declaration and a note, once placed, are never withdrawn:
no document of this law takes one back, and no predicate reads a later
document as doing so. A referral declaration changes only by replacement,
which the broker of the replaced declaration consents to in a document of
its own (§6.2). A dues declaration is superseded by the next one (§7.3); a
guild ends its dues by a declaration whose period ends at once. What a
declaration promises is where the fees of covered seats are registered to go
(§9); how an address the publisher names divides what it receives is outside
this law.

---

## 4. Carriers

A payout document rides one of two carriers: a document published on the
registry, or an entry of a judge's ledger. A guild's three documents and a
broker's consent ride the registry; a judge's two ride the judge's ledger.

**[D] 4.1 A registry document: `readDocument(p)`.** For a publication `p`
(`galeed.roster/1` §1), decided in this order, the first failure naming the
fault:

1. `keccak256(document)`, spelled as `hex32`, equals `word`: else `E_HASH`.
2. The document bytes are readable by the reader (`galeed.roster/1` §1) and
   the value read is an object: else `E_JSON`.
3. `kind` is present and its value is a string byte-equal to the kind: else
   `E_KIND`. A string that begins `galeed.payout/` and is another string is
   another version of this law, which this law does not read.
4. `act` is present and its value is one of the four acts: else `E_ACT`.
   From this step on the publication is **of that act**, whether or not it
   reads.
5. Where the act is `consent`: §3.4's table. Where it is another act:
   `guild` is present and its value is a string byte-equal to `p`'s
   `emitter` (`E_GUILD`); `issued` is present and an int, Unix seconds, the
   publisher's own statement of when, data for readers (`E_ISSUED`); then
   the act's table, §3.1 with the carrier a guild's document, §3.2, or §3.3.

A publication that passes reads to a document of its act, and its **id** is
its `word`. `blockNumber` and `logIndex` enter no test of this section; §5
reads them.

**[D] 4.2 A ledger entry: `readBody(b)`.** For the `body` `b` of a ledger
entry whose `entryType` is byte-equal to the kind, decided in this order:
`act` is present in `b` and its value is `referral` or `client`: else
`E_ACT`, a body whose act is `dues` or `consent` among those that fail,
since a judge publishes neither; then the act's table over `b`, §3.1 with
the carrier a judge's entry, so that a `split` carrying `guildPayee` or
`guildBps` fails `E_TARGET`, or §3.2. A body that passes reads to a document
of its act, and its id is the entry's `entry_id` (`galeed/1` §2.1). A body
carries no `kind`, `guild`, or `issued` of this law; members of those names
are members beyond the table. A fault of this section is no fault of
`galeed/1` §4.3: the entry is an entry of its ledger all the same
(`galeed/1` §6.8), and this law reads nothing of it.

**4.3 Members beyond a table.** A document may carry members beyond its
table, at the root and inside `split` and inside each element of `schedule`,
under the reader's rules alone on the registry and under `galeed/1` §3 in a
ledger. Such members are data: no predicate reads their meaning. On the
registry what they are is decided by the reader like every other part of the
document, so an unknown member carrying a fraction makes the whole document
unreadable (`E_JSON`).

---

## 5. A publisher's documents

A reader takes one publisher's documents on one chain. Every document has an
**id**, a **position**, and a **time**, and positions of one publisher's
documents are ordered.

**[R] 5.1 A guild's documents.** Let `g` be the input's `publisher.guild`. A
publication `p` of `logs` is **the guild's** iff its `emitter` is
`currentAt(g, (blockNumber, logIndex))` of `galeed.roster/1` §5.2, taken at
`p`'s own position: the current key, there, of the record `g` belongs to
there, as the replay of the succession book's records before that position
has it (`galeed.roster/1` §4.2). A key publishes for the record while it is
in office and at no other time: the documents each key published in its own
term all count, and a key that has handed the record on, or was only offered
it, publishes nothing of the guild's. Whether a publication is the guild's
is decided by the book's records before it and by none after it, so that
nothing the guild or anybody does later takes a document away or adds one.
The reader names the guild by the address its declarations carry in `guild`.
Asked under another address `g'`, the rule reads at each position the
publications of the key `currentAt(g', ·)` gives there: a key that had
handed its record on to the declarations' address before they were published
reads those declarations too, beside the documents of its own term; a key
whose record that address joined only afterwards reads none of them; and a
key that took the record over reads its own publications, those from before
it took over among them, and none of its predecessors' (§12 has a reader ask
under the record's first key and, beside it, under the later ones). No
roster is resolved and no status is read: a guild that retired, or whose
roster no reader can read, has published what it published.

The guild's **documents** are its publications that are of an act other than
`consent` (§4.1 step 4). Two of them with one `word` are one document: its
**position** is the least `(blockNumber, logIndex)` among them,
`blockNumber` compared first; its **time** is the `blockTimestamp` of the
publication at that position; and it **reads** or not as §4.1 decides for
the publication at that position, whatever that section decides for a later
publication of the same bytes. A publication of the same bytes that is not
the guild's places nothing. A document that is of an act and does not read
is an **unread** document of that act, which covers nothing and enters §7.3
alone. Positions of a guild's documents are ordered as pairs, `blockNumber`
first.

**[R] 5.2 A judge's documents.** Let `I` be the input's `publisher.judge`.
For an audit input, `galeed/1` decides a **view**, exactly as that law's §7
and §8 have it: the **lineage**, the set of that law's §7.4; the **ledger**,
the set of ledger entries of that law's §8.1, each with its `entryType`,
`seq`, `body`, and `entry_id`; and for each ledger entry its **records**,
the counted undiscarded anchor records that law's §8.7 item 5 lists for it
under `ANCHORED`, a record that carries no bytes among them. This law reads
nothing else of an audit: no finding, no label, and no other list.

Where `I` is an audit input, this law takes views of it on `chain` alone.
The **chain's input** is the audit input of `I`'s root and basis whose
anchor set holds the records of `I` whose `chainId` is `chain`; its view is
the **view on `chain`**. For a record `r` of the chain's input, the **input
at `r`** is the audit input of the same root and basis whose anchor set
holds the records of the chain's input whose `blockNumber` is at most
`r.blockNumber`: `r`'s own block whole and every block before it. Each
passes the well-formedness test of `galeed/1` §9.4 wherever `I` does, a part
of an anchor set that passes passing; whether an anchor set is complete
under its basis is that law's class [X] and nothing this law reads. A record
of another chain enters neither input; the test of §2.2 alone takes `I`
whole, the records of other chains among it. What a judge's ledger holds on
`chain` is decided by what was anchored on `chain`, a succession, a covenant
entry, and an entry's bytes among it, so that readers who read `chain`
through the same registry, from the same senders, and over the same blocks
(§12) take the same view there, whatever other chains their bases reach and
whatever those chains' clocks say.

A record `r` **places** an entry iff, in the view of the input at `r`, the
entry is a ledger entry and `r` is one of its records. An entry is placed by
what `chain` held at the end of `r`'s block and by nothing that came after:
an entry whose signer joined the lineage in a later block, and an entry
whose bytes `chain` carried only in a later block, is placed by no earlier
record; and an entry a record placed stays placed, whatever a later block
does to the ledger of the view on `chain`.

The judge's **documents** on `chain` are the entries whose `entryType` is
the kind, whose body reads (§4.2), and which some record of the chain's
input places; whether the entry is a ledger entry of the view on `chain` is
not asked. Let `r` be the first record that places it, ascending by
`(blockNumber, tx)`, `tx` compared bytewise. The document's **position** is
the triple `(r.blockNumber, seq, entry_id)` and its **time** is
`r.blockTimestamp`; positions of a judge's documents are ordered as triples,
`blockNumber` first, then `seq`, both numerically, then `entry_id` bytewise.
An entry of the kind that no record places on `chain` is no document on
`chain`, whatever carries it elsewhere: a judge places a document on a chain
by anchoring it there, and a reader of that chain never waits for one placed
elsewhere. An entry of the kind whose body does not read is no document.

**[R] 5.3 Consents.** A **consent** is a publication of `logs`, from any
`emitter`, that reads to a consent document (§4.1). Its position is its
`(blockNumber, logIndex)`. A consent is read from the address that published
it and through no record: the succession book is not consulted, so a broker
consents from the very address a declaration names. Consents ride the
registry of `chain` for both carriers.

**[R] 5.4 The seat's track.** A seat is the publisher's to cover only on the
publisher's own track:

- **A guild's seat** (the publisher is a guild): `logs` holds a publication
  `q` that is the guild's (§5.1), that decodes to a guild covenant `C` under
  `galeed.roster/1` §2.1 and §3b, with `C.guild` equal to `q`'s `emitter`
  and `C.chainId` equal to `chain`, whose text's word, the `sha256` of the
  UTF-8 encoding of `C.text_md` (`galeed.roster/1` §3b.3), equals
  `seat.amanahHash`, whose `blockNumber` is less than `seat.blockNumber`,
  and which names the deployment (§5.5). Any one such publication suffices.
- **A judge's seat** (the publisher is a judge): `seat.judge` lies in the
  lineage of the view on `chain` (§5.2), and the ledger of that view holds
  an entry whose `entryType` is `amanah`, whose `entry_id` equals
  `seat.amanahHash`, and whose body names the deployment (§5.5). The view is
  taken whole: a covenant entry or a succession anchored on `chain` after
  the seat counts like an earlier one, and a later block of a second can
  still take out of the view a succession or a covenant entry that an
  earlier block of that second brought into it (`galeed/1` §7.4); what the
  view holds at the end of a second's last block it holds from then on.

A seat on neither is out of scope for this publisher (§10.1). The two tracks
are those of `galeed.venue/1` §2.4: a seat the parties named runs under an
entry of the judge's own ledger, and a seat drawn from a pool under the
guild's text. Nothing in this test ties the seat's judge to a guild, or a
covenant's text to its author: a publisher that publishes another's covenant
text as its own, or the bytes of an entry of a judge's ledger as a
covenant's text, puts that seat on its own track, and §13 says what a
verdict obtained that way speaks of.

**[R] 5.5 A covenant names a deployment.** A covenant (the body of an
`amanah` entry, `galeed/1` §6.2, or a guild covenant, `galeed.roster/1` §3b)
**names** the seat's deployment iff either holds:

- its `venues` is present and holds an element whose `chainId` equals
  `chain` and whose `codeHash` equals `seat.codeHash`, the way
  `galeed.venue/1` §1 has a covenant declare a venue and a desk recognise it
  by its code;
- its `quotes` is present and has a member whose name is the string `H` or
  the string `H`, a colon, and a `hex20`, where `H` is `chain` spelled as
  `galeed/1` §3.2 spells an int, a colon, and either `seat.contract` or
  `seat.codeHash`: a venue key of `galeed.roster/1` §5.10 that names the
  deployment by its address or by its code. The value under the key is not
  read, and a key that names the chain alone names no deployment.

---

## 6. Replacement

**[R] 6.1 Declarations on the chain.** The publisher's **declarations** on
`chain` are its documents (§5) that read to a referral declaration whose
`chainId` equals `chain`. A referral declaration that governs another chain
is no declaration here, and nothing of this section or of §7.1 reads it.

**[R] 6.2 Standing.** Some declarations **stand**, each from a **standing
position**, decided by this rule and no other:

- A declaration without `replaces` stands, from its own position.
- A declaration `D` with `replaces` is a **candidate** for a declaration `V`
  iff all of these hold: `V` stands and its id equals `D.replaces`; `V`'s
  standing position is less than `D`'s position; and `logs` holds a consent
  (§5.3) whose `emitter` equals `V.broker`, whose `replaces` equals `V`'s
  id, and whose `by` equals `D`'s id. The candidate's **effective position**
  is, for a guild, the greater of `D`'s position and the position of the
  earliest such consent; for a judge, the triple of the greater of `D`'s
  `blockNumber` and that earliest consent's `blockNumber`, `D`'s `seq`, and
  `D`'s `entry_id`.
- Among the candidates for `V`, the one of least effective position
  **replaces** `V`: it stands, and its standing position is its effective
  position. The other candidates replace nothing.
- A standing position has a **standing time**. For a declaration that stands
  from its own position it is the declaration's time. For a replacement `D`
  it is `D`'s time where `D`'s position is the greater of the two its
  effective position was taken from (for a judge, where `D`'s `blockNumber`
  is not less than that consent's), and the `blockTimestamp` of that
  earliest consent otherwise.

A declaration with `replaces` that replaces nothing does not stand: it is no
replacement and no declaration of its own, and it covers nothing, whether it
lacks a consent, names no standing declaration, was placed before the
declaration it names came to stand, or lost to another candidate. A standing
declaration is a **version**; a declaration that stands without `replaces`,
with everything that replaced it in turn, is a **line**, whose versions are
ordered as they replaced one another, and each version's standing position
is greater than its predecessor's. The rule is well founded, since a
replacement is placed after what it replaces came to stand. It is stable
block by block, for both carriers: a publication, a consent, or a record
added in a block of `chain` after every block already read leaves every
document's position and every standing position already decided as it was,
and no record of another chain enters (§5.2).

**[R] 6.3 Notes.** The publisher's **notes** on `chain` are its documents
that read to a client note. A note `N` **attaches** to a version `V` iff
`N.declaration` equals `V`'s id; `V`'s standing position is less than `N`'s
position; where a declaration `D` replaced `V`, `N`'s position is less than
`D`'s standing position; and `N`'s time lies in `V`'s period, `V.from` ≤
time ≤ `V.until`, the period of the version the note names whatever version
is in force. A note attaches to at most one version, and through it belongs
to that version's line.

**[R] 6.4 The version in force.** For a note `N` attached to `V` and a seat,
the **version in force** is found by walking `V`'s line from `V` on. The
version next after the one reached takes its place iff its standing position
has a `blockNumber` less than `seat.blockNumber` and the one reached gave
`N` a segment at the next one's standing time (§7.2, with that standing time
in the place of `seat.blockTimestamp`). The walk stops at the first version
that does not take the place of the one before it, and the version reached
is in force. So no later version of a line revives a note that had run out
under the version before it, whoever consents; a publisher that would cover
the client again places a new note, which stands where it is placed. The
walk finds the version in force and nothing else: the destinations of a seat
are asked by §9.1, which has no such stop.

---

## 7. Cover

**[R] 7.1 A note covers a seat.** A note `N`, attached to a version `V`
(§6.3), **covers** the seat iff all of these hold: `N`'s position has a
`blockNumber` less than `seat.blockNumber`, so that a note in the seat's own
block does not; some element of `seat.parties` equals `N.client`, at any
place in the array; `seat.blockTimestamp` is not less than `N`'s time; and
the version in force (§6.4) gives the seat a segment (§7.2). Where several
notes cover the seat, the one of least position decides, and the others are
not read. The seat is then **covered by a referral declaration**: `N`'s
**named** version is `V`, and the segment and its `bps` are those of the
version in force.

**[R] 7.2 The segment.** For a note `N`, a version `W`, and the seat, let
`e` be `seat.blockTimestamp` minus `N`'s time, in seconds. `W.schedule`'s
segments lie end to end from 0: a segment with `days` runs `days` × 86400
seconds, holding its first second and not its last boundary. The seat's
**segment** under `W` is the first whose end is greater than `e`, or the
last one where it has no `days` and `e` is at or beyond every earlier end.
Where every segment has `days` and `e` is at or beyond the last end: the
seat's segment is the last one where `N.until` is present and
`seat.blockTimestamp` is at most `N.until`, and the seat has no segment
under `W` otherwise. A seat's segment is fixed when it is seated: nothing
later moves it, a withdrawal or a release least of all.

**[R] 7.3 A dues declaration covers a seat.** Where the publisher is a guild
and no note covers the seat, take the guild's documents of act `dues`
(§5.1), read and unread alike, whose position has a `blockNumber` less than
`seat.blockNumber`, and among them the one of greatest position. The seat is
**covered by** that **dues declaration** iff it reads, its `chainId` equals
`chain`, and `seat.blockTimestamp` lies in its period, `from` ≤
`seat.blockTimestamp` ≤ `until`. Only that one is read: where it does not
read, governs another chain, or holds a period the seat falls outside, no
dues declaration covers the seat, an earlier one least of all. A seat is
covered by the dues declaration current when it was seated, and no later one
reaches it. The current one is found by position among the guild's documents
of act `dues` and by no `candidateOf` of `galeed.roster/1`: a publication
that never reached step 4 of §4.1, unreadable bytes and a document of
another kind among them, is no document of the act and takes no place. A
judge's seat is covered by no dues declaration.

---

## 8. The public split

`GaleedSplit` is the family's public split: a contract any judge and any
guild uses as a destination, so that a declared share is paid by code and by
no party's later act. This section states its interface and the properties
its code carries; §8.3 pins the code.

**8.1 Terms and interface.** The **terms** of a split are a **fixed table**,
one to eight rows in order, each a payee, nonzero, and basis points, at
least 1, the basis points together at most 10000, and a **rest payee**,
nonzero. One **standard** contract stands at one address on every chain; for
each terms it opens one **instance**, whose address the terms determine.

```solidity
struct Share { address payee; uint16 bps; }

// the standard
function open(Share[] calldata shares, address rest) external returns (address instance);
function addressOf(Share[] calldata shares, address rest) external view returns (address instance);
function termsOf(address instance) external view returns (Share[] memory shares, address rest);

// an instance
function release(address token) external;
function owed(address payee, address token) external view returns (uint256);

event Opened(address indexed instance, Share[] shares, address rest);
event Paid(address indexed token, address indexed payee, uint256 amount);
event Held(address indexed token, address indexed payee, uint256 amount);
```

- `open` is anyone's to call and takes no value. It reverts `BadTerms()` on
  terms outside their form. Where the instance of the terms exists it
  returns its address and changes nothing; otherwise it creates the instance
  and writes its terms in the same transaction, and emits `Opened`.
- `addressOf` returns the address of the instance of the terms, opened or
  not, and reverts `BadTerms()` like `open`.
- `termsOf` returns the terms of an instance this standard opened, and an
  empty table with the zero address for every other address, whatever code
  and storage that address carries: the standard answers from its own record
  of the instances it opened, and it answers for every address without
  reverting. A reader asks the standard and believes no address about
  itself.
- `release` is anyone's to call. It splits what the instance holds of
  `token` beyond what it keeps for unpaid payees: each row's part is the
  amount times its basis points over 10000, rounded down, and the remainder
  is the rest payee's; then it pays every payee what it is due, an earlier
  unpaid amount included, an address that holds several rows once and all of
  them together. Each payment runs in a call of its own, so that a payment
  that is not made leaves the token's books as they were. A payment is
  **made** where the token's `transfer` does not revert and answers nothing
  or an answer whose first word is the number one; where the token answers
  anything else, it is made only where the instance's balance of the token
  fell by the amount or more across that call. A payment made emits `Paid`;
  every other is undone, the whole amount stays kept for that payee, and
  `release` emits `Held` with what is then kept for it. `release` never
  reverts for a payee's failure, and it takes a failure for the payee's only
  where the payment's call was given 300,000 gas or more: where a payment
  fails in a call given less, or the gas left does not cover what the
  release sets aside for the rows still to come, it reverts `LowGas()` and
  changes nothing. A token that does not answer `balanceOf` makes it revert
  `NoBalance()`.
- `owed` returns what the instance keeps for a payee whose payment was not
  made.

**8.2 Properties.** The standard and every instance have no owner, no
upgrade, no pause, and no privileged address; the code delegates to no
mutable target and never self-destructs. The standard takes in no funds and
moves none: a token sent to its address stays there. An instance holds a
token only between two releases and for a payee it could not pay, and pays
it out under its own terms alone; instances share nothing. Tokens sent to an
instance's address before it is opened are split once it is. Whether a
payment was made is the token's own answer where that answer is nothing or
true, and the token's own books where it is anything else: a token that
returns nothing is paid like any other, a token that moves the amount and
answers false is paid once, and a part that is kept leaves the token's books
as they stood before the attempt. Money that reaches an instance while it is
paying is new money for the next release where the token answers nothing or
true, and where it answers otherwise the payment it arrived in is undone,
and the arrival with it, unless the instance's balance fell by the amount
all the same. A payee that cannot be paid, an address a token's issuer
blocks, a contract that refuses, a hook that burns its gas, delays nobody
else: its amount stays its own until a later release pays it; each payment
of a release is given an equal part of the gas left beyond what the release
sets aside for the rows still to come, so that a payee that burns its part
takes none of another's; and a release that went through has paid every
payee or kept a part after a call of 300,000 gas or more. The least gas at
which a release goes through therefore pays every transfer that call is
enough for; a transfer that needs more is kept, and a release sent with more
gas pays it. The books are written before any payment and `release` refuses
re-entry, so no path pays twice an amount whose payment was made. Neither
contract accepts the chain's native coin by any call. One token's release
reads and moves nothing of another's. A payee may be another instance.

Some kinds of token have stated outcomes and no remedy in this code. A token
that takes a fee out of the amount it transfers is sent each amount whole
and delivers it less the fee. A token that takes a fee from the sender on
top of the amount, or debits the sender more than the amount by rounding,
pays a payee only from a balance that covers the amount and what the token
takes besides: the rows are paid in table order and the rest payee last,
what the token takes besides comes out of what is kept for the payees not
yet paid, and whatever arrives later first makes up what was taken and is
split anew beyond that, so the payee that comes last, ordinarily the rest
payee, finds the balance short and stays unpaid in every release that pays
those before it and in which the token takes anything besides. A token whose
balances shrink by themselves leaves the instance short of what it keeps:
each payee, the rows in table order and the rest payee last, is then paid
whole where the balance covers what it is due and keeps its amount
otherwise, and nothing new is split until the balance again exceeds what is
kept. A token whose balances grow by themselves has the growth split as new
money. A token that answers nothing or true and moves nothing has the amount
split again at the next release. A token whose answer is neither and whose
balance falls inside the same call for a reason of its own has that fall
taken for the payment. An amount due is paid whole, in one transfer: a token
that refuses a transfer of that size, or more than one transfer of a sender
in a block, keeps the payee unpaid for as long as it refuses, and what
arrives meanwhile is added to the amount. What is kept is a number of units
of the token at the address released, and a rescaling of the token's
balances leaves that number as it is: rescaled up while a part is kept, the
units added are split anew, to the other payees' gain; rescaled down, what
arrives later first makes up the shortage, to the gain of the payee the part
is kept for. A token that answers at two addresses is kept one book for each
address: what an instance keeps for a payee under one of them is split again
as new money by a release under the other.

**8.3 Identity.** The standard is deployed through the public deployer
`0x4e59b44847b379578588920ca78fbf26c0b4956c` with the salt `keccak256` of
the ASCII bytes of `galeed/split`, from creation code whose `keccak256` is

    0x407af368b8d188002feabe03fa69891c540ff178e30cf99e090dd97333b1d752

so that its address on every chain is

    0xefcbf02574be70dbe44d03bcb68317589a48b7bf

and whoever deploys it, on any chain that carries the public deployer,
deploys the same code at the same address. The code runs on a chain at
Cancun or later: its re-entry lock is held in transient storage and it
copies memory with an instruction of that fork, so that before it neither
`open` nor `release` goes through. The `keccak256` of its runtime code is

    0xca4ff74f4caca2c377ee1e6122ae83940a87ee31f5447aa1f3c0675ec32b456c

An instance is the forty-five-byte minimal proxy of EIP-1167 to that
address, created by the standard with `keccak256(abi.encode(shares, rest))`
as salt; every instance on every chain carries the same code, whose
`keccak256` is

    0x69d0d6d4ac7b1feaf4d1a8a9e670cdc29c552b9691d33412989e32e7ed73f88d

`galeed-core/contracts/CODEHASH.md` records the four values and how they are
recomputed. The standard's address is the family's declaration of the split
for every chain, as `galeed.roster/1` §9 has the family declare a book for
each chain: a reader reads the code at that address on the chain it reads
and admits it only where its hash is the standard's runtime code hash above
(§9.2).

---

## 9. The destination

**[R] 9.1 Where a covered seat's fees are to go.** A covered seat has a set
of **destinations**, each an address or a fixed table:

- **Covered by a referral declaration** (§7.1), with note `N` and version in
  force `W`: every version `X` of the line from `W` on, later versions that
  came to stand after the seat was seated among them, under which the seat
  has a segment (§7.2, decided with the same `N` and the same `e`, whether
  or not `N` still had a segment when `X` came to stand), contributes one
  destination. Where `X` carries `payout`, the destination is that address.
  Where `X` carries `split`, it is the fixed table whose first row is
  `(X.broker, bps)`, `bps` being the seat's segment's under `X`, followed,
  where `X.split` carries the guild's share, by the row `(guildPayee,
  guildBps)`.
- **Covered by a dues declaration** `D` (§7.3): one destination. Where `D`
  carries `payout`, that address; where it carries `split`, the fixed table
  of the one row `(D.split.payee, D.bps)`.

A fixed table as a destination means: an instance of the public split whose
terms carry exactly that table. The rest payee is the seated judge's to
choose and no part of the destination: what is left after the fixed rows is
the judge's own.

**[R] 9.2 Registered as declared.** A covered seat whose `seat.payout` is an
address is **registered as declared** iff either holds:

- `seat.payout` equals a destination that is an address;
- some destination is a fixed table, `split.codeHash` is the standard's
  runtime code hash (§8.3), and `split.terms.fixed` equals that table: as
  many rows, and row for row the same `payee` and the same `bps`.

A registered payout that is no instance of the standard has an empty `fixed`
and equals no table, an instance that nobody has opened yet among them: the
standard answers for what it opened. `seat.payout` is registered once and
never changed (`galeed.venue/1` §3), so the address it names is final.

---

## 10. The verdict

**[R] 10.1 Order of decision.** For a payout input that has a view where it
needs one (§2.2), the verdict is decided in this order, the first step that
applies giving the answer:

1. The seat is not on the publisher's track (§5.4): `out-of-scope`.
2. No note covers the seat (§7.1) and no dues declaration covers it (§7.3):
   `out-of-scope`. A referral declaration's cover is decided first, so that
   a pool seat a referral declaration covers is not read against the dues.
3. `seat.payout` is `null`: `undetermined`, with the reason `PAYOUT_UNREAD`.
4. `seat.payout` is the zero address: `pending`.
5. `seat.payout` equals a destination that is an address (§9.2):
   `registered-as-declared`.
6. Some destination is a fixed table: `split.codeHash` is `null`:
   `undetermined`, `SPLIT_UNREAD`; else it is not the standard's runtime
   code hash (§8.3): `undetermined`, `SPLIT_ABSENT`; else `split.terms` is
   `null`: `undetermined`, `SPLIT_UNREAD`; else `split.terms.fixed` equals a
   destination's table (§9.2): `registered-as-declared`.
7. `seat.accepted` is zero: `undetermined`, `NOT_ACCEPTED`. A venue may seat
   a judge before the judge accepts (`galeed.venue/1` §2.7), and a payout
   registered before the judge took the seat is no act of the judge's upon
   it.
8. Some element of `seat.others` is at most `seat.blockNumber`:
   `undetermined`, `EARLIER_SEAT`. A venue registers one payout for a judge
   on a deployment (`galeed.venue/1` §3), so a payout that is not this
   seat's destination may have been registered for a seat that came no
   later, and this seat's facts cannot say.
9. Otherwise: `broken` where a referral declaration covers the seat,
   `not-as-declared` where a dues declaration does.

**10.2 The six verdicts.**

| verdict | what it says |
|---|---|
| `out-of-scope` | no declaration of this publisher covers the seat |
| `pending` | covered; no payout registered |
| `registered-as-declared` | covered; the registered payout is a declared destination |
| `broken` | covered by a referral declaration; the registered payout is no declared destination |
| `not-as-declared` | covered by a dues declaration; the registered payout is no declared destination. The matter lies between a member and its guild, and the word is the milder one |
| `undetermined` | covered; a reading is missing, the standard is not on the chain, the judge has not accepted the seat, or the registration may answer for another seat |

`out-of-scope` is decided from the documents and the seat's facts alone and
never turns on a reading that may be `null`. Read again later over `chain`,
a covered seat's verdict is decided anew from what the chain then holds, and
three things move it: the seat's own facts (a payout is registered, the
judge accepts, an instance is opened); the standard coming to stand on the
chain; and the seat's line, which grows only by a later version that the
broker of the version before it consented to (§9.1). The destinations of a
covered seat therefore only grow, and only by a broker's consent:
`registered-as-declared` stays. A `not-as-declared` leaves only for
`registered-as-declared`, where the registered address is an instance that
is then opened. A `broken` leaves the same way, or by a consent: for
`registered-as-declared` where the later version names what is registered,
and for `undetermined` where the later version names a split and the
standard is absent from the chain or unread, until it is read there. A
publisher alone moves neither word except by opening the registered
instance, which anyone may do, and by placing a declaration a broker
consented to before it was on the chain (§12). A reading §10.1 needs and
finds `null` yields `undetermined` for as long as it is `null`. A seat that
is `out-of-scope` for a judge comes onto the track where the covenant entry
is anchored on `chain` by a key of the ledger, or a succession by anyone,
after the seat (§5.4); a guild's covenant precedes the seat, and a guild's
seat off the track stays off it. For a judge, what this paragraph says of a
seat on the track holds of a reading that ends with the last block of a
second: a later block of a second read in part can still take a succession
or the covenant entry out of the view on `chain` (§5.4), and the seat off
the track with it.

**[R] 10.3 The answer's members.** Beside `ok` and `verdict`:

- `reason`, present exactly where the verdict is `undetermined`: one of
  `PAYOUT_UNREAD`, `SPLIT_UNREAD`, `SPLIT_ABSENT`, `NOT_ACCEPTED`,
  `EARLIER_SEAT`.
- `cover`, present exactly where the verdict is not `out-of-scope`. Under a
  referral declaration it is the object of `act`, the string `referral`;
  `note`, the id of the note that decides; `declaration`, the id of the
  version the note names; `inForce`, the id of the version in force;
  `segment`, the index of the seat's segment in that version's schedule,
  counted from 0; and `bps`, that segment's. Under a dues declaration it is
  the object of `act`, the string `dues`; `declaration`, the declaration's
  id; and `bps`, its `bps`.
- `credited` and `due`, present exactly where `cover` is: `credited` is the
  sum of `seat.standbyCredited` and `seat.rulingCredited`, and `due` is
  `credited` times `cover.bps` divided by 10000, rounded down, each spelled
  as a decimal integer in a string, with no leading zero; the sum may exceed
  a uint.

**[R] 10.4 A deployment's verdict.** Over the verdicts of a deployment's
seats, or of any list of seats, the **overall** verdict is the worst one
present, in this order from the worst: `broken`, `not-as-declared`,
`undetermined`, `pending`, `registered-as-declared`, `out-of-scope`; an
empty list gives `out-of-scope`.

---

## 11. Tokens and vocabularies

Every token an answer of this law carries is one of these, and no reader
emits another:

- carriers (§4): `E_HASH`, `E_JSON`, `E_KIND`, `E_ACT`, `E_GUILD`,
  `E_ISSUED`;
- tables (§3): `E_CHAIN`, `E_BROKER`, `E_PERIOD`, `E_SCHEDULE`, `E_TARGET`,
  `E_REPLACES`, `E_NOTE`, `E_DECLARATION`, `E_CLIENT`, `E_UNTIL`, `E_BPS`,
  `E_BY`;
- verdicts (§10.2): `out-of-scope`, `pending`, `registered-as-declared`,
  `broken`, `not-as-declared`, `undetermined`;
- reasons (§10.3): `PAYOUT_UNREAD`, `SPLIT_UNREAD`, `SPLIT_ABSENT`,
  `NOT_ACCEPTED`, `EARLIER_SEAT`; and `NO_LABEL` (§2.2), which is
  `galeed/1`'s;
- the kind `galeed.payout/1`; the acts `referral`, `client`, `dues`,
  `consent`; the salt literal `galeed/split`. The kind, the prefix
  `galeed.payout/`, and the salt literal are literals of the GALEED family,
  registered where the family registers its literals.

---

## 12. Obligations

**[O]** This section binds producers and consuming tools alone and states no
predicate; §2 through §10 decide what a reader sees.

**Publishing.** A guild's tool publishes a payout document through the
registry's `publish`, from the guild's key in office, on the chain the
document governs; a client note is published on the chain of the declaration
it names. The bytes are the canonical bytes of the document's value under
`galeed/1` §3.4, as `galeed.roster/1` §7 has every registry document
written; a reader decides nothing on that, and a document that is not
canonical is a document all the same. A judge's tool appends a payout
document as an entry of the judge's ledger and anchors it on the chain it
governs, a client note on the chain of the declaration it names; an entry
anchored on other chains alone is no document on that one (§5.2). A reader
reads the judge's ledger on a chain from the records one registry carries
there and from no other (§5.2 and Reading below), so a judge's tool anchors
through one registry on a chain, the one its brokers consent through, on
every chain where the judge takes or may take seats under this law, all that
a reader there needs, each with its bytes: the covenant entry the seats
name, every handing on of the ledger, a succession and a migration alike
(`galeed/1` §7.4), and every payout document; and it keeps the bytes of the
ledger's entries from the first to the covenant entry where a reader finds
them, since the root is read from them (Reading below). It anchors a handing
on there before the new key anchors a payout document there, since a record
places only what the chain held at the end of its block, and on every such
chain in the sitting in which it anchors it anywhere. Once the bytes of a
handing on, a succession or a migration, are public on one chain anyone may
anchor them on another, a broker and a reader among them, and the old key
retires there with that record; until someone does, the old key is in office
on that chain, what its holder places there stays placed, and a handing on
its holder anchors there first takes the ledger there, or closes it (§13). A
judge that moves its key also moves its record on the chain's succession
book in the same sitting, since a venue registers a payout for the book's
current key (`galeed.venue/1` §3). A guild publishes a document once and
from the key in office; the bytes published again place nothing new (§5.1).
A guild hands its record only to a key that has published no covenant and no
payout document of its own (§13). A tool refuses to publish a document its
own reading (§4) would refuse.

**The order of acts.** A broker reads the declaration on the chain before it
brings a client. Before it hands the client over it asks, as a reader asks
(Reading below), the question this law answers of the seat it expects: every
address the case will carry in `parties`, the client's among them and each
side's payout address where the venue reports it, seated now before this
judge address, and where the judge is drawn before each judge who may be, on
this deployment under the covenant word the case will carry, with the payout
`accountOf` returns now. It hands the client over where some answer that
counts, and that no later record can take away, is `pending` or
`registered-as-declared` with the broker's own note as the note that decides
(`cover.note`); every other answer that counts is so too, with a destination
in common with it, or is `out-of-scope`; and, the answer being `pending`,
§10 run once more with `accepted` non-zero, a payout that is no destination,
and an empty `fixed`, which is what the standard answers for an address it
did not open, answers `broken`: a breach would then be read as one, which on
a chain without the standard, or behind an earlier seat of the judge's on
the deployment, it would not be; on a venue that can seat a judge twice on
one deployment the judge can bring that about after the broker has asked
(§13). A broker relies on nothing that a later record can change. A judge's
answer is of that kind where the block the broker reads to is the last of
its second (§10.2). Of a guild's answers the first key's is of that kind
once it is `pending` or `registered-as-declared`, and so is a later key's
whose declaration was placed before that key acceded; an answer that counts
only because the first key's answer is `out-of-scope` is not, since the
publisher can end that before the seat: the broker then has the guild
publish its covenant again from the key in office and asks anew, and where
the first key still answers `out-of-scope`, or by the dues, the guild
declares and notes anew from the key in office. A note decides for a seat
whichever of its parties it names (§7.1), so beside the answer the broker
reads the publisher's notes of a position before its own under which a seat
seated now would have a segment: a case in which an address one of them
names is a party is decided by that note and not by the broker's, and the
broker asks again for each case whose parties it had not named. After the
hand-over that list gains nothing under the key whose answer the broker
relies on, since a later note stands behind the broker's and a note that has
run out does not come back (§6.4). Of a judge's ledger the broker keeps the
bytes of the entries it followed to the root (Reading below) and hands them
to whoever reads after it: each is proved by the hash that names it, and
with them any reader reaches the root whatever the judge later shows. A note
that has run out covers no later seat, whatever is published afterwards
(§6.4). A note covers only seats seated in a later block.

**Replacing a declaration.** A publisher that replaces a declaration
publishes the new one first, and the broker consents to a declaration that
is already the publisher's document on the chain (§5), naming its id; either
order of the two is read alike (§6.2), and a broker that consents to bytes
that are not yet the publisher's document, bytes a stranger carried onto the
chain among them, leaves the publisher free to place them at any later time,
after a seat it had broken or after the broker's notes have run out. A
renewal reaches a client only where the declaration and the consent are both
on the chain before that client's note runs out; for every client whose note
ran out before, the publisher places a new note that names the last version
standing on the line, since a note that names a replaced one attaches to
nothing (§6.3). A broker that consents accepts the new version for the seats
already seated as well (§9.1), and looks at them first; it looks as well at
every client already noted and reads each of its notes under the new version
(§7.2), since a segment is counted from the note and not from the
replacement: a note that has no segment under the new version when it comes
to stand is covered by nothing from then on, and no later version brings it
back (§6.4).

**Registering.** A judge's tool registers a covered seat's payout to a
destination of §9.1 and to nothing else, opens the instance before it
registers to it, and reads the standard's `termsOf` for the address before
it sends: a reading of the family's own standard, and of no venue and no
payout address. It refuses to register where it cannot decide the
destination, and where the seats of the judge on one deployment have no
destination in common. For a guild's seat it reads the destinations under
every answer that counts as a reader asks (Reading below), and refuses where
those answers have no destination in common. It registers no signing key as
a rest payee.

**Reading.** Nothing a reader puts in the input is taken from the
publisher's word. The chain is the one the seat's deployment lives on. The
registry is one address, whose code the reader knows for a registry's by its
hash (`galeed.roster/1` §9): `logs` holds the publications of one registry
and the records of that chain's book (`galeed.roster/1` §9), a judge's basis
lists that registry and no other emitter, and a reader never joins the logs
of two registries, another deployment of the same code among them. A broker
reads the registry its declaration stands on; a verdict read from another
registry speaks of what stands there. The range runs from the registry's
first block to the block the reader names. For a judge the root is decided
by the entries and by no word of the judge's: it is the key that signed the
entry at `seq` 0 to which `prev` leads from the covenant entry whose
`entry_id` is the seat's `amanahHash`, entry by entry, each step asking only
that the bytes hash to the `prev` before them and are an entry (`galeed/1`
§4.3), and neither their `seq` nor whether they are ledger entries on
`chain`. Where no record of `chain` carries the bytes of an entry of that
`entry_id`, a guild's word among them, the seat is on no track of a judge's
under any root: the answer is `out-of-scope`, and no root need be found.
Otherwise a reader takes the bytes of those entries from wherever it finds
them, each being what the next one's `prev` hashes, and where it cannot
follow them to `seq` 0 it gives no verdict and a broker does not hand the
client over. The `senders` are every address that sent a record through that
registry in that range, which a reader finds by reading the registry's
`Anchored` logs of every sender; it may leave out an address none of whose
records is of an entry signed by the root or by a key that a succession
signed by the root or by another such key names as `to`, whether or not the
lineage still holds that key, since the records of the other addresses
decide nothing. The input holds the records of `chain` alone: under a basis
of one chain any record of another chain costs the whole input its label
(§2.2). A record of `chain` sent by the root or by a key so named whose
verdict is `UNPROVEN` is a reading that failed, which the reader resolves or
gives no verdict. Beside these the reader takes the venue's `seatOf` and
`accountOf` and its `Seated` logs; the code hash at the standard's address
and the standard's `termsOf`. Where a reading fails for which §2.1 has no
`null`, or two sources that must agree differ (the `judge` of `seatOf` and
the topic of the `Seated` log, say), it gives no verdict on the seat, says
which reading failed, and gives the predicate no input it made up. Beside
every verdict a reader names the publisher it asked about, the registry, the
book, and the last block it read. A reader that asks about a guild asks
under the first key of the guild's record (`galeed.roster/1` §5.3), whose
answer reads what every key of the record published in its term (§5.1), and
beside it under each later key, whose answer counts where the first key's
answer is `out-of-scope` or where the declaration its `cover` names, a
referral's or the dues, was placed before that key acceded; it takes the
worst of the answers that count (§10.4) and says under which key it was
found. On a chain a guild's home added after a move of its record, that
chain's book holds no move (`galeed.roster/1` §7): the reader asks there
under the first key that chain's book gives the record of the key in office,
which until the record moves on that book is the key in office itself. An
answer under any other key that only another chain's book gives the record
is listed apart, with the book it came from, and enters no worst. Beside a
guild's verdict a reader says whether the last roster that is the guild's
under the key asked (§5.1), placed in a block before the seat's, lists the
seat's judge or another key of the judge's record on the chain's book
(`galeed.roster/1` §3.3, §5.3); it counts the seat in an overall verdict
either way, since anyone can seat a judge of its own under a guild's
covenant word (§13) and a guild can leave a member off its roster. Beside
`NOT_ACCEPTED` a reader shows `credited`, which a venue may have credited
before the judge accepted. A reader that shows an instance's `Paid` and
`Held` events shows them for the tokens it knows: anyone can make an
instance emit either under a token of its own making. `Held` carries what is
then kept for the payee: `owed` is the figure, and no sum of `Held` events
is. A desk that sends `release` gives it a gas limit of 3,600,000 or more,
enough under the gas schedules of Cancun, Prague, and Osaka for nine payees
whatever any of them burns, measures again where a chain's schedule differs,
and takes no limit from a simulation alone: a payee of a token that calls
its receiver can accept in a simulation and refuse on the chain, and the
release a simulation sized then reverts `LowGas()`. Where the release
reverts `LowGas()`, or a part is kept for a payee the desk expects the token
to pay, it sends again with more.

---

## 13. Outside the grammar

The following are decided by publishers, brokers, readers, and other laws,
never by this law:

- **Whether to declare, and what.** Nobody is obliged to declare. Shares,
  periods, and schedules are the publisher's.
- **What a reader reads.** A verdict is relative to its input. A reader that
  scans a narrower basis, or fewer logs, sees fewer documents and decides
  from what it saw; this law tests no completeness, and a reader that wants
  the whole of a chain reads the whole of it. Of a judge's ledger a verdict
  on `chain` reads the records that the registry read carries on `chain` and
  no other (§5.2, §12): what the judge anchored on another chain alone, or
  through another emitter, a venue among them, is no part of that verdict, a
  succession and a migration among it. A key retired elsewhere alone, by a
  succession or by a migration, is in office on `chain` until that handing
  on is anchored there, by the judge or by anyone who has the bytes (§12);
  what its holder placed there before that stays placed, and a handing on
  its holder anchored there first takes the ledger on that chain, or closes
  it. The judge then sits there under a fresh key that no succession names
  and that has opened no ledger, and opens that key's own, since a key that
  a succession of its ledger names opens none (`galeed/1` §7.5): another
  root and another publisher to ask about. What a reader infers from a
  verdict about anybody's standing is the reader's.
- **Which publisher a reader asks about.** A verdict speaks of one
  publisher's documents and one seat, and of nothing else. A covenant's text
  is public and so is a ledger: a guild that publishes another guild's text,
  or the bytes of an entry of a judge's ledger, as its own text, and a judge
  whose succession names another judge's key, each bring seats under their
  own documents with no tie of the seat's judge to them behind it, and the
  verdicts they obtain speak of their own declarations. The other way round,
  anyone can seat a judge address of its own under a guild's covenant word
  on a deployment the guild names, the word being the parties' to hand a
  venue (`galeed.venue/1` §2.4): such a seat reads under the guild's
  declarations, `not-as-declared` or, with a noted client among the parties,
  `broken`, though the guild never listed that judge, and §12 has a reader
  say whether it did. A verdict is of one registry as well: what a publisher
  places on another deployment of the registry's code is read by whoever
  reads that one, and joined to nothing; and a contract that lets a caller
  put another address in the publisher's place is no registry, whatever logs
  it emits (`galeed.roster/1` §1), which is why a reader knows one by its
  code (§12). Whether a judge is a member of a guild is read from the
  guild's roster (`galeed.roster/1` §5.4) and from the judge; the family's
  laws record no word of a judge for a guild, and a reader asks about the
  publisher it has reason to.
- **The covenant a case runs under.** The seat's word is the case's own. A
  seat seated under a covenant that does not name the deployment, under
  another covenant of the publisher's that does not, before a key of the
  judge's that the ledger on `chain` does not hold, or on the other track, a
  guild's client seated on a member judge's named track among them, is
  covered by no declaration of this publisher; and a judge whose covenant
  entry is not on `chain` has no seat on its track there until it is. A
  broker asks what the seat it expects would be answered before it hands a
  client over (§12).
- **The address a publisher names.** A `payout` destination is an address;
  `registered-as-declared` then says the fees go to it and nothing of how it
  divides them. A reader shows whether that address carries code.
- **A consent's weight.** The law reads that the address a declaration names
  as broker published a consent naming the two declarations. What stands
  behind that address, and whether its holder was free to consent, is the
  parties'. A broker whose address cannot send a transaction cannot consent,
  and a declaration that names it is never replaced; the publisher declares
  anew for new clients. The consent is read from the address the declaration
  names and through no record (§5.3): a broker that moves its key on the
  succession book still consents from the address it was declared under, and
  whoever holds that address's key can.
- **A client under another address.** A client who deals from an address no
  note names is covered by none. The law reads addresses and nobody's
  identity.
- **Another party's note.** A seat has one cover. Where notes name more than
  one party of a case, the earliest that covers decides (§7.1) and the
  others earn nothing from that seat, whoever placed the earliest and under
  whatever share: two brokers who each bring a side, and a publisher that
  noted a counterparty long before under a declaration of its own making. A
  broker's share is assured against the counterparties no earlier note
  names; it learns of the others by asking with the case's parties and by
  reading the earlier notes (§12).
- **A key with documents of its own.** A key that has published a covenant
  or a payout document and then accedes to a guild's record can give a
  reader two answers that count (§12). Where the two have no destination in
  common for one case, a registration that one answer declares reads
  `broken` under the other, or `not-as-declared` where the other is by the
  dues, a judge's tool refuses to register (§12), and no broker is paid; and
  a renewal, placed after the accession, of a declaration the key placed
  before it stands under that key's name alone. A guild keeps out of both by
  handing its record to a key with no document of its own.
- **The parties a venue reports.** A verdict reads `parties` as `seatOf`
  returns it. The addresses a venue records are frozen for the life of the
  record that holds them (`galeed.venue/1` §1); a venue that let the array
  itself change after the seat would move the verdict with it, and a broker
  reads its venue for that.
- **Several seats on one deployment.** A venue that seats one judge more
  than once on one deployment registers one payout for all of them
  (`galeed.venue/1` §3). Where the seats have no destination in common, at
  most one is met, and §10.1 step 8 keeps a later seat's mismatch from being
  read as a breach. The earlier seat may be of the judge's own making, so on
  such a deployment `EARLIER_SEAT` is the most a later seat's mismatch
  yields, and a broker takes a declaration for such a venue as unassured.
- **A venue's code deployed again.** Anyone can deploy a venue's code a
  second time and open a case there naming a judge. The judge registered
  nothing there, so the seat is `pending` at most; an overall verdict
  (§10.4) over seats a reader did not choose says as much as the choice of
  seats does.
- **Earlier documents of a desk.** Declarations a desk published under kinds
  of its own before this law are read by that desk's own rules and by no
  predicate of this law; this law reads no document but those of the kind.
- **Tokens.** Which tokens a venue settles in is the venue's. §8.2 states
  what the split does with the unusual kinds of token it names.

---

## 14. Freeze and evolution

**14.1** The reference implementation freezes when independently written
implementations, produced from this text and its harness contract alone,
agree with it on every input of a generated corpus, on every answer of every
command the harness contract compares (every reading of a registry document
and of a ledger body with its token or its document, every verdict answer
with its members, and every overall verdict), with every closed boundary of
this text witnessed on both sides by at least one corpus input under every
seed the corpus is generated with, the boundary list being a precondition on
the corpus and never a property claimed of it afterwards; the corpus carries
the list beside itself. No `[O]` rule is in the corpus and the freeze
certifies none. The public split's code is measured by its own suite and
audited apart (§14.6).

**14.2** Once §14.5 names a release digest, agreement with the frozen core
on the corpus is the test anyone can run in seconds, and it is evidence of
conformance and never its definition: conformance is agreement on every
input, and an input outside the corpus on which a reader differs from the
core is a non-conformance the corpus did not catch and a reason to grow it.

**14.3** `galeed.payout/2` is a new kind: a new `kind` for registry
documents and a new `entryType` for ledger entries. A reader of this law
reads no document of another version (§4.1 step 3), and a document read
under this law is read under it forever: a change to any predicate of this
text is `galeed.payout/2`, and the documents of `galeed.payout/1` are
decided by this law for good.

**14.4** This law, `galeed/1`, and `galeed.roster/1` are three laws: a
change to one is never a change to another. This law's core embeds the
`galeed/1` core of the release digest named in that law's §12.5, for
`keccak256` and `sha256`, the canonical form of its answers, and the audit
of §5.2; and the `galeed.roster/1` core of the release digest named in that
law's §10.5, for the reader, the decoding of a guild covenant, and the
replay of the succession book. Those digests are

`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`

for `galeed/1` and

`0x9d0ce54d8b74ca3e97f3e2e5c22200f4eea2b2c3143c6770bee9d453320963d0`

for `galeed.roster/1`; a payout core built on any other is another core. The
venue's readings are those of the interface whose identity `galeed.venue/1`
§10 names,
`0xf97ad599d9d4f5149fb93962c15f18b2f601251f2085358c3117ad8fe5af391e`; this
law reads that interface's `Seated`, `seatOf`, and `accountOf` and embeds
none of it.

**14.5 The core's identity.** Naming a release digest here is the freeze,
and it is the only act that performs it. The release digest of the
`galeed.payout/1` core is

    0x4d2baa62ee7bcab0a6af60b0bdb74b4b65fa0b905d0c6383ff9756fbcbb923b9

named on 2026-12-22: the pure Python implementation in
`galeed-conformance/payout-py/` (two source files: `gpo.py`, `gpolaw.py`;
the language's standard library and the two cores of §14.4, nothing else),
whose release digest `galeed-conformance/criterion-digest-payout.sh`
computes over the two files and the two core digests of §14.4; the corpus,
the harness contract, and the review record beside it say how it converged.
What stands beside the digest is a six-round convergence of three
independent implementations (Rust, Node.js, Python), each written from this
text and its harness contract alone, run unchanged in the closing round at
zero divergences over the corpus on six seeds and unchanged again at zero
over the corpus as the closing round's fold left it, 1,128 cases a seed;
more than 160,000 black-box probes of the core as named, with zero
disagreement; the boundary list of §14.1, 244 boundaries, witnessed on both
sides under every seed; and, for the public split, two consecutive audit
rounds of four seats each on the bytes §8.3 identifies, with no finding of
severity low or above. From the naming the core binds and this text is its
textbook; a dispute about what `galeed.payout/1` says on some input is
settled by running the core on it. A change to either file is a new core and
a new digest named by the same act.

**14.6 The split's identity.** The four values of §8.3 are the public
split's identity, and `galeed-core/contracts/CODEHASH.md` records them with
the compile settings that produce them. A change to the split's code, or to
those settings, that reaches its bytecode changes them, and with them this
text and its core (§9.2 reads the runtime code hash): another split is
`galeed.payout/2`'s to name.
