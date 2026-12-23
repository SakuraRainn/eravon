# GaleedRegistry codeHash

Runtime bytecode length: 997 bytes.
codeHash (keccak256 of the runtime bytecode): `0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443`

Settings that produce it (foundry.toml): solc 0.8.28, evm_version cancun,
optimizer on with 200 runs, via_ir true, bytecode_hash none, cbor_metadata
false. Any change to the source or to these settings changes the codeHash;
a reader that pins a registry by codeHash is pinning exactly this.

Interface read by the laws: `galeed/1` section 9.1 reads the event
`Anchored(address indexed sender, bytes32 indexed hash, bytes entry)`, topic 0
`keccak256("Anchored(address,bytes32,bytes)")`, emitted by
`anchorCarried(bytes32,bytes)` and `anchorCarriedMany(bytes32[],bytes[])`,
each of which refuses a call whose entry does not hash (sha256) to its hash,
so that no log of this contract carries bytes that do not match their word;
the hash sits in the calldata at offset 4 (`anchorCarried`) or, under the
canonical ABI encoding, at 4 plus a multiple of 32 (`anchorCarriedMany`'s
elements), which is the containment section 9.1 requires; the contract also
emits for a non-canonical `anchorCarriedMany` encoding that places an element
off every admissible offset, and section 9.1 then declines the log (fixture
14). `galeed.roster/1` section 1 reads the events
`Published(address indexed publisher, bytes32 indexed word, bytes document)`,
emitted by `publish(bytes)` with `word` the keccak256 the contract computes
of the document bytes, and `StatusChanged(address indexed who, bool active)`,
emitted by `setStatus(bool)`. Every document of the family (a roster, a
guild card, a judge document, a guild covenant, a verifier's service
record) is published whole through `publish`; the covenant a judge offers is
an `amanah` entry of the judge's ledger, anchored through `anchorCarried` like
every other entry. The contract holds no state and has no owner.

Fork floor: the pinned build (evm_version cancun) emits PUSH0, so this
codeHash is deployable only on chains at or above Shanghai. A chain below
that needs its own pinned build and its own recorded codeHash; the law
reads registries by the basis's declared addresses or by a class item's
codeHash, so a second build is a deployment convenience and never a grammar
matter.

The suite reads `forge-std` from the repository's `contracts/lib` (`libs`
in `foundry.toml`); the codeHash depends on solc 0.8.28 and the pinned
settings alone, and the suite builds inside the repository or inside a
package that carries that library at the same relative path.

# GaleedSuccessionBook codeHash

Runtime bytecode length: 913 bytes.
codeHash (keccak256 of the runtime bytecode): `0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca`

Settings: the same `foundry.toml` as the registry, and the same rule: any
change to the source or to the settings changes the codeHash, and a reader
that pins the book by codeHash (`galeed.roster/1` section 9) is pinning
exactly this.

Interface read by the laws: `galeed.roster/1` section 4 reads the events
`Declared(address indexed from, address indexed to)`, emitted by
`declare(address)` with `from` the caller, and `Acceded(address indexed
holder, address indexed to, address indexed root)`, emitted by
`accede(address)` with `to` the caller; the contract admits a call exactly
where that section's replay binds a declaration or counts an accession, and
`current(address)` and `root(address)` (the two views `galeed.venue/1`
section 1 declares as `IGaleedSuccessionBook`) return the replay's current
key and root after every call, `pending(address)` and `entered(address)`
its pending key and whether the address has entered the book. The contract
has no owner, no upgrade path, and no external call, reads no registry, and
carries no anchor. The family declares, for each chain, the address of the
book its readers resolve identities on, the mainnet book being the reference
(`galeed.roster/1` section 9); every such book carries this codeHash, and a
venue names its chain's book in `successionBook()`.

# GaleedRouter codeHash

Runtime bytecode length: 3496 bytes.
codeHash (keccak256 of the runtime bytecode): `0x492e67518544e136c69897b93df1555ccf722f438fbb5bbd3d00f9a1f6348986`

Settings: the same `foundry.toml`, and the same rule. Every deployment
carries this runtime code and this codeHash whatever its rule table: the
table is the constructor's argument, kept as the code of a data contract
the constructor creates (the first CREATE of the router's address, its
first byte STOP), and the runtime code holds no immutable, so that a desk
recognises the standard router by this codeHash alone and reads its table
through `rules()`. `rules()` and `route` revert (`ForeignTable`) where the
code at that address is empty or does not begin with STOP, so that the
table this code reads is one nothing can execute or destroy, on any fork.
The codeHash attests the runtime code and nothing else of how the table was
written: init code that creates a table without the constructor's checks
and then returns this runtime code carries the same codeHash, so a desk
reads `rules()` and refuses every table the constructor's checks refuse,
those checks being the rule: among them a table with no rule, a range whose
minimum exceeds its maximum, a mode other than the three, a `WEIGHTED` rule
whose pool is empty or whose weights are not one positive weight per pool
element, a rule of another mode that carries weights, a zero or repeated
pool address, and a table whose encoding, with the STOP byte before it,
exceeds 24,576 bytes (the largest accepted encoding is 24,544 bytes). The
constructor copies memory with `MCOPY` and runs only on a chain at Cancun or
later; the runtime code uses no opcode later than Shanghai's `PUSH0`.

