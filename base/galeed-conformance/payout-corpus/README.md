# payout corpus

The generated corpus of `galeed.payout/1` (docs/galeed-payout-v1.md), built
by `gen.py --seed N` from the law and HARNESS-PAYOUT.md. Seed 1 is
committed; `../compare-payout.py` runs a candidate named by `GPO_CANDIDATE`
and the criterion `../payout-py/gpo.py` over `manifest.json`, counts every
divergence and every disagreement with the generator's prediction, checks
the boundary list, prints the first sixty, and exits 1 where it found any.
The generator borrows `../corpus/gen.py`, the `galeed/1` generator, for
signed entries, and needs the interpreter that generator needs.

- `docs/`: one registry publication per file (its `document` bytes in the
  transport hex spelling and its `word`), exercised by `read-doc`. The
  tables of the law's section 3 are taken condition by condition: for each
  a document that fails it and none before it.
- `bodies/`: one ledger entry body per file, exercised by `read-body`, the
  same conditions for the two acts a ledger carries.
- `inputs/`: payout inputs, exercised by `verdict`: scenarios built by hand,
  one for each rule of the law's sections 5 to 10 and for each side of each
  closed boundary. Most rules that do not turn on the carrier have a case
  in a guild's documents and one in a judge's ledger: the schedule scenarios
  and those marked `both_` are one builder run under either carrier, and
  the earlier scenarios of replacement, cover, and the verdict, written with
  a guild's log positions, have their judge's side in cases of their own.
  Then one hundred and twenty drawn worlds of a guild and sixty of a judge.
  A drawn world draws its chain id, a guild key that moves, a chain of
  three blocks a second, a judge's ledger passed to a second key and to a
  third, records that place nothing (another chain's, of a higher or a
  lower id, at a time of its own, a succession and a migration among them;
  a stranger's, an unproven one, a void one, a bare hash before or after the
  bytes), a schedule of four segments, a consent whose block time lies days
  after the notes, at the end of a segment or beside it, a seat the judge
  has not accepted or accepted later, and the registration.
- `lists/`: arrays of verdict words, exercised by `overall`.

`manifest.json` carries the seed; `cases`, every case as `{cmd, args, path,
note, predicted}` or as `{argv, path, note, predicted}` where `argv` is the
whole argument vector after the executable name; `boundaries`, the closed
boundaries of the law, each as `{rule, in, out}`, the paths of one case on
either side; and `files`, the sha256 of every corpus file, so that the
manifest's own sha256 names the corpus. Paths are relative to this
directory; a case whose `predicted` is `null` is harness misuse and the
expected answer is exit code 2 with no output. The seed draws the addresses,
the keys, the digests, and the drawn worlds, and never the list of
hand-built cases.

A verdict case is built as a scenario: the builder writes the input and,
beside it, a model of what the input means (which documents are the
publisher's, where each stands, whether it reads), and the prediction is the
generator's own reading of the law's sections 6 to 10 over that model; every
hand-built scenario also states the verdict it was built to show, which the
generator checks against that reading before it writes the case. The
prediction is never authoritative: where two implementations agree with each
other and disagree with it, the prediction is wrong.

## Closed boundaries (law §14.1's precondition)

The list is the manifest's `boundaries`; `compare-payout.py` refuses a
corpus in which a boundary lacks a case on either side or in which the two
sides' predictions are equal. Each row names the rule by its section and a
phrase. The boundaries of the tables (§3) are witnessed by `read-doc` cases;
those of sections 5 to 10 by `verdict` cases; the order of §10.4 by
`overall` cases. Rules whose failing side the harness cannot spell state no
boundary in this sense: the forms of a payout input are misuse (exit 2) on
their failing side, and the members a table admits beyond its own have no
failing side.
