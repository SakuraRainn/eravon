# gpo convergence harness: command-line contract for galeed.payout/1

The measuring interface shared by every independent implementation of the
payout law (docs/galeed-payout-v1.md). It defines nothing about the law. The
criterion here (`galeed-conformance/payout-py/`) embeds
`galeed-conformance/impl-py/`, the `galeed/1` core, and
`galeed-conformance/roster-py/`, the `galeed.roster/1` core, whose digests
the law's §14.4 carries: the first for `keccak256` and `sha256`, the
canonical form of its answers, and the audit the law's §5.2 reads; the
second for the reader, the decoding of a guild covenant, and the replay of
the succession book. An independent implementation may embed those cores or
its own. One that takes the upstream readings from the frozen cores finds
the registry law's through `gro` (`decode`, `current-at`,
`resolve-identity`; HARNESS-ROSTER.md), handing it the `logs` member of a
payout input as a logs file, which `gro` reads whole since it ignores the
`blockTimestamp` this contract adds; and it finds the view of the law's §5.2
through `ledger-view.py` beside this file, which prints, for an audit input,
what the `galeed/1` core decides: `{"ok":false,"reason":"NO_LABEL"}`, or
`{"ledger":[...],"lineage":[...],"ok":true}` with `lineage` the hex20s of
that law's §7.4 bytewise ascending and `ledger` one object per ledger entry,
bytewise ascending by `entry_id`, carrying `entry_id`, `entry` (the entry's
bytes in the transport hex spelling), and `anchors` (the entry's `ANCHORED`
row, in that row's order). The law's §5.2 takes that view of three kinds of
input: of the audit input a payout input carries, whole, for `NO_LABEL` and
for nothing else; of the chain's input, which holds that input's records
whose `chainId` is `chain`, for the track of §5.4; and of each input at a
record, which holds the chain's records up to that record's block, for
placing a document. An implementation that takes the views from the frozen
core writes each of those inputs to a file of its own, with the same `root`
and `basis` and the records the law says, and hands it to `ledger-view.py`.
`ledger-view.py` is a gauge and no part of any criterion.

All output is one canonical JSON value (`galeed/1` §3.4 form) on stdout, no
trailing newline; the member order of every answer is bytewise over UTF-8
bytes. Exit 0 whenever the program produced its JSON answer (a document that
does not read is an answer); exit 2 with empty stdout for every outcome in
which the command produced no JSON answer: harness misuse, and a refusal
above the sixteen-mebibyte bound. Harness misuse is what HARNESS.md makes it
for `gl1`: a path the command cannot read, absent or otherwise; bad
arguments; an argument beyond a command's own list; no command or an unknown
command; and, in this contract, a file outside the form its command names
below. A command reads every path its arguments name and tests every
constraint this contract places on a named file before it decides anything.
A command's argument list is the token sequence its line below spells,
positional arguments only. The diagnostic an exit 2 writes to stderr is the
implementation's own; only the exit code and the empty stdout are part of
this contract. No command exits with any code but 0 and 2. Sixteen mebibytes
is the bound on each file a command reads; no corpus file exceeds it, no
candidate refuses a file of sixteen mebibytes or less for its size, and
above that bound it may answer or refuse.

## Files

- **the reader** for every file below is the reader of `galeed.roster/1` §1,
  the one HARNESS.md's `gl1 audit` describes: RFC 8259 with five
  restrictions (valid UTF-8; every number an integer in [0, 2^53 − 1] in
  `galeed/1` §3.2's spelling; no repeated member name after escape decoding;
  no lone surrogate escape; nesting depth at most 128). A file the reader
  refuses is misuse. Every form named below is decided on the string the
  reader decoded and never on the escapes the file spelled it with.
- **transport hex**: a string of the two lowercase bytes `0x` followed by an
  even number of hexadecimal digits of either case, `0x` alone spelling the
  empty byte string.
- `<publication.json>`: the root is an object whose `emitter`,
  `blockNumber`, `logIndex`, `document`, and `word` are each present and,
  respectively, hex20, int, int, the transport hex spelling of the log's
  `document` bytes, and hex32; members beyond the five are ignored. Any
  violation is misuse.
- `<body.json>`: the file's bytes are the `body` of a ledger entry whose
  `entryType` is the kind, in any spelling the reader reads. A root that is
  not an object is misuse; every object is decided by the law's §4.2.
- `<input.json>`: a payout input, the law's §2.1, with these spellings:
  `logs` is HARNESS-ROSTER.md's `<logs.json>` form (the four arrays present,
  each element in its form, no two elements of the four arrays sharing
  `(blockNumber, logIndex)`), every element of `publications` carrying in
  addition `blockTimestamp`, an int; `publisher` is an object carrying
  exactly one of `guild`, a hex20, and `judge`, any value (the law's §2.2
  decides what a `judge` that is no audit input yields, and none is misuse);
  `seat` and `split` carry the members and forms of the law's §2.1, a `uint`
  being the law's §1 form. A root that is not an object, a member of the
  five absent, a `publisher` carrying both or neither of its two members,
  and any member outside its form are misuse; members beyond those named
  are ignored.
- `<verdicts.json>`: the root is an array of strings, each one of the six
  verdict words of the law's §10.2; any other root or element is misuse.

Executable name: `gpo`. Commands:

## `gpo read-doc <publication.json>`

The law's §4.1 over the one publication. Output one of:

- `{"ok":false,"token":"E_..."}` with the token §4.1 or the act's table
  names;
- `{"act":"<act>","doc":D,"ok":true}` where `D` carries the members the
  document's table names, as read, and no other: for `referral`, `chainId`,
  `broker`, `from`, `until`, `schedule` (one object per segment, `bps` and,
  where the segment carries it, `days`), `payout` or `split` whichever the
  document carries (`split` as the object of `guildPayee` and `guildBps`
  where the document carries them, and the empty object otherwise), and
  `replaces` and `note_md` exactly where present; for `client`,
  `declaration`, `client`, and `until` exactly where present; for `dues`,
  `chainId`, `bps`, `from`, `until`, `payout` or `split` (the object of
  `payee`), and `note_md` exactly where present; for `consent`, `replaces`
  and `by`; and, for the three acts other than `consent`, `guild` and
  `issued`.

## `gpo read-body <body.json>`

The law's §4.2 over the file's object. Output as `read-doc`'s, `D` carrying
the table's members alone (no `guild`, no `issued`).

## `gpo verdict <input.json>`

The law's §10 over the payout input. Output
`{"ok":false,"reason":"NO_LABEL"}` (the law's §2.2), or the answer of the
law's §10.3: `{"ok":true,"verdict":"..."}` with `reason`, `cover`,
`credited`, and `due` beside them exactly where that section has them.

## `gpo overall <verdicts.json>`

The law's §10.4. Output `{"overall":"<verdict>"}`.