Interface read by the laws: `galeed.venue/1` section 4 calls
`route(RouteView)`, the selector of the `IGaleedRouter` member that section
1 declares, by `staticcall` with the venue's `routeGas()`. The router has no
owner, no upgrade path, no `delegatecall`, and no storage; `route` reads its
argument and the table's code and nothing else, and reverts where no rule
decides. A rule holds where its conditions hold (settlement token, the zero
address matching every token; an inclusive amount range; terms, the zero
word matching every terms; an inclusive rung count range; an inclusive seat
ordinal range); its action draws among its pool, or the panel's members
where the pool is empty, the members already seated or offered on the case
excluded, uniformly (`UNIFORM`) or in proportion to positive weights
(`WEIGHTED`), by the venue's seed with the case id and the seat ordinal, or
by rotation from the place the hash of the case id names (`ROTATION`); the
first rule that holds and finds an eligible member decides. A rule whose
pool is the panel's members draws among the places of `members` and returns
the place it lands on, so that a member the panel lists twice is drawn twice
as often; a rule with its own pool returns its member's first place in
`members`.

Cost: `route` decodes the whole table on every call and then walks the
rules; a rule over the panel's members costs about 1,500 gas per member and,
for every judge seated or offered on the case, about 150 more per member,
rising a little with the panel's size as the call's memory grows, and its
draw then walks the eligible places up to the one it lands on, about 300 gas
each, so that one panel's cost varies with the seed and the case id (a
uniform rule over 128 members with eight seated takes from about 326,000 to
about 361,000 gas); a rule with its own pool adds a scan of `members` per
pool element; and the first touch of the table's account in a transaction
costs 2,500 more than a later one (EIP-2929). The sender of a drawing call
can lower the cost, by the block it chooses and by an access list naming the
table, and cannot raise it above a draw that lands on the last eligible
place with the table untouched. A guild measures that cost on the router it
names against the `routeGas()` of the venues it engages before it engages,
since a draw the gas cannot pay leaves the case with no usable panel, and a
panel that fits at some seeds and not at others lets the sender of each
redraw choose between a draw and no usable panel.

A draw is as unpredictable as the seed the venue hands the router and the
case id: where a party or a block producer can choose either, it can steer
the draw, and the venue's documentation says which seed it hands
(`galeed.venue/1` section 7 item 17). A venue pins a router by its code
hash; an account delegated by EIP-7702 carries the delegation designator
as its code, whose hash pins the delegate's address and none of the
delegate's code, so a guild names a deployed router and never a delegated
account.

# GaleedSplit identity

The public split of `galeed.payout/1` section 8: one standard at one address
on every chain, and one instance per terms.

| value | |
|---|---|
| creation code hash (`keccak256` of the standard's creation code) | `0x407af368b8d188002feabe03fa69891c540ff178e30cf99e090dd97333b1d752` |
| standard's address | `0xefcbf02574be70dbe44d03bcb68317589a48b7bf` |
| standard's codeHash (`keccak256` of its runtime bytecode at that address) | `0xca4ff74f4caca2c377ee1e6122ae83940a87ee31f5447aa1f3c0675ec32b456c` |
| instance's codeHash (`keccak256` of an instance's runtime bytecode) | `0x69d0d6d4ac7b1feaf4d1a8a9e670cdc29c552b9691d33412989e32e7ed73f88d` |

Runtime bytecode length: 4076 bytes for the standard (the limit is 24,576),
45 bytes for an instance.

Settings: the same `foundry.toml` as the registry. The settings leave the
compiler's metadata out of the bytecode, so comments and layout are outside
it; any change to the code or to the settings that reaches the bytecode
changes the creation code, and with it every value above.

How the values follow from one another. The standard is deployed through the
public deployer `0x4e59b44847b379578588920cA78FbF26c0B4956C` with the salt
`keccak256("galeed/split")`
(`0x9a20c180176cdeca8156e12bb25a4d9fc135d8fdb1a259faae965c5bb4a87e55`) and
the creation code, which takes no constructor argument, so that its address
is the last twenty bytes of `keccak256(0xff ‖ deployer ‖ salt ‖ creation
code hash)` on every chain, whoever sends the deployment. The runtime code
holds one immutable, the standard's own address, so its codeHash is the
codeHash at that address and at no other: a copy deployed elsewhere carries
another hash, and a reader that pins the split pins the address and the hash
together. An instance is the EIP-1167 minimal proxy to the standard,
`363d3d373d3d3d363d73 ‖ standard ‖ 5af43d82803e903d91602b57fd5bf3`, created
by the standard with CREATE2 under the salt `keccak256(abi.encode(shares,
rest))`; every instance on every chain carries those forty-five bytes.
`test_identityIsTheOneCodehashRecords` and
`test_instanceIsTheMinimalProxyToTheStandard` of the suite deploy the
standard through the deployer's code and hold the four values and the length
to the constants written in the test file.

Interface read by the laws: `galeed.payout/1` section 9.2 reads
`termsOf(address)` on the standard, the fixed table of the instance a seat's
payout names, and the code hash at the standard's address; a judge's desk
calls `open(Share[],address)` before it registers an instance and
`release(address)` on an instance to settle a token, and anyone may call
either. The parameter the law's interface names `shares` carries the fixed
table (the word `fixed` is reserved in the language). The standard keeps one
thing in storage, the set of the instances it opened, and `termsOf` answers
from that set alone: an address outside it is answered the empty table and
the zero address without being called, whatever code and storage it
carries, a copy of an instance's forty-five bytes with storage written by
its own creation code among them, and no address can make `termsOf` revert.
Beyond the five functions and three events of that section the code carries
`init`, which only the standard calls and only in the transaction that
creates an instance, `terms()`, an instance's own view of what it was
opened with, which `termsOf` reads for the instances of that set, and
`pay(address,address,uint256)`, the one payment of a release, which only the
instance itself calls. The errors are `BadTerms()` (terms outside their
form, from `open` and `addressOf`), `NotStandard()` (a call of the
standard's that reached an instance, `init` from any other sender, or
`init` reaching the standard itself), `NotInstance()` (`release` on an
address with no terms, the standard itself among them), `Busy()` (`release`
entered while it runs), `NoBalance()` (the token did not answer
`balanceOf`), `LowGas()` (below), `NotSelf()` (`pay` from any sender but the
instance), and `Unpaid()` (the transfer inside `pay` was not made; `release`
catches it).

Payment: `release` makes each payment in a call of its own to `pay`. Inside
it the transfer is made where the token's `transfer` does not revert and
answers nothing or an answer whose first word is one; where the token
answers anything else, the transfer is made only if the instance's balance
fell by the amount or more across the call; in every other case the call
reverts and takes with it whatever the token did. A part that is kept
therefore leaves the token's books as they stood before the attempt, and a
token that moves the amount and answers false is paid once. Money that
reaches an instance in the middle of one of its transfers is new money for
the next release where the token answered nothing or true, and undoes the
payment it arrived in, itself included, where the token answered otherwise
and the balance did not fall by the amount all the same. An address that
holds several rows is paid them together and tried once a release, so one
`Held` carries everything kept for it; `Held` states an amount then owed and
is no figure to add up, `owed` is. `galeed.payout/1` section 8.2 states what
follows for the kinds of token it names.

Fork floor: `release` holds its re-entry lock in transient storage (`TLOAD`,
`TSTORE`) and the code copies memory with `MCOPY`, so the split runs only on
a chain at Cancun or later: before it neither `open` nor `release` goes
through.

Gas: before each payment `release` sets aside 10,000 gas for its closing
steps and 50,000 for each row still to come, the rest payee among them and a
row it will skip as well, which is more than booking back a part it could
not pay takes, reverts `LowGas()` where no more than that is left, and gives
the payment's call an equal part of what is left beyond it; so every later
payment has its part whatever the earlier ones burn. A payment that fails
counts as the payee's failure, and its part is kept, only where its call was
given 300,000 gas or more; where it fails in a call given less, `release`
reverts `LowGas()` and nothing changes. A release that went through
therefore paid every payee or kept a part after a call of at least that
size, and the least gas at which a release goes through pays every transfer
that takes up to some 260,000 gas more than a plain token's. A transfer
heavier than its call fails like any other, its part is kept, and a release
sent with more gas pays it. Measured under the gas schedule of Cancun, these
figures being the same under Prague's and Osaka's, with a plain token and
payees that never held it, through the instance's proxy, for one, two, four
and eight rows, every figure being gas of the call to the instance, to which
a transaction adds its own 21,000 and its calldata's, 432 for a token
address without a zero byte: a release that pays everyone uses 152,680,
209,382, 323,269 and 552,975 gas before refunds and goes through from
269,107, 381,371, 605,899 and 1,054,956 gas given; a release that keeps its
first row's part goes through from 806,750, 1,187,835, 1,950,006 and
3,474,348 gas given, of which the unused part returns, and one that keeps a
later part alone from less. The suite holds each of these figures as an
equality. A chain that prices storage otherwise moves every figure of this
paragraph, the three constants staying as they are in the code; a call of
`open` that runs short of gas while it creates the instance reverts whole,
in a narrow band of limits with `Panic(0x01)`, and leaves nothing.