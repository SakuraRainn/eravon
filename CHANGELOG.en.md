# Changelog

[中文](CHANGELOG.md) | English

## 0.1.5.1

Since 0.1.5.

Preview: not on chain; after downloading, only the checksum is checked.

This version lets you prove an Eravon address to a website and sign in to one with it; orders, payments and exports read the chain faster; a seller's products update themselves when a judge changes the covenant; one payment link can buy several at once; case messages are kept the moment you press send and arrive at once while unlocked. The Android package comes with this version.

### Not verified yet

- **The two links** (address proof and sign-in): the signature, the return address and each refusal have tests, but the full round with a real website has not been walked.
- **Android**: scanning was checked with a picture chosen from the album, not with the camera; the phone's screens were looked at in Chinese only.
- **The faster chain reads** (order lists, payments, exporting terms documents and statements) and **what is left on a key after a rotation**: checked against simulated nodes on one machine; still being checked on real chains.
- **Upgrading from 0.1.5**: that old data reads was checked in the code, place by place; no upgrade has been installed over real data. Export a whole-machine backup in "Settings › Local data" before upgrading.

### Address proof and sign-in links

- **Address proof**: a website can ask you to prove that an Eravon address is yours; confirm it in Eravon, and no transaction is sent. It can be used to review your own orders on Akhuzan Market. The card names the website, the website account and the address; the key of any identity on this device can sign, former keys included.
- **Sign in to a website with Eravon**: a website can ask you to sign in with an Eravon identity; choose one in Eravon and confirm, and no transaction is sent.
- **Only this text is signed**: it names the website, a one-time code, the time it ends and the SHA-256 of the return address, and it goes back only to the website it names. An expired link is not signed; neither link switches the current identity or leaves a record on this device. When the browser did not open, the return address can be copied.
- **Android**: tapping a link opens the same card; the scanner also takes an address proof link, so you can look at the website on a computer and confirm on the phone. A sign-in link is not taken by the scanner: open it on the device where you started.
- **Command line and MCP**: new verbs `<seat>-address-prove` and `<seat>-login-sign`. You agree every time: given `--passcode` with the command, it signs at once; every other way (a credential, a passcode file, MCP) goes to an approval card on the desktop, with *Send automatically* on as well.
- How a website uses them and checks the signature is in section 5.13 of the user manual. 0.1.5 and earlier call both links invalid.

### Preview releases

- **Receive preview releases**: a new switch in "Settings › About" (Android too). It is off on a stable release; a preview turns it on after unlocking when you have not chosen. With it on, checking for updates also lists previews. A preview has no on-chain record: only the checksum is checked after download, and it is never downloaded by itself. A stable release still has to pass its on-chain record before it can be installed.
- **How to install this one**: 0.1.5 does not announce it. Download the package from the release page, check it against `SHA256SUMS.txt` and install over the old one. A later stable release is announced as before.
- **Four-part version**: a preview shows four numbers (such as 0.1.5.1) on the About page, in the version MCP reports and in the package names. The Windows installer holds only the first three, so a preview and the stable release of the same number install over each other.
- **Command line**: new verb `<seat>-settings-update-small --on true|false` (through the open desktop).

### Log index nodes

- **Known chains use the preset log index node by default**: on Ethereum mainnet, OP Mainnet, Base and the three test networks, as long as the chain has one node on the public internet (your own included), logs are asked of the preset log index node `logs.galeed.xyz` first, and that service sees what you look up. In 0.1.5 it was no longer used once all the nodes were your own. A chain whose nodes are all on this machine or a private network does not use it, and the network page says Not in use.
- **Adding and removing**: each chain in "Settings › Network" has a "Log index nodes" group where you add your own, with a remove key at each row's end; one that was filled in for you and that you removed is not put back. On the command line, `settings-log-index-add` and `settings-log-index-remove`.
- **A cell when adding a network**: the Add network sheet, the first run and Android's Add network sheet have a "Log index nodes" cell; it is filled in for a chain the app knows, and can be changed or emptied.

### Reading mainnet

- **Mainnet is read from the block this product's contracts were deployed in**: orders, the board and the registers are read on Ethereum mainnet from the block the succession book landed in, as on the other chains. Before, the reads started at block 0, the log index refused them, and the factory nodes could not read the whole range in pieces, so orders did not load.
- **Log index**: `erc`, `erk`, `erx`, `erq` and `terms-export` take `--log-index` and ask it for logs first; the verbs the desktop runs itself (settings, chain, wallet, message and address book) refuse `--log-index` by name (add one to the settings with `settings-log-index-add`). A log the log index gives counts on a public node only where that node's receipt of its transaction holds it, and a log checked on a node is not checked there again; for a read with a contract address, a node whose receipt does not hold it reads that range itself, and the reading's `left` names the transaction. A read by event alone (no contract address: the order list, the board, successor records) asks only the log index on a chain that has one: when it fails, gives a log a node does not hold, or is behind the range read, the public nodes are not asked; the read fails with `E_CHAIN_LOG_INDEX`, naming the log index node and what it said, and the window and the command line say to try again later or add another log index node. A chain with no log index node asks the public nodes as before. In the per-question file `lane` says the way the question went: `index` for logs asked of a log index node, `node` for a public node (the receipts checking those logs included), and a batch line read ahead gives each question's block range.

### Products update themselves

- **Relisted when a judge changes the covenant**: on the seller seat's timed refresh (with or without the Products page open), while products are on sale, the client checks whether the chosen judges and guilds changed their covenant or quote, whether payment links are about to expire, and whether the payout or deposit address changed; any of these re-signs the product. Notifications show one line per reason, such as "Judge A updated the covenant · 2 products to update", and open the Update products page.
- **Update products page**: lists the products on sale each reason touches and their state; where fees changed, the previous and new fees are side by side. "Update and publish N" first adds up the gas per chain (for N products on one chain, 2N+1 transactions: posting, taking the old version down, and one successor record) and sends nothing when it is short; cancelling on the confirmation sends nothing; when one product fails, the others stay done and you can continue. Company products still go through a proposal.
- **Automatic**: next to "Open on payment" on the product edit page there is a switch, "Re-sign and relist automatically", one per product and on by default (the seat's default is set with `seller-payways-set --auto-relist`). With it on and the fees unchanged, the timed refresh posts the new version, leaves a successor record and takes the old version down, and the notification reads "N updated automatically". This spends gas; turn the switch off to stop it. A product whose fees changed is never updated by itself: review the new fees on the page first.
- **Old links lead to the latest version**: each republish with the product unchanged leaves a successor record for the previous version on the board. When a buyer opens an old link whose version is taken down, expired, or whose judge changed the covenant, the client finds the seller's latest version and shows it, with "Old link · Updated by the seller N times with the product unchanged; this is the latest version" at the top. Only successor records signed by the seller's key count, and a version whose price, windows, refund ladder or descriptions differ is not followed. A link that can still be paid reads nothing more.
- **Old versions are taken down with the update**: after the new version is posted and the successor record is sent, the old version is taken down; while an order paid into the old version is not yet opened, that version stays up this round.
- **Changing the payout or deposit address**: once saved, when products on sale need re-signing and some are not set to update automatically, a dialog asks whether to "Update and publish"; pressing it first waits for that sweep to finish (the page says **Reading products**), then lists the products to update and checks gas; the automatic ones update by themselves.
- **Expiry on the pay page**: the pay page checks on opening whether the version has expired and says so on the page.
- **Command line**: new verbs `seller-product-updates` (products waiting for an update as the last check found them, the lines by reason, gas per chain, the fees digest and when that check ran, `sweptAt`) and `seller-product-refresh` (it checks the products on sale first; without `--send true` it then only previews; changed fees need the `--fees-seen` digest the read gave); `seller-product-save` takes `--auto-open` and `--auto-relist`; `seller-payout-set` and `seller-payways-set --fund` answer which products they touch; `buyer-open` and `buyer-order-sign` answer `followed` when they follow to a newer version and `followUnsought` when no newer version was looked for; `seller-watch --scan true --send true` also runs the automatic updates.
- **The only candidate is picked for you**: when, after the checks, only one judge or guild can be chosen on the pay page, it is picked; you still press pay. `buyer-link-pay` without `--candidate` does the same.
- **Old links end with a key rotation**: an old link follows the latest version under the same seller key only; after a key rotation every product link sent out before it no longer works: publish again and share the new links.

### Product bundles

- **Import a product bundle**: the Products page's main key is now **Import product bundle** (with **New product** beside it), and a bundle can be dropped on the page. A preview comes first: the site it came from, its fingerprint, each product's price, deadlines, ladder, images and description, each judge's fees and the deposit on each chain, and the judges added to the candidate table only by this import (marked "Added by a bundle"). Anything missing (payout address, deposit, node, settlement token, a fee or a judge that cannot be read) is listed with where to fix it. The preview changes neither the candidate table nor the products; **Keep as drafts** saves drafts, and **Publish to N chains** signs and lists each product on each chain, installments in order, an installment whose previous one did not publish left out. A bundle partly published shows "Published k/n" and **Publish the rest**. Importing the same bundle again asks first: open the imported products, or import another copy.
- **Where a judge came from**: a judge added from a product bundle shows on the candidate table which site it came from, with the fingerprint on hover; `seller-candidate-list` answers the same as `from`.
- **Only the fees on screen are signed**: publishing signs the fees the page showed; if a judge changed the quote after the page opened, nothing is signed, the page says the fees changed and shows the old fee, and **Publish with the new fees** signs the new ones.
- **Command line**: new verb `seller-product-import` (`--dry-run true` previews only); `seller-product-publish --bundle <fingerprint>` publishes a whole bundle.

### Buying several at once

- **Quantity**: the pay page adds **Quantity** (1 to 10), and an app's call can carry a quantity. Above 1, that many separate orders are placed one after another, each signed, paid, opened or left for the seller to open, and confirmed on its own; the confirmation card shows the quantity, the amount per order and the total. Before paying, the balance and fees are checked for the whole quantity; if short, no order is signed and the page says how much is missing and how many the balance covers. **Stop** while paying ends after the current order; orders already placed stay, and **Place N more** continues. After a stop, **Quantity** is how many are still to place, and changing it leaves the paid ones alone; an order paid but not opened is opened first when you press pay again, never paid twice; when only that is left, the key says **Open the case myself**. A series, company mode and an offer whose opening deadline is pinned take 1 order at a time.
- **Back to the app**: it returns once, after all are paid, with the quantity and every order's address; orders left for the seller to open share one batch receipt. When the receipts are too long for the system to open the return address in full, it does not return and offers **Copy all receipts**. A seller pastes the batch receipt once, on the Orders page or with `seller-receipt-paste`, and each order is recorded.
- **Command line**: new verb `buyer-link-pay` with `--count`; without `--send true` it answers the total and whether the balance covers it; with `--desktop` the desktop does it, leaving the pay page open in the window alone.
- **Opening with your own gas**: the gas limit of the opening is now set from the chain's estimate after the order's contract is deployed, so an opening with a long roster or a routed guild no longer fails on a limit set too low. The fee shown before paying is an upper bound and is higher than before; what is spent is the same. When, after the deployment, the balance is short or the estimate says it would fail, the opening is not sent: the order stops at paid and not yet opened, with why. Cancelling works the same way.

### Orders

- **Return to source page**: an order paid through another app's call gets **Return to the source page** in its details, opening the original return address (checked again before opening). It began as an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/6>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Order links**: another app can open one order with `eravon://order?…`; it only opens the orders page and never signs or pays. The form is in section 5.13 of the user manual.
- **Faster reads**: an order nobody touched (paid and not opened, expired, cancelled) is no longer looked up in the logs; the orders of several chains are read at the same time; one slow node no longer holds up the whole read.
- **Members follow a change of judge**: after the judge changes or anyone rotates a key, the order's message members and the evidence still to deliver follow on the next refresh, without a message having to be sent first.

### Case messages

- **Sending at once**: pressing send keeps the words on this machine and shows them in the conversation at once, turning while on their way; the members are then checked on chain, and the message is signed and delivered to every recipient in parallel, a tick as each one gets it. After closing the window, restarting or locking, the next open or unlock finishes it; words not signed yet when the app closed are back in the input box (a file has to be chosen again). When the chain cannot be read, nothing is sent and the words go back to the input box with why. Before it goes out it checks that you are still the seat's current key, and if not it is not sent and says "No longer the current key · Not sent". **Resend** seals anew with each member's current key, so one who set up later or changed keys gets it.
- **Receiving at once**: while unlocked the app keeps a live connection to each relay and shows a new message as it arrives, with no timed polling; a dropped connection reconnects and catches up, and each relay's state shows in Settings › Messages and notifications. A chain read that fails no longer holds messages up: a letter that arrives while the chain cannot be read waits and is judged again once it can.
- **When the judge cannot be reached**: when sealing for the judge fails, it says whether the judge's document cannot be found, the judge's ledger cannot be read right now, the ledger has a gap or a fork, the judge's receiving key cannot be used, or the judge has none; the command line also gives the refusal underneath. When the judge changes, what the new judge has not received goes to the new judge, and what the old judge received is sent too; originals that moved are asked to be chosen again.
- **Deliverables**: the deliverable card on the judge line says "Waiting · Sent to the judge once a dispute opens"; an order that ends with no dispute says "Not delivered · The order has ended", and the originals kept here for it are cleared.
- **Motion**: your own message springs from the lower right, others' slide in from the left; the delivery tick pops, evidence cards and the new-message line fade in, the unread count bumps, and **Back to bottom** scrolls smoothly. With reduced motion set in the system, only fades remain.
- **Files too large**: a file over 16 MiB is refused before it is read, naming the limit; a file server refusing a file for its size is named on its own, with a suggestion to choose another file server.
- **Receiving again after taking over**: after taking over writing from another machine, the app reconnects to the relays at once, so messages sent before the takeover arrive as usual.
- **Closing and reopening receiving**: only the seat's current key closes or reopens an order's receiving; a key no longer current is told so and the switch stays as it was. When the switch changes but no other member got the notice, it says **No relay took the message**.
- **A resend that reaches no one is refused**: `message-resend` on the command line and MCP answers `E_MSG_UNSENT` when no member it went to (or the one named by `--to`) got it, judged as a send is.

### Back to mainnet

- **From Base to Ethereum**: ETH on Base and the USDT minted by Base's official bridge can be withdrawn to Ethereum over the official bridge (start, prove, claim; proving and claiming are sent on Ethereum), and Ethereum's USDT can be deposited to Base over the same bridge. When a withdrawal can be claimed is the later of its game's own resolution and the portal's proof wait, and the sheet and reminders say so. Withdrawing with another chain's token address on a chain is refused by name, nothing sent.
- **A proof from the next node**: when withdrawing to mainnet, a proof from the first node that does not match its block is passed over for the next node; it stops only when none matches, saying what each node answered.

### Evidence and orders

- **Evidence from the command line**: `message-evidence` without `--send true` only quotes (the manifest, each file's hash, the fee and the transaction it would send) and writes and sends nothing; with it, it commits, keeps the originals in the data folder and records the delivery to the judge.
- **The same messages are submitted once**: submitting the same messages again (in another order, with the app in another language, or after a key rotation) is recognised: it says they were already submitted and gives the first transaction, and no second one is sent. Only originals kept in the data folder are recognised: what 0.1.5 submitted is not, and counts as a new set. When the originals kept were changed, or a file is missing or was added, the answer is `E_EVIDENCE_CHANGED` with the folder and the transaction.
- **Refused means refused**: sending, writing candidates, exporting, paying, company opening, importing an order file, fund moves, moving a former key's coins and transfers done through the drive door, the command line or MCP answer refused when refused before sending, never done.
- **The orders page no longer hangs**: a read voided while in flight no longer leaves the orders page loading; opening an order from a message still lands on that order after a void.
- **Products whose opening deadline is fixed**: paying the same link again says the link pays one order at a time, instead of answering paid while nothing was paid.

### Other

- **Each node question in a file**: with `ERAVON_ASKS_OUT=<file>` set, the command line, the desktop and its window, MCP and the peer programs that read a chain add one line to that file for each question to a node or a message station (when, the process, the sha256 of where the node is, the method, the block range, how long, how it ended); no address in the clear; unset, nothing is written, and answers and exits stay the same.
- Go keys (such as **Go to Settings › Tokens**, **Go to Settings › Network**) open that section of Settings.
- Publishing from the edit page before it ever showed the fees first stops and shows them; pressing again signs.
- A home the command line wrote, copied to another machine, opens that seat read-only instead of falling into the first run.
- With a program key set and this machine's data folder not found, the answer says the folder cannot be found, with why and the path.
- A refused `vault-init` and a command with a mistyped `--data` no longer leave an empty lock file there, nor make the mistyped folder.
- A node address written as `https://host?apikey=…` (no slash after the host) is refused when added, saying a `/` must follow the host; one kept from before no longer shows its key in errors or on screen.
- A judge whose covenant entry says it is a copy of a guild's covenant has no personal covenant: the candidate table, publishing and paying refuse it by name and it cannot be chosen.
- Key names in hints come from the keys themselves (such as **Export sealed package**), matching the keys.
- On Android, the first-start banner sits at the foot of the page and no longer covers the content.
- **Opening a link no longer freezes the window**: on macOS and Linux, opening a link or showing a file in its folder no longer waits once it is handed over, and on Linux the window no longer hangs until the browser closes; one that fails at once is still reported. From an outside pull request to this repository (<https://github.com/kaptonia/eravon/pull/7>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.
- **Dialog keys**: cancel, close, back, previous and exit always sit at the lower left of a dialog and confirm at the right; Android too.
- **Running a command again when its transaction is not on chain**: when no node holds it, the same command sends the very same transaction again; with higher fees or a new `--gas-limit`, it is signed again at the same nonce with what you gave.
- **What is left on a former key**: the little ETH left after a former key is emptied (no more than 63000 times the current base fee) is no longer listed, and no longer fails the whole refresh.
- **A command run through the desktop** answers with its own result, whatever the window shows at that moment.
- **Reads that hung**: with a node that does not answer, the window no longer stays on Syncing.
- On Android, turning the phone or switching between light and dark no longer clears what you filled in when adding a network.
- **Test mode on three chains**: a home in test mode stands on Ethereum Sepolia, OP Sepolia and Base Sepolia, one for each of an ordinary home's Ethereum mainnet, OP Mainnet and Base; an existing test home takes Base Sepolia when it is opened. USDC and ETH on Base Sepolia are valued from the official price feeds, and ETH can be deposited to it from Ethereum Sepolia through the official bridge.
- **Test mode adds custom networks**: a home in test mode can add a custom network in Settings › Network, with `chain-add` and on the phone, read and removed like a chain added in an ordinary home; a main network still cannot be added, the preset test networks still cannot be removed and the home chain still stays.
- A message sent after the other side has closed case messages shows that member as **Receiving closed**, not as delivered; each send asks the directory whether the other side receives, and when the directory cannot be reached the send fails and can be resent.
- Removing a REST row or log index node no longer in the list answers that the item named is not in the list, not that the settings are malformed.
- In a read that names a block, a node that answers only that the block is not there yet is waited for as a node a block behind, not passed over for a single-source reading.

### Answers and usage that changed

Scripts that read these need a change:

- **What was not done answers `ok:false`**: `seller-watch --send true`, `seller-deploy`, `seller-pending-bump`, `<seat>-vault-rotate`, `<seat>-chain-home`, `<seat>-commit` and `seller-claim` answer a refusal, exit code 1, when one item was not done or was done and not kept; the reason is in `downToken` (`E_SOME_UNDONE` when the reasons differ) and the members of what was done stay. Some of these answered `ok:true` before.
- **`message-send`, `message-send-file`, `message-resend`**: `E_MSG_UNSENT` (exit code 4) when a member did not get it; `E_MSG_CHAIN_UNREAD` when the chain could not be read before sending, and the message is not kept. For a key no longer current, `message-resend` and `message-receiving` answer `E_MSG_NOT_CURRENT`.
- **`message-evidence`**: without `--send true` it no longer writes files to the downloads folder and answers `quote`, `manifest`, `files`, `fee` and the transaction it would send; with it, the files are in the data folder's `evidence` folder and the answer has `folder`, `txHash` and `outbox`.
- **`commit`**: a manifest already on chain is not sent again; it answers the first `txHash` with `already:true`.
- **Commands that read by event alone** (order lists, the board): when the log index node cannot be read they answer `E_CHAIN_LOG_INDEX` (exit code 4) and no longer turn to the public nodes. The verbs the desktop runs itself no longer take `--log-index`.
- **`buyer-open`, `buyer-order-sign`, `buyer-choose`**: when the link's version cannot be paid and the seller has a newer one, they answer the newer one; when it cannot be read, `E_FOLLOW_UNREAD`.
- **`seller-order-show`**: an order not opened yet answers `ok:true` with `agreement` and `status` `null`; `dispute.evidence` no longer counts the delivery (`buyer-show` too).
- **`seller-product-edit`, `seller-product-save`, `seller-product-publish --id`**: they start from the saved draft, not from the version on sale.
- **`settings-rest-remove`, `settings-log-index-remove`**: a row not in the list answers `E_NOT_IN_LIST`.
- **The update verbs**: a new member `takesSmall`; `phase` has a new value `summed` (a preview downloaded, only its checksum checked); `version` can have four parts.
- **`chain-list`, `chain-add`**: for a known chain that uses only your own public nodes, the preset log index node is now in `logIndexes` and no longer counts as idle; `chain-add` also answers `logIndexes`.
- **Node addresses**: one with `?` or `#` right after the host (such as `https://host?key=…`) is no longer taken; a `/` must come first.
- When a node says the replacement is underpriced, the answer is `E_TX_NOT_YET` (exit code 4) and the first transaction is still on its way.

### Upgrading from 0.1.5

- Install over it; existing data is used as it is. Export a whole-machine backup first. On opening old data, the settings' records start block for Ethereum mainnet is rewritten from 0 to the block the succession book was deployed in on mainnet (the column in `chain-list` changes with it); a chain that uses only your own public nodes takes the preset log index node; a home in test mode takes Base Sepolia.
- If the settings hold a node address with `?` or `#` right after the host, that chain says the address is wrong: remove it in "Settings › Network" and add it again with a `/` after the host.
- "Re-sign and relist automatically" is on by default: after a judge updates the covenant, a link expires, or the payout or deposit address changes, products on sale whose fees did not change relist themselves and spend gas. To stop it, turn the switch off on the product edit page, or set the seat's default with `seller-payways-set --auto-relist false`.
- A message 0.1.5 left half sent when it closed goes on being delivered after the upgrade. A reminder of a product about to expire that you marked as handled shows once more.
- **Do not open the same data with 0.1.5 afterwards**: 0.1.5 does not know the records this version adds, drops the new fields when it saves a product draft, and loses letters still waiting to be judged.
- **Windows**: install this version's msi over the old one (choose the same install scope as 0.1.5).
- **Android**: install over the old one (version code 10502, above 0.1.5's 10501; the package must be signed with the same key), and existing data is used as it is.

### Thanks

- [@SakuraRainn](https://github.com/SakuraRainn): [#7](https://github.com/kaptonia/eravon/pull/7), opening a link no longer freezes the window; [#6](https://github.com/kaptonia/eravon/pull/6), an order keeps the return address of the page it came from; [#5](https://github.com/kaptonia/eravon/pull/5), the command line without a window and the Linux server packages (released with 0.1.5, and in this version too).

## 0.1.5

In this release every order has messages: one group for the buyer, the seller and the judge, and a private line from each of buyer and seller to the judge; messages are signed and files travel encrypted through file servers. Once evidence is submitted, the originals reach the judge on the private line by themselves. The wallet can swap USDC to ETH gas-free (on Ethereum mainnet and Base) and move ETH from OP back to Ethereum mainnet. A trade chain can be set as the home chain, and test mode lives on two chains, Ethereum Sepolia and OP Sepolia. Android downloads, verifies and installs new versions inside the app; the Windows installer speaks Chinese and English; and there are new command-line packages for Linux servers.

### Case messages

- **Three lines**: from the moment a case opens, every order has three lines: "Everyone" (buyer, seller and the judge in office), the buyer's private line with the judge and the seller's private line with the judge. Order details add a **Messages** tab, switched between "Everyone" and "Judge". Members are worked out from each party's current key and the judge in office as read on chain; a message from a key that has since been replaced is not taken in or shown, and after the judge changes, earlier messages are not visible to the new judge.
- **Sending and receiving**: send text and files. Each message is signed by its sender, messages and files are end-to-end encrypted, and relays and file servers hold only ciphertext. Before sending, the app checks that you are still that seat's current key, and if not, sends nothing and says so. Delivery shows for each recipient on their own ("Reached the inbox", "Not set up", "Receiving closed", "The relay cannot be reached"), and each can be sent again with **Resend**. Text has no receipt; a file shows as received once the other side has fetched it and checked its hash. Fetched files are saved to the Downloads folder in your user folder. In the member list you come first; a member with a nickname in the address book shows by that nickname, and tapping a member saves a nickname (the judge too) into the address book.
- **Setting up**: **Settings › Notifications** becomes **Messages and notifications**, with a **Receive case messages** master switch and two groups, relays and file servers (relays nos.lol, relay.damus.io and relay.primal.net, file servers nostr.download and files.sovbit.host out of the box; add or remove them, each shows its check result). Once set up, the other two parties of an order can send you messages and files; setting up publishes your messaging address and links it to your identity. Turning the master switch off stops receiving for every order.
- **Mute and Close receiving**: each order can be muted (still received, no reminders) or set to **Close receiving**: messages sent while it is closed are not kept and cannot be recovered, and the other members see that you have closed it. You can open it again at any time.
- **Reminders**: new messages of each order gather into one item under **Notifications** in the sidebar; the **Messages** column at the top of the Notifications page lists the conversations with new messages, and a click opens that line of that order. A message counts as read when it is on screen in its line. While the desktop is locked no messages are received; they are fetched after unlocking.
- **Company sellers**: on an order where a company is the seller, the company is not in the messages; evidence still goes to the judge by **Export sealed package**.

### Evidence

- **Submitted evidence reaches the judge**: submitting evidence still puts the manifest hash on chain; once that submission is read on chain, each original (encrypted) goes to the judge on your private line with the judge by itself, and an evidence card on that line shows "Waiting to land", "Recorded on chain", "Reached the inbox" and "The judge has it" in turn (the judge's side sends its receipt only when all three hashes match). The originals are encrypted into a send record on this machine at submission, so sending goes on after closing the window or restarting.
- **When it cannot be delivered**: the judge has not set up messages, has closed receiving, the relay cannot be reached, the file server refuses, or a file is over the limit: each has its own reason. The send record stays, is sent again by itself once the condition clears, and can be resent by hand. When the judge changes, delivery stops and says to submit again to the new judge. **Export sealed package** still works.
- **Messages as evidence**: **More › Submit as evidence…** on the Messages tab: pick some messages and a conversation transcript is made (HTML, no scripts, no outside resources, the signed originals inside so the judge's side can verify them); it is submitted with the files in the chosen messages, in one transaction on chain. Files in the chosen messages that have not been fetched yet are fetched first.
- **Evidence lines in the group**: when a member submits evidence, the group shows a line that that party submitted evidence to the judge; the line follows the submission records on chain, and one not submitted by a member's address is not shown. On the Dispute tab, evidence the judge submitted reads "Judge".
- **Deliveries and the judge**: a delivery is not sent to the judge; once a dispute opens, the delivery's sealed package goes on the seller's private line to the judge in office by itself.

### Orders and delivery

- **Past a deadline, the state says so**: orders judged by the chain's time take four more states: acceptance overdue, delivery overdue, confirmation closed and ruling overdue. The card's head says what the chain still takes, and the main key becomes **Issue a refund** or **Settle at deadline**; notifications become to-dos that name the next step. When the chain's time cannot be read the state says so instead of guessing by this machine's clock. Past confirmation, **Request refund** is no longer offered, and the command line and MCP `acts` agree; a seller's `acts` past a deadline list `refund`, `advance` and `settle`.
- **Delivery gate**: past the delivery deadline (`E_DELIVER_LATE`), or before the judge has accepted (`E_DELIVER_PHASE`), the window and the command line send nothing and refuse by name.
- **Delivery files and note are optional**: either or both may be left empty; the old refusal for nothing to deliver (`E_DELIVER_EMPTY`) is gone.
- **Contract refusals in words**: a step the contract refuses is headed by what happened (for example "The deadline has passed; the contract refused"); when the node gives no reason, the message says so. Command line and MCP refusals carry a `contractError` member with the contract's error name; a transaction that failed on chain by its receipt has none.
- **Export terms file**: the **Actions** group of an order adds **Export terms file**; the command line adds `terms-export`, with no seat (by `--instance`, or `--terms-hash` with `--seller`, to `--out`), which works from a data folder that never saw the order and writes only when the terms' sha256 equals the terms hash on chain. MCP has it too.

### Wallet

- **Get ETH gas-free**: on Ethereum mainnet and Base, swapping USDC to ETH shows a **Gas-free** switch on the swap form: the trade is filled by the third-party service CoW Protocol, you sign one order and send no transaction, and the service fee comes out of the USDC you pay. It is on by default when this chain's ETH cannot pay the swap fee, off when it can. With it on the form lists the quote, the minimum received, the service fee and the validity; before signing the settlement contract is checked on chain, and only this order's amount is approved; when CoW's quote is below your node's price nothing is submitted. The order can be cancelled from **In transit**; a fill counts once your node reads it. CoW Protocol can see your address and network address and may refuse or delay the order; it cannot move your funds. OP has no such switch; when ETH on OP runs short, the form says to get ETH gas-free on Ethereum mainnet first and then move it to OP.
- **From OP back to Ethereum mainnet**: **Move to mainnet** in the OP group of the network page takes ETH from OP back to mainnet by the official bridge (the wallet command line can also move old USDT on OP back; USD₮0 is not among them). One transaction on OP, then two on Ethereum mainnet: **Prove** once it can be proven, and **Collect** after the challenge period (about 7 days); before starting, the app checks that the mainnet balance can pay those two, and if not, sends nothing. Each step carries its key on the in-transit row and rings under **Notifications** when it can be proven and when it can be collected; when a proof is voided it can be proven again (**Prove again**). The portal's parameters and dispute game are always read from chain. A changed data folder finds the withdrawal again from its transaction hash on OP.
- **Fees include the L1 data fee**: fees on OP and the like are booked as the sum of what the receipt charged, L1 data fee included; one whose node receipt lacks that part is marked incomplete.
- **Other**: in-transit reminders ring once for each flow and step; an in-transit record of a kind the app does not know is listed apart as "Transfer in flight" instead of staying in transit forever.

### Network and data

- **Set home chain**: the "⋯" menu on each chain group's head under **Settings › Network** has **Set as home chain** and **Remove**; setting a home chain moves that trade chain to the top, and another seat in the same data folder that has the chain moves with it. The command line adds `<seat>-chain-home`.
- **Chains of a new identity**: the three chains out of the box, Ethereum mainnet, OP Mainnet and Base, are all trade chains (Base was a wallet chain), and the setup's network item reads "Ethereum mainnet / OP Mainnet / Base". A key made during first-run setup is not placed on any chain until the network step picks the chains.
- **Test mode on two chains**: a test-mode identity lives on Ethereum Sepolia and OP Sepolia and publishes on OP Sepolia by default; these two chains cannot be removed or set as the home chain. An older test identity only on Sepolia gets OP Sepolia when opened.
- **Log index nodes**: each preset chain comes with one log index node, used only to read logs; each chain on the network page can add or remove them. When all of a chain's nodes are your own, the preset one is marked "Not in use" and is no longer used.
- **Move the data folder**: **Settings › Local data** adds **Move to an empty folder**, which moves the whole data folder into an empty folder and reads and writes there. Switching to an empty folder makes a new data folder there, and the old folder's data stays where it was.
- **No plain-text notifications**: when no system notifications are available and no notification file is set, notifications are no longer written to `notify.log` in the data folder; such a plain-text file left by an earlier version is deleted at unlock.

### Identity

- **Recovery words on a full page**: importing at first run, **Settings › Identity › Import** and **Recover the passcode with the recovery words** on the lock screen all use the same full page as creating an identity: 12 numbered boxes, a pasted phrase fills them all, hidden by default with an eye to show; a word not in the English word list is marked by its number, and the import key stays grey with the reason.

### Interface and desktop

- **Sidebar**: **Pending** moves between **Export** and **Notifications**; the seller's **Payment methods** page is gone and its payout address row moves to the **Deposit and payout** section of the **Wallet** page, hidden while **Use the seller key as the payout address** is on. The old page name `payways` still works in the drive gate and the command line and lands on the wallet page.
- **This app's licence**: **Settings › About** adds a **This app's licence** fold (`LICENSE-NOTICE`, `LICENSE`, `LICENSE-CC0`): the protocol and specification are in the public domain (CC0 1.0) and the client is MIT; the installer's licence page and the licence files in the package come from the same source.
- **Wording**: the English "Give it up" now reads "Void"; the interface text has been reworked once more with the shared components, and error messages first say what happened, then what to do.
- **Requests through the desktop**: when the desktop has just opened and its first chain read is not finished, command-line and AI-app requests through the desktop wait for it instead of answering that it is not synced yet.

### Windows

- **Installer in two languages**: the `.msi` installer holds Chinese and English, showing Chinese pages when the Windows display language is Chinese and English otherwise.
- **System notifications**: the Windows version now uses system notifications (the 0.1.4 Windows version wrote notification text to `notify.log` in the data folder).

### Linux server packages

- **Command line without a window**: two new Linux server packages, `eravon-0.1.5-linux-x86_64-musl.tar.gz` and `eravon-0.1.5-linux-aarch64-musl.tar.gz`, hold only the command-line program `eravon` (no window, statically linked, needing no system libraries) and the licence files, for those who work with the command line and AI apps (`eravon mcp`) on a server or a machine without a desktop. Unpack and put `eravon` on your `PATH`. The windowless command line and the Linux server packages began as an outside pull request to this project's public repository (<https://github.com/kaptonia/eravon/pull/5>, by [@SakuraRainn](https://github.com/SakuraRainn)); thank you.

### Android

- **In-app update**: **Settings › About** can **Download update**: it fetches the package for this device's architecture, checks `SHA256SUMS.txt`, then checks the publisher's record on Ethereum mainnet, and only then offers **Install**, handing it to the system installer; it can be cancelled; a download cut off midway starts over next time, and a package already downloaded and verified stays installable after a restart. A failed check, an unreadable mainnet and a failed install (blocked by the system, a different signature, too little space, an unsupported device and so on) each have their own reason. The first install goes to system settings: please turn on **Allow from this source** for Eravon.
- **Background reminders are not lost**: a reminder from the background watch counts as given only once the system has really shown the notification; one that was not shown (notification permission withdrawn, channel turned off) is given again in the next round. When the background watch cannot read the chain, opening the app shows a reminder.
- **Case messages**: a floating button at the bottom right of order details (with the unread count) opens that order's messages on a full page; the messages icon next to the bell in the home page's top bar opens the **Messages** page, listing the conversations of all open orders, newest first, with unread ones marked. Submitting as evidence and the **Messages and notifications** settings are as on the desktop. The phone does not receive messages in the background, only while the app is open.
- **Other**: adding an identity can choose test mode; entering recovery words uses a full page; an order's overdue states are as on the desktop.

### Command line and AI apps

- **Case messages**: both seats add 17 verbs: `message-lines`, `message-list` (`--after` pages by the order this machine received them in), `message-inbox`, `message-status`, `message-read`, `message-send`, `message-send-file`, `message-resend`, `message-fetch`, `message-mute`, `message-receiving`, `message-evidence`, `settings-messages`, `settings-inbox-add`, `settings-inbox-remove`, `settings-files-add`, `settings-files-remove`; answers carry each message's delivery state and reason, file fetch state, and the evidence's on-chain state and judge receipt. Without the desktop open, the reading verbs pull the relays once before answering. Those sent in your own name (sending messages, sending files, resending, closing and reopening receiving, setting up and the master switch) stop at the desktop's approval card under "Queue only". Refusals add the `E_MSG_*` family. Also added: `buyer-order-label`, and both seats' `order-label` take `--role judge` (a nickname for the order's judge in office).
- **Evidence**: `commit` with `--manifest-dir` or `--kit` also starts delivery and answers `outbox` (record id, delivery state and reason); evidence lines in `message-list` carry `state` and `why`.
- **Wallet**: `wallet-quote` and `wallet-swap` take `--gasless true|false`; the new verb `<seat>-wallet-swap-cancel` cancels an order (a sending verb); `wallet-bridge --from-chain 10 --to-chain 1` starts a withdrawal from OP to mainnet (ETH, or old USDT with `--token`), and `wallet-bridge-next` answers a withdrawal with `await-game`, `provable`, `proven`, `finalizable` or `reprove`; `wallet-flows` adds members for each kind; each `wallet-tx` entry adds `l1Fee` and `feePartial`. Refusals add a few `E_GL_*` and `E_FLOW_*` names.
- **Network and data**: new verbs `<seat>-chain-home`, `settings-log-index-add`, `settings-log-index-remove` and `home-move`; each `chain-list` row adds `home`, `logIndexes` and `logIndexesIdle`; `vault-init` and `vault-rebuild` take `--test-mode`, and `vault-init` takes `--mnemonic-out`; a new key's `--chain` accepts the home's own custom chains; the `home-change` answer adds `fresh`.
- **Orders**: `terms-export` with no seat; each row of the order list and order details adds `lead`, and `state` adds the four overdue states.
- **Changed answers or usage** (scripts that read them need changing): `wallet-balance` no longer takes `--usd` (the flag never did anything); `settings-cli-path` answers `state` as a lowercase name (`on`, `off`, `taken`, `provided`, `unsupported`), the explanation in `stateSays`; `<seat>-update-*` and the drive gate's update block no longer have a `checking` phase and add a `checking` boolean instead; a direct send that every node refuses answers `E_SEND_REFUSED` (exit code 1, with each node's own words) instead of `E_UNREACHABLE`; `BOOK_NOT_WHOLE` and `CLI_QUEUE_ONLY` refused through the desktop each exit 1 with their own name; refusals through a node (`E_V_DOWN`) carry `contractError`.
- **Other**: the refusal names `contract` lists are complete (the lower layers' closed sets and the names the program gives itself); with a credential, `seller-receipt-paste` opens cases by the switch and `buyer-confirm` and `buyer-dispute` sign as with the passcode, and a wrong passcode or an expired credential is refused by name instead of only recording; eleven refusals that were in Chinese only now follow the language; MCP has tools for this release's new verbs.

### Upgrading from 0.1.4

- Install over it; your data is used as it is, with no step by hand. The settings file's format has not changed; on opening the old data, each preset chain gets its log index node, Base gets its starting block for records, and a test identity only on Sepolia gets OP Sepolia.
- **Base becomes a trade chain**: for an identity that added Base, Base turns from a wallet chain into a trade chain after the upgrade, and products can be published and orders placed on it.
- **Case messages need setting up**: after the upgrade, set them up under **Settings › Messages and notifications** to send and receive.
- **Once upgraded, do not open the same data with the old version**: 0.1.4 does not know the records of case messages and evidence waiting to be sent; it cannot tell what this version's gas-free swaps and OP withdrawals in transit are, shows them in transit forever, and cannot remove their chain; and 0.1.4 still treats Base as a wallet chain.
- **Windows**: install the 0.1.5 msi over the old one, choosing the same scope as for 0.1.4 (for the current user or for all users); data stays in `%LOCALAPPDATA%\ERAVON\`. The plain-text notification file `notify.log` that 0.1.4 left in the data folder is deleted at the first unlock, with nothing for you to do.
- **Command-line scripts**: drop `--usd` from `wallet-balance`; scripts reading `state` from `settings-cli-path` or `phase` from the update verbs, or telling a refused direct send by `E_UNREACHABLE`, need changing.
- **Android**: install over 0.1.4 (version code 10501, above 10401; it must be signed with the same key); your data is used as it is. Later versions can be downloaded and installed under **Settings › About**.

## 0.1.4

In this release the wallet swaps and bridges: new identities get Base as a wallet chain, and Arbitrum or a chain of your own can be added as one; USDC moves between mainnet, OP, Base and Arbitrum by Circle CCTP, and the network page deposits mainnet ETH to an L2. There is also an address book, a new order number, an update check on the desktop and on Android, and a Windows installer.

### Wallet

- **Wallet chains**: a chain is now a trade chain or a wallet chain. A wallet chain does wallet work only (balances, sending, swapping, bridging): no products are published and no orders placed on it, and a payment link opened on one is refused with "A wallet chain supports wallet features only; you cannot publish items or place orders on it". Base comes with USDC, USDT, DAI, EURC and WETH, Arbitrum with USDC, USDT0, DAI and WETH.
- **Swap**: the wallet page, buyer's and seller's, has "Swap", through Uniswap on mainnet, OP, Base and Arbitrum, quoted from your own nodes. "Max slippage" is 0.1% to 1.0%, 0.5% by default; "Deadline" 10, 20 or 30 minutes, 20 by default. The form lists "Minimum received", how the token is approved, the route and the fee, and marks a price impact of 1% or more. Only this amount is approved; a token that takes a signed permit has it sent with the swap. If at the press the price is below the form's minimum, or one more approval would be needed, nothing is sent and the new quote is written back to the form; a second swap waits while one on the same chain is unfinished. A mainnet swap goes only to MEV Blocker by default; when the node list lacks it the form says so and offers "Send with current nodes" or "Add MEV Blocker".
- **Wrap and unwrap**: on the same form ETH and WETH change through the WETH contract with no slippage; unwrapping pays its fee in ETH and is refused when there is too little.
- **Cross-chain**: the wallet page has "Cross-chain". USDC moves by Circle CCTP between any two of mainnet, OP, Base and Arbitrum that the home has, in about 15 to 19 minutes; USDT goes from mainnet to OP by OP's own bridge, and back to mainnet not yet (swap it to USDC first). After the burn the app waits for Circle's attestation, then "Collect" sends one transaction on the destination chain; the form says what gas collecting needs and, when the destination's gas is short or unread, offers "Transfer in ETH".
- **In transit**: unfinished swaps, bridges and deposits are listed one by one under "In transit" on the wallet page with "Continue swap", "Continue", "Continue deposit", "Revoke approval" or "Collect" as their state allows; where the approval landed and the next step did not, you may continue or revoke. "More › Recover by transaction hash" brings back a lost in-transit record from its source chain and hash; a transaction that is not a bridge or deposit, not yet on chain, or not sent by the current key is refused by name.
- **Sending**: the address field offers this device's seats and the address book, and takes a paste; a seller sending to an address-book entry or a seat of this device does not type it twice. "Max" sends the whole balance; for ETH this send's fee, L1 data fee included, is kept back first, and nothing left to send is refused.
- **A send that did not land**: a direct send that never reaches a block is marked "Not on chain" and can be sent again ("Send again", same nonce, current fee) or given up, or opened in a block explorer; a record that does not keep the original transaction cannot be sent again.
- **Transactions**: the wallet page lists the latest 20; "More transactions" opens them all, searchable by order number, hash or kind and filterable by date.

### Network

- **A new identity's chains**: a new identity stands on Ethereum mainnet and OP Mainnet as trade chains, with Base as a wallet chain; in test mode on Ethereum Sepolia alone. The wizard's network row reads "Ethereum mainnet / OP Mainnet".
- **Add wallet chain**: Settings › Network has "Add wallet chain", a preset (Base, Arbitrum) or "Custom" with name, chain id, nodes on at least two different hosts and token contracts. Before it is added the app checks that the nodes connect, the chain id matches, the nodes agree, EIP-1559 is supported and the tokens' decimals read; only a passing chain can be added. Adding a trade chain is checked first the same way.
- **Tags and publishing**: each chain is tagged "Home chain", "Publishes here", "Wallet chain" or "Test mode". The home chain is the first trade chain; with OP in the home, new products publish on OP by default.
- **Removing a chain**: mainnet can be removed too, as long as one trade chain stays. A chain whose local records do not read, with a move in transit or an unrevoked swap approval on it, stays; "Remove" is greyed with the reason on hover.
- **ETH to an L2**: beside mainnet's gas balance, "Bridge to OP" ("Bridge to L2" when the home has several) deposits by each chain's own bridge to OP, Base or Arbitrum: OP and Base usually within 3 minutes, Arbitrum usually 13 to 30 minutes and only to this address. The key is greyed, with the reason, when the destination is not added, its bridge does not read or the last deposit has not arrived. Each deposit is shown under its chain: sent, later than expected, the arrival failed, the funds still in the bridge, each with "Open in block explorer".

### Address book and orders

- **Address book**: the sidebar has "Address book", one per seat: names and addresses, with the order numbers that involve them; search by name, address or order number; add, rename, change the address, delete. A malformed address is refused, and one already saved says its name. In an order, the counterparty's row takes a name: saving it adds the address to the book, saving it empty removes it.
- **New order numbers**: an order's number comes from its chain and contract address, like "OP · 0x5e1e5000…00b7", with Ethereum, OP, Base, Arbitrum or Sepolia in front; copying it gives the full address, and the order tables search by contract address. Wallet transactions, the queue and the dossier and statement PDFs use the new form.
- **Open in block explorer**: an order has this key, opening Etherscan, Optimistic Etherscan, Basescan, Arbiscan or Sepolia Etherscan by chain.
- **Pasting a receipt opens the case**: when the seller pastes a receipt, the money is all there, the seller seat is unlocked and "Auto-open case on payment" is on, the case opens there and then; when it does not, the order says why (auto-open off, deposit short, the order limit reached). An order being opened reads "Opening" with its transaction.
- **Buyer orders**: the buyer's order table and home list the current identity's orders only; an order of another identity on this device is refused on import until you switch to it.
- **When the chain does not read**: the order table still lists the orders already on this device and says so on top.

### Desktop

- **Updates**: Settings › About has an "Updates" row. "Check for updates automatically" is on by default and looks at the release page once every 24 hours after unlocking; "Check for updates" looks now. "Download updates automatically" is off by default; turned on, a new version is downloaded and verified in the background, and you install it. A download is checked against `SHA256SUMS.txt`, then against the publisher's Zikaron record on Ethereum mainnet; if either fails the installer is deleted, not opened, and "Install" checks it once more. The package follows how the app was installed: dmg on macOS; AppImage when Linux runs one, else deb; msi when Windows installed one, else zip.
- **Other identities**: the home shows how many items other identities on this device have to handle, and the identity menu carries a count on each row; Settings › Notifications has "Notifications from other identities on this device", on by default.
- **Home**: a bridge ready to collect raises a reminder with "Go to Wallet"; such reminders clear when done and cannot be marked handled. The "backup behind" reminder is gone.
- **Identity card**: the gas cell in the middle is gone; each chain's gas balance is under Settings › Network.
- **Wording**: the words of both interfaces were rewritten throughout, plain and written rather than spoken, an error first saying what happened and then what to do.

### Windows

- **Installer**: a new `.msi` installs for the current user or for all users, with Start menu and desktop shortcuts and, optionally, the command line on `PATH`; the zip is still released. The Windows installer began as an outside pull request to the GALEED public repository (<https://github.com/kaptonia/galeed/pull/1>, by [@yihtseu](https://github.com/yihtseu)), with thanks.

### Android

- **Updates**: Settings › About has "Check for updates" and "Check for updates automatically" (on by default, only while About is open, at most once every 24 hours); a newer Android release is announced and its release page opens from there.
- **Address book**: Settings › Address book adds, renames, changes, deletes and searches addresses; an order's seller row takes a name directly.
- **Wallet**: the top bar has "Swap" and "Cross-chain", and "More" recovers a move by its hash; the latest 20 transactions are listed, and swaps, bridges and deposits in transit form their own group, to be continued.
- **Network**: Settings › Network adds networks and wallet chains; each chain has a gas balance row and can take ETH from mainnet; mainnet can be removed.
- **Also**: a new identity's network row reads "Ethereum mainnet / OP Mainnet"; Settings › Notifications has "Notifications from other identities on this device"; order numbers take the new form and open a sheet to copy the full address or open the explorer.

### Command line and AI apps

- **Wallet chains**: `chain-check` and `chain-add` take `--chain-kind trade|wallet` and `--coins`, with presets `base` and `arbitrum`; `chain-list` gives each chain `kind` and `can`. Links, orders, products and key rotation pointed at a wallet chain are refused `E_WALLET_CHAIN`. A home on mainnet can now `chain-remove` it.
- **Swaps and bridges**: new verbs `<seat>-wallet-quote`, `wallet-swap`, `wallet-wrap`, `wallet-unwrap`, `wallet-allowance-revoke`, `wallet-bridge`, `wallet-bridge-next`, `wallet-flows`; `wallet-flows --scan true` finds deposits still on their way, and `--tx` with `--from-chain` finds one by its transaction.
- **Address book**: new verbs `<seat>-book-list`, `book-add`, `book-rename`, `book-readdress`, `book-remove`. `seller-order-label` now takes `--instance` (no longer `--buyer`), writes the name into the address book and answers `address`, `label`.
- **Wallet balance and transactions**: `wallet-balance`, both seats, reads every chain of the home with prices in one answer, `chains`, `coins`, `formers`, `me`, `native`, `nativeText`, `worth`, and no longer takes `--endpoint` or `--table`; `wallet-tx` lists the wallet's transactions (`txs`). The old answer keys are gone; scripts that read them need changing.
- **Sending**: `seller-wallet-send` needs no `--to-again` when `--to` is in the address book or is the current key of a seat on this device.
- **A direct send that did not land**: new verb `<seat>-direct-resend`; `direct-check` answers `state` `lost`.
- **Updates**: new verbs `<seat>-update-check`, `update-fetch`, `update-cancel`, `update-install`, `settings-update-check`, `settings-update-fetch`, done only by the open desktop (`--desktop`); run directly they are refused `E_V_ON_DESKTOP`.
- **Other new verbs and flags**: `<seat>-vault-primary` makes an identity the primary; `<seat>-note-list` lists the home's reminders; the import and new-key verbs take `--test-mode on|off`; `seller-receipt-paste` with `--passcode` opens the case in the same run and answers `opens`, `state`, `number`. Order lists carry the new order number `number`.
- **Signing and sending through the desktop**: every signature or send done through the open desktop (`--desktop` and AI apps), wallet sends, swaps, bridges, resends and the case a pasted receipt opens included, follows "Putting on chain from the command line": set to "Queue only", it waits on the window's "Command line signature request" card until you choose "Approve and sign". MCP has tools for this release's new verbs (`vault-primary` excepted), and `direct-check`, `direct-give-up`, `seller-pending-bump` and `buyer-import` are tools now.
- **Withdrawn**: `erx order-no` (an order number is no longer a month and a sequence).

### Upgrading from 0.1.3

- Install over it; your data is used as it is, with no step by hand.
- **An existing identity keeps its chains**: OP and Base are not added by themselves; add them under Settings › Network with "Add network" or "Add wallet chain". Once OP is added, new products publish on OP by default.
- **Order numbers**: the old numbers (a month and a sequence) are no longer shown, and those printed on earlier statements and dossiers are not found by search; search by the new number or the contract address.
- **Once upgraded, do not open the same data with the old version**: 0.1.3 reads only the old form of address-book entries and does not see one this version wrote or changed; 0.1.3 does not know wallet chains either, reads Base and Arbitrum as trade chains, and erases a custom wallet chain's kind when it rewrites the chain list.
- **Windows**: data stays in `%LOCALAPPDATA%\ERAVON\`; installing the msi does not touch it and uninstalling it does not delete it. The msi and the unpacked folder can stand side by side, but with the msi installed for the current user, a folder already on `PATH` still answers `eravon-cli` in a terminal: first turn "Enable the eravon command" off in the old version, or delete the folder. An AI app's configuration holds the full path of `eravon-cli.exe`; after the switch, copy the configuration again under Settings › Command line and AI control. 0.1.3 has no update check: download this version by hand.
- **Scripts**: those reading the old `wallet-balance` or `wallet-tx` answers, passing `--buyer` to `seller-order-label` or calling `erx order-no` need changing.
- **Android**: install over 0.1.3 (version code 10401, above 10301; it must be signed with the same key); your data is used as it is.

## 0.1.3

This release follows the evidence law `courtevidence/2`: a judge's recipient key is now a post-quantum hybrid key, and a key of the old form is no longer taken. A seller can limit how many orders a product takes, and the timed refresh opens cases on payment too; exporting a dossier or a statement also writes a PDF transcript; the phone gains a background watch with notifications, and key rotation is back on the phone.

### Evidence and judges

- **The new recipient key**: evidence exported to a judge is encrypted only to a post-quantum hybrid recipient key starting `age1pq1` (ML-KEM-768 with X25519). Where the judge's current key is not of that form, its encapsulation key lies outside the modulus, or its X25519 half is a small-order point, nothing is exported and nothing goes in the clear, and the judge card says which.
- **Both manifests read**: an evidence manifest written by another tool as `courtevidence/2` reads and exports as one written here as `courtevidence/1` does; this app still writes `courtevidence/1`.

### Seller

- **Limit orders for this item**: under **Basics** in the product editor, "Limit orders for this item" brings a "Maximum orders" row, 1 by default. The product opens that many orders across all its chains and versions; any other paid order stays unopened, marked "This item has taken all its orders"; once that many have opened and none is still in flight, the app takes the product off sale on every chain. The product page shows "Orders left", changed in place with no new publish; at 0 it cannot be published. While it is on, "Let the buyer open, paying the gas" is off and cannot be switched.
- **The timed refresh opens too**: a product with "Open on payment" on has its orders read at the timed refresh as well, a paid one opened and a full product taken off sale; the seller seat must be unlocked.
- **Seller wallet**: the foot of the page gathers "Deposit and payout", with "Use the seller key as the deposit vault" and "Use the seller key as the payout address"; the top shows "Available total" and "Deposit in flight" by those switches, nothing when both are off; the send key is judged chain by chain.
- **A new identity's payout**: an identity added, or made new by a rotation that does not keep the old one, takes the seller key as its payout address by default.

### Buyer and paying

- **An unpaid order for the same link**: opening the link again, the payment page says "You already have an unpaid order for this link: …" with "Pay this order" and "Place a new order", and **Pay** stays grey until one is chosen. It counts only an order with the same terms, chain, seller and buyer, its opening deadline not passed, no case open on chain and less than the price at its address; paying it pays that same order.
- **Fees counted before signing**: before a new order is signed, the fees of the transfer, the deployment and the opening are counted together; short of ETH, it stops before signing and says how much is missing. The fee caps worked out are pinned and the sends that follow use them.
- **The receipt after paying**: when a paid order waits for the seller to open, the order detail opens the "Receipt QR code", saying "Send this receipt to the seller so the case can open". A payment another app called with a return address does not open it; the receipt goes back with the return.
- **Cancelling shows the fee**: the cancel confirmation shows the ETH it costs; short, it shows the gap and the confirm key is grey. An order whose contract is not deployed yet takes two sends, deployment and cancel, judged together. A balance not read does not block.
- **Withdraw, token by token**: "Withdraw" lists what can be withdrawn in each token, one key each; a token that does not read is named and can be read again; with truly nothing to take, the order shows no "Withdraw".
- **An unpaid order**: "Open in wallet" is now "Open in external wallet"; an order signed with this device's key also has "Pay with this device's buyer wallet".

### Export

- **Transcripts of dossiers and statements**: exporting a dossier also writes a PDF transcript and the originals' package (zip) beside it, each page's footer printing the SHA-256 of the package's `dossier.json`; exporting a statement also writes a PDF and a CSV. The PDFs embed their fonts, in the interface language at the time of export. The result card lists each file with "Show in folder"; a transcript not written leaves the originals exported.
- **Amounts on a statement's transaction rows**: in this order's settlement token only (withdrawals and the deposit an opening pulled in).

### Desktop

- **Each chain judged for writing**: a chain not read well blocks sends on that chain only; paying, publishing and sending on the other chains go on, and a block names its cause per chain.
- **Home**: the count to handle and the bell count only what is yours to do, not what waits on the other side or a judge; the activity shows the first 10 rows, with "More activity" past them, searchable by order number, product or event and by date; the buyer home's order table has lost its "Whose turn" column; the "Due" and "Status" columns of the order tables are centred.
- **Rotation**: not keeping the identity, the rotation card says "Makes a new identity and switches to it, nothing sent on chain".
- **Networks**: each chain under Settings › Networks shows this identity's gas balance on it; the identity card has three cells, the middle one the gas balance.
- **Delivery**: with no file dropped and no note written, it is refused before sending: "Nothing to deliver: drop in a file or write a note".

### Android

- **Background watch**: Settings › Notifications › "Background watch" reads the chain on a timer (about every 15 minutes, as the system schedules it) while the phone is locked or the app is closed, and posts a system notification when an order of the current identity moves; "Notify about" is "Only what needs me" or "All activity". Your own sends are not notified; the watch list is sealed in a folder kept out of backups and deleted when the watch is turned off.
- **Rotation back on the phone**: Settings › Identity key has rotation again. By default it does not keep the identity, making a new one and switching to it; keeping it rotates the buyer seat's key on chain, and a seller seat never used is rotated here directly, while one used or not read clearly is rotated on the desktop.
- **Paying and orders**: with an unpaid order for the same link, pay that one or place a new one; the payment page refreshes by pulling down and reads the balances again, and a check still running says "Verifying"; an unpaid order has a bar at its foot with "Pay with this device's buyer wallet" first; the receipt after paying, the cancel fee and withdrawing token by token are as on the desktop.
- **Home activity**: each row starts with the product name; "More activity" lists the last 7 days by default, searchable and filtered by date.
- **Saving and sharing evidence**: the sealed evidence exported under an order's "Dispute" tab now saves to a folder and shares every file; the export page lists each file with its own type.
- **Recovery words**: making an identity goes in two steps, seeing the words and checking them; showing and importing use a 12-cell word board.
- **Other**: a picture from the gallery with no code says "No QR code could be read from this picture"; Settings › Networks refreshes by pulling down; a step the phone does not take says "The phone does not take this step; nothing happened".

### Command line and AI apps

- **Order limits**: `seller-product-new`, `seller-product-edit`, `seller-product-save` and `seller-product-publish` take `--limit-orders` and `--max-orders`; the new verb `seller-product-left --orders-left` sets the orders left at once, with no edit draft; with the limit on, `seller-product-show` answers `ordersLeft`. MCP gains the same one tool.
- **`seller-watch`**: `--send true` opens a limit product's orders only up to the limit and takes a full product whose openings have landed off sale on every chain, version by version, answering `takenDown`. With no window open, a timer or an AI app can keep watch by calling `seller-watch --scan --send true` every few minutes.
- **`<seat>-seal`**: the judge cell gains `usable` (`ok`, `recipient-form`, `modulus`, `small-order`); anything but `ok` is refused as `E_V_DOWN` (`downToken` `E_EVIDENCE_NO_RECIPIENT`), writing nothing. `--manifest-file` takes `courtevidence/1` and `courtevidence/2` manifests.
- **`buyer-cancel`**: where it must deploy before cancelling, the two sends' fees are checked together first; short, it refuses and sends neither. A fee refusal names the chain's native coin first.
- **`ERAVON_DATA`**: names the folder holding this machine's data, as a full path; anything else is refused as `E_ARGS` (exit 2) before any verb. A window started with it puts it into the AI app configuration that "Copy config" gives.
- **Shops take the receipt themselves**: a web shop taking payment through a call link with a return address (`eravon://launch?e=…&back=…`) gets `eravon_receipt` (the receipt text) on its return address once the money lands, and gives it as is to `seller-receipt-paste --receipt`; the buyer need not send the receipt.
- **`<seat>-vault-rotate --continue false`**: the new identity it makes takes the seller key as its payout address by default.
- **`eravon-app drive`**: four steps `pd-left`, `set-notify-all`, `home-acts`, `pl-fresh`; the write block adds `byChain`; the settings page answers `logAsks`; the buyer's open order carries `sheet`; a payment-page check answers `due` until read.

### Upgrading from 0.1.2

- Install over the old one; the data carries on, with no step by hand. Without `ERAVON_DATA` the data stays where it was.
- **Judges**: publish a new recipient key binding in the ledger, its key of the new form starting `age1pq1`; ciphertexts made before are not redone, and the old key still opens the old packages. Until a judge publishes the new key, evidence exported to that judge is refused and nothing goes in the clear. **Parties**: nothing to do; once the judge has published, export as usual.
- Once upgraded, do not open the same data with the old version again: 0.1.2 does not know a product's order limit, drops it when it saves that product, and would open orders past the limit.
- Android: install over 0.1.2 (2) (version code 10301, above 10202; the package must be signed with the same key); the data carries on. The background watch starts off; turn it on in Settings › Notifications.

## 0.1.2 (2) · Android

An Android package only; the desktop packages stay at 0.1.2. Install it straight over 0.1.2; your data stays as it is.

- **Selectable text**: values, hashes, addresses and body text in details can be selected and copied with a long press; recovery words cannot.
- **Scanning**: frames are taken at 1280×720 or more, only the part under the viewfinder is decoded, and each frame tries several readings in turn, one of them on the red channel alone, so the desktop's payment codes with blue finder corners read more easily; a photo from the gallery takes the same readings.
- **Opening the same link again**: after viewing an order and going back, scanning the same code again or calling up the same link again from another app goes straight to the payment page instead of stopping at the link input page.
- **Show recovery words**: the words show once the passcode is right.
- **Eye icon**: the eye at passcode cells and at recovery words follows plain or hidden text, slashed while hidden.
- **Settings result strip**: it says only what the setting just done came to; a success leaves by itself after a second or two, a refusal stays until the next setting or the lock; no empty green strip at the top after unlocking.
- **Token details**: the result of saving decimals or removing the token shows on the sheet itself, so a refusal's reason is no longer hidden behind it.
- **Icon**: the pale green plate fills the whole icon, the seal keeping its share of the plate as in the original.
- **Reminders**: "Backup behind" stays out of the home page's For you, the Notifications page and the bell's count; the manual backup stays in "Settings > Local data".
- **Notifications page**: no activity list there; activity stays at the foot of the home page.
- **Key rotation**: the phone's key rotation entry is withdrawn for now; rotate keys on the desktop.
- **Submitting evidence**: no ZIKARON line when it is not linked, as on the desktop.
- **Version**: the Android package carries its own build number: this one is version code 10202, version name "0.1.2 (2)"; "Settings > About" shows the installed package's version name.

## 0.1.2

From this release there is an Android app: a buyer can open a payment link and pay, follow orders and after-sale actions, keep the wallet, export and complain about a judge on an Android phone; another app can call Eravon to pay and the buyer comes back to it afterwards.

### Android

- **Buyer side**: home and alerts, payment links, orders and after-sale actions, wallet and pending transactions, export, judge complaints, settings (identity key, security, network, tokens, notifications, local data, language and time, appearance, about). Seller work stays on the desktop.
- **Install**: an APK only (Android 11 and later, arm64). Data lives in the app's private storage and stays out of the system's cloud backup and out of device-to-device transfer; whole-machine backups move both ways between the desktop and the phone.
- **Fingerprint unlock**: can be turned on in "Settings > Security"; every passcode gate inside the app still takes the passcode typed by hand.
- **Scanning**: the payment link page reads a payment QR code with the camera or from a photo, decoded on the phone without Google Play services; the camera permission is asked for only the first time.
- **Interface**: native Material 3, four tabs at the foot (Home, Orders, Wallet, Settings); pulling down on Home, Orders, an order's detail or Wallet reads the chain again; a running action spins on its key, and paying shows its four steps in turn (sign the order, check before opening, pay, open the case); states, to-dos and errors are put in short phrases.
- **Recovery words**: covered everywhere until tapped; a screen showing them cannot be captured and shows no picture among recent apps.
- **Avatar**: the Identity key page takes an avatar from the photo library or removes it; it stays on this phone only and goes with the identity when it is deleted or a backup is restored.
- **Order detail**: reads itself every 15 seconds while open; ruled and settled orders get an outcome row; accepting a settlement takes one key.

### Call and return

- Another app or a web page can call Eravon to pay with `eravon://launch?e=…&back=…`; once the money lands, the buyer returns to the caller once, carrying the receipt and what the chain says (manual 5.13). The payment result card always has a Return key.

### Paying

- **One order per payment page**: pressing Pay again before the money lands carries on with the same order (paying what is missing and opening the case), so the order list keeps one row; opening the link again starts a new order. No second transfer goes out while the first is on its way; past the opening window it does not carry on; where the budget address already has a case, it counts as opened and pays nothing.
- **After paying**: once the money lands on the order, the app goes to that order's detail with "Payment made"; where the money arrived but the opening was not sent, it says "Paid, case not opened yet". A payment called from another app, and one whose money did not land, stays on the payment page's result.
- **Pay on an order awaiting payment**: an order signed with this device's key can be paid from its detail page; it pays that same order without signing a new one.
- **The seller pays the judge fee**: the judge fee row on the buyer's order Fees tab, the payment confirmation and the confirm-receipt card reads "… · paid by the seller", before the case opens from the chosen candidate's quote; it reads 0 once a judge who accepted lets the ruling window pass and loses the fee, and after the case ends it shows the judge's share of the split.
- **Refund address, two cases**: with Pay grey, an empty refund address reads "Enter a refund address" ("No refund address" on the phone), a wrong one "The refund address is not valid".
- **Network fees in dollars**: network fees are given in dollars at the chain's ETH price feed, as an estimate, "< $0.01" under a cent; on a chain with no feed they stay in ETH. The ETH figure is in the hover, under Details, or on the field's second line on the phone.

### Desktop

- **Product editing, judges step**: one part per publishing chain, each listing the candidate judges and guilds with three estimates per row (judge fee, litigation fee, deposit) and a switch per network; the estimates follow the price and coin on the first page as you type, with no save first.
- **Product editing, confirm step**: one card per chain listing the judges and guilds picked with their three estimates.
- **Judge and guild details**: a "Networks" row in the basics.
- **Publish sheet, gas top-up**: the label no longer runs over the address, and "Copy address" and "Read balance" sit on the same row as "Cancel" and "Publish".
- **One product per editing**: while a save or publish has not landed, neither can start again, and a leave waits for it to land; a draft once published leaves no draft beside it.
- **Buyer's candidate row**: the fees read "litigation fee … paid up front if you dispute" and "seller has prepaid a deposit of …".
- **Pending**: an order transaction row names its kind (deploy, open case, refund unopened order) instead of the inner word.
- **Export**: on the buyer seat, the order picker's search hint names the seller.
- **Status line**: the sync mark at the bottom left turns while a chain is read; an action you started reads "In progress: …" throughout, a write named by its key (Paying, Opening the case, Publishing the product) and a read by what it reads (Reading the payment link, Reading orders).
- **Keys spin while they run**: Pay, Open the case myself, Refund unopened order, Cancel order, the main keys of the order and product pages, and the confirm key of each sheet spin once pressed and take no second press.
- **Opening settings live on the product**: the "Opening settings" section leaves Settings for a card under the publish chains in the product editor's Basics: Open on payment (saved at once, for every order of the product); Let the buyer open, paying the gas, and the Opening window (signed into the next version). A product that sets none takes what the command line's `seller-payways-set` wrote.
- **Publish goes all the way to the board**: once signed, Publish shows one confirmation sheet (each chain's gas, balance and deposit) and posts in one go, saying "Product published" only once it is posted; a post that fails is named, that chain reads Not published, and the product page's main key still reads Publish and only posts. A published product shows its chains and payment links at the top of the product page. The "Publish only" key is gone (the command line and AI apps keep it).
- **Grey keys say what is missing**: Publish can be pressed with cells missing, saving a draft and turning to the first missing cell, marked; pressing Pay on the payment page while it is grey for want of a candidate turns to the candidate judges; the red marks and the draft banner in the product editor follow what you fill in.
- **Reading is not empty**: the order lists, the home order lists, judges and guilds, and pending transactions draw placeholders while reading and say "None" only once read empty; opening a payment link and landing on an order after paying draw placeholders until read.
- **Order details read themselves**: an open order detail not yet final reads that order every 15 seconds while the window is in front, without waiting for input, updating the whole page (state, judge, main key) and saying what the state became; on a seller's order not yet opened, that read opens the case by the product's Open on payment switch; a seller's sync no longer flashes "Deployed".
- **Header and outcome**: the header line stays only while the state it speaks of holds; a ruled or settled order's overview card has an outcome row (the share back to the buyer, what the buyer and the seller get).
- **Orders whose receipt the seller lacks**: the product name is matched in the local products, and reads "Waiting for the buyer's receipt" only when none matches.
- **Copy receipt while waiting to open**: in "Paid, waiting to open" where the buyer may not open the case, Copy receipt is the card's main key.
- **Wording**: the evidence sheet draws no ZIKARON line when it is not linked; a buyer accepts a settlement with one key, Accept settlement (on chain, in effect at once), the signed form staying on the command line and AI apps; a judge reads by its note name on every page, the address only where there is none; the task names in the quit and busy notices are nouns (such as "Identity switch").
- **Adjust allowance**: with the built-in vault the vault is read again once the change lands, so the row shows the new allowance without a manual refresh.
- **Transaction hashes in notices**: shortened and kept in the sentence, the full hash under Details.
- **Export not done**: the next step reads "Check the details and try again".
- **Home**: entries of one second in the activity come in chain order (block, place in the block), and at the row limit the oldest on chain is cut (on the phone too); the In progress and Done cards count what the Orders tabs list, and pressing one before the orders are read lands on that tab.
- **Web addresses**: a judge's or product's address without http or https opens as https; a host name without a dot, or one with @, is still refused.

### Command line and AI apps

- `eravon contract` lists the 34 lower-layer names among its reasons (given as the `downToken` of `E_V_DOWN`).
- `buyer-pay` carrying on with an order, and a company order's export: where the budget address already has a case or the case has ended, refused `E_V_STATE`, nothing paid twice.
- Changing a product on several chains (`seller-product-save`, `seller-product-publish --id`): each chain keeps its own candidates instead of taking the first chain's.
- Where the seller lacks the receipt, an order row's product name is matched in the local products.
- A single-source reading's `left` names the nodes not waited for.
- `eravon-app drive`: the current route at the top of the answer is now `routeNow`.

### Upgrading from 0.1.1

- Install over the old one; the data carries on, with no step by hand. A 0.1.1 product has no opening settings of its own and keeps taking the home's (`seller-payways-set`); the "Opening settings" section has left the desktop's Settings, so the home's settings change on the command line only.
- Once upgraded, do not open the same data with the old version again: 0.1.1 does not know a product's own opening settings, drops them when it saves that product, and signs the home's into what it publishes.
- Android is new: install the APK. A release-signed app and one signed otherwise cannot be installed over each other; uninstall first, which deletes the data on the phone, so export a whole-machine backup before.

## 0.1.1

From this release a home can use several chains at once: beside Ethereum mainnet, the preset OP Mainnet or any custom chain can be added, every chain read side by side through its own nodes, and one product can be on sale on several chains. Judge ledgers are read on a fast path, so pages and payments no longer wait for a whole ledger. The wallet gives amounts in dollars, and the command line gains verbs for chains and networks.

### Networks

- **Several chains in one home**: "Settings > Network" lists each chain added and how many are online; "Add network" offers the preset OP Mainnet, or a custom chain by name, chain ID, start block, nodes and settlement token. Before a chain is added, the nine contracts it needs are checked one by one; if one does not pass, the app names it and adds nothing. Each chain has its own nodes and REST rows, and a chain that cannot be read touches only its own orders and actions.
- **Removing a chain**: Ethereum mainnet and a home's only chain cannot be removed, nor a chain that still has an unfinished order, a product on sale, money not claimed back or an unfinished key rotation, or that cannot be read; its group says why.
- **Test mode**: the first-run wizard's network step offers "Ethereum mainnet" or "Custom", with a "Test mode" switch under them. A home in test mode stays on Sepolia and adds no chain; filling in a custom chain in the wizard makes the home on that chain.
- **Factory nodes**: each preset chain has three, PublicNode now among them.

### Fast path

Judge ledgers are read on a fast path: as a rule only the entries that decide the verdict are proved, and the whole ledger is audited when you press for it.

- **Only the deciding entries**: the candidate judges' list and details, a buyer's payment and the Dispute tab read a judge's ledger by proving only the anchors that decide the verdict (the covenant entry its document offers, the first entry and every entry handing on authority), not the whole ledger each time, so pages and payments do not wait for it. The verdict says **Verified**, **Not verified** or **Undecided**.
- **Not proved is not passed**: when one deciding entry cannot be proved the verdict is **Undecided**; the candidate's row is not offered as choosable, and a buyer's payment stops at this step with its name.
- **The whole audit on request**: **Audit** on the **Ledger** row of a candidate judge's details reads the whole ledger in the background without holding up anything else; while it runs it shows the block reached, and when done the label and the counts of entries, discarded and unchecked; the result stays on this machine, and Audit can be pressed again. On the Dispute tab, exporting the sealed package first audits the whole ledger and then picks the recipient key; when the verdict entry for the case is not found it says **Undecided** and offers **Audit**.
- **First chain not read**: a chain the judge declared that this home has not added is listed under **First chain not read**, each with a key that adds it in Settings.
- **Command line**: each releasing verb proves only the entries that decide it; the whole audit is `erx ledger`.

### Seller

- **One product, several chains**: the editor has a "Chains" section, with "Add a chain" and "List on every chain". A change is made on every chain at once, signed and sent chain by chain, each landing or not on its own: a chain not sent keeps its earlier version, whose link still takes orders until it lapses, and its row on the product page says why with "Send again"; a chain added after the switch was turned on shows "To publish", and you publish after seeing its fees.
- **Publishing**: a complete form can be published from any of the five tabs, with no save first; going to several chains, the key reads "Publish to N chain(s)". Where the vault's deposit allowance or balance falls short of the least deposit, "Deposit short" comes first, to cancel or "Confirm and publish". Before the post, each chain's "Gas estimate" and the seller key's gas balance are listed, with an address and QR code to top up a chain short of gas, and the reason where no estimate can be made.
- **Order numbers**: on chains other than mainnet, an order number starts with the chain's short name (`SEP-` for Sepolia, `OP-` for OP Mainnet).
- **Payout address**: "Use the seller key as the payout address", in the wizard and the seller wallet, pays to the seller key in office.
- **Complaints**: the guild taking a judge is looked for among the guilds already known, and the app says so when there is none.
- **Stages are now called installments**; the rules are the same.

### Buyer

- **A payment link on another chain**: where the link's chain is not added to the home, the link is refused by name with "Add this chain"; a home in test mode takes only its own chain.
- **Read chain by chain**: the home page and orders are read on each chain, and a chain that cannot be read is named.

### Wallet

- **Dollars**: each chain's tokens, the deposits available and the deposits in flight are given in dollars, priced by on-chain price feeds; a token with no feed says "Not priced".
- **The vault table** lists only the tokens held, largest worth first, and chains go by their vault balance. A transfer goes from the row pressed, and "All" leaves ETH its own fee.

### Identity, keys and security

- **Key rotation chain by chain**: a rotation walks every chain the home has added, each chain landing or stopping on its own, the step it stopped at said, and going on does only what is left; money on former keys is listed one row per key and chain.

### Command line and AI apps

- **Chain and network verbs**: each seat gains `chain-list`, `chain-check`, `chain-add` (`--preset op-mainnet` among them) and `chain-remove`, and the per-chain `settings-rest-add`, `settings-rest-remove`, `settings-rest-mode` and `settings-log-asks`. A `--chain` the home has not added answers `E_CHAIN_NOT_ADDED`, naming `chain-add`; once a home has more than one chain, some verbs need `--chain` to say which (`E_CHAIN_PICK`).
- **New verbs**: `face-consent` (signs, with the seat's key in office, a consent to join a Zikaron identity), `home-measure`, `home-change` and `self-check`.
- **Payout address**: `seller-payout-set --own true` makes the seller key in office the payout address.
- **On Windows the command line program is `eravon-cli.exe`**; with "Enable the eravon command" on, type `eravon-cli` in a terminal.

### Interface

- The product name is written Eravon.
- One deadline gives one system notification.
- A listing or revocation sent and not read back keeps its transaction hash, and "Send again" asks about that one first instead of sending a second.

### Upgrading from 0.1.0

- Install over the old version; the data is kept and there is no step to take by hand. A 0.1.0 home becomes a home with its one chain, its nodes and REST rows kept; a home 0.1.0 made on Sepolia is an ordinary home, not in test mode, and can add chains too. A 0.1.0 product reads as a group on one chain, and its orders as on the product's chain.
- The first time a home is opened writable, its settings are written once in the new form; a read-only opening leaves them as they are. 0.1.0 does not read the new form right: **once upgraded, do not open the same data with the old version**.
- Command line: `<seat>-settings-network` is gone and answers misuse naming `<seat>-chain-add`; on Windows `eravon.exe` is now `eravon-cli.exe`, so scripts change with it.

### Known limits

- The desktop app has no judge seat.
- A home in test mode is on Sepolia only and adds no chain.
- Company mode is not yet listed in the desktop's settings; the command line's `seller-settings-company` and `buyer-settings-company` turn it on and off.
- The app carries no file for anyone: delivered content, original evidence, sealed packages and complaint files all go through the parties' own channels.
- An installment series takes one candidate only, and later stages cannot be opened by the buyer; later stages posted after a key change can take no payment, so post the whole series before changing keys.
- Cases on a past contract lack settlement by call, cancelling, the refund at expiry, the draw and opening, and a past contract's listings take no payment for a new case.
- The command line does not change the four settings only the window needs (auto-lock, refresh period, language and appearance), nor the switches and program keys in "Settings > Command line and AI control".

## 0.1.0

The first public release of ERAVON. A seller publishes products and gives out payment links from the desktop app; a buyer opens a link in the same app, checks it step by step and pays. Every order's payment is held by its own instance of the ERAVON standard contract until the order ends, and the judge or guild named in the terms rules a dispute. The contract has no owner, and no server or account sits between the parties. This release supports Ethereum mainnet and the Sepolia testnet, with packages for macOS, Linux and Windows.

### Seller

- **Products and payment links**: the editor has five tabs, "Basics", "Delivery", "Refund", "Judges" and "Confirm". The goods description and the delivery notes are written in a Markdown editor, and the product page and the images' SHA-256 are written at the end of the text and frozen with it; the delivery and confirmation windows are given in days, hours and minutes; refund tiers run from 0% to 100%, up to 16 of them. "Publish" writes the terms document, signs an offer for each chosen candidate with the signing key and posts this version on the on-chain board in one transaction, which brings the `eravon://` payment link and its QR code; "Publish only" makes the link first and leaves the board post for when you choose.
- **New versions and taking off sale**: a change to the terms publishes a new version with a new link, and older links take orders until they expire. After "Take off sale on chain", payments cannot open a case and the buyer can take the money back, while orders already opened go on as before. The app re-signs on its own when a link is about to expire, a candidate changes or the payout address changes.
- **Stages**: a sale delivered in stages is one product per stage, in one series, published in order; a later stage's opening window and expiry follow from the stage before.
- **Judges and guilds**: add a judge by address and a guild by pointer (`galeed:guild:1:0x…`), each with a label; every time one is opened its judge document or roster is read from the chain again. The details give the overview, the covenant, the quote (judge fee, litigation fee, acceptance window, ruling window, resignation terms, per-order cap) and the records or members; every row states its status, and only a "Selectable" candidate can be chosen for a product.
- **Opening settings**: "Open on payment", "Opening window" and "Let the buyer open, paying the gas", each applying to versions published after the change.
- **Orders**: the orders table combines the orders recorded on this machine with those found on chain, in "In progress" and "Done", searchable by order number, buyer, item and date. Pasting the buyer's receipt finds the order; "Sync" also scans the chain for orders not yet recorded and payments that arrived. The order page has the Overview, Delivery, Dispute, Records and Fees tabs, and "Papers frozen with the case" gives the full terms, the goods description, the delivery notes and every digest.
- **Delivery**: drop files or a folder and the app computes their manifest (`courtevidence/1`); only the manifest goes on chain, and a physical delivery can carry just a note with the carrier and tracking number. Once the confirmation window has passed, either side can release the payment with "Settle at deadline". When an order ends released or ruled with a share for you, the Delivery tab lists the three values for registering the licence in ZIKARON Desk.
- **Disputes, settlements and refunds**: submit evidence (a ZIKARON disclosure kit may go with it), with only the evidence list's hash on chain; settle in two steps, the offer posted on the board in one transaction and the buyer's signature pasted back; "Issue a refund" shows what each side gets before sending; the judge's ruling and resignation entries are shown in full.
- **Evidence delivery**: every file the manifest lists, and the manifest itself, is sealed into an `.age` file for the recipient key the judge published in its own ledger, for you to hand to the judge by your own channel; when no single recipient key can be picked, the app says why and never sends in the clear.
- **Complaining about a judge**: the seat's current key signs an `eravon.complaint/1` file, its destination read from the order itself; the page shows the guild's card, and you send the file.
- **Seller wallet**: the built-in vault (the trade key is the vault, with no registration) or an outside vault. One deposit card per settlement token gives the deposit it stands now, the balance, the allowance to the contract and the registration, and counts how many waiting orders it covers; "Adjust allowance" sends from the trade key, or, with an outside vault, lists the transactions the vault must sign with their QR codes. Each case's judge fee and deposit are pulled from the vault when it opens.
- **Export**: the case dossier (terms, signatures, transactions and ruling, every transaction checked against the chain and the format self-checked before writing) and the statement (read from the chain, with a compliance page when the terms carry a compliance block).
- **Home and notifications**: four overview cards, the open orders and the activity feed; notifications list only what needs handling, and a system notification comes once per deadline as it approaches.
- **Company mode**: turned on from the command line, every action that would send a transaction exports a proposal for the company to execute instead.

### Buyer

- **Opening a payment link**: a link clicked, pasted or scanned opens straight onto "Pay". The app reads the version the link names from the board and checks it step by step: link content, terms, terms match, succession book, posted by the seller, not revoked, judge details, quotes, standard, price source, seller registration and offer key current, with the balance when it cannot be read. "Whole history" gives the seller key's whole record on chain.
- **Checking the texts**: when the terms carry only the goods description's hash, drop in the text the seller handed over to check it, and a match is kept with the order; a goods description you hold takes a dropped image to check against its digest.
- **Choosing a judge and paying**: every candidate shows its ruling window, judge fee, litigation fee and seller deposit, and a guild seat its covenant. "Pay" on the confirmation card signs the order, keeps its receipt and order file, and pays from the current key; where the terms let the buyer open, the case opens right after. With a short balance the order is already signed and can be paid from another wallet by its QR code on the order page.
- **Before the case opens**: the overview card follows the budget address: while payment is due it gives the QR code and what has arrived against what is due; where the terms allow, "Open the case myself"; before opening, cancelling returns whatever arrived in full; an order not opened in time, or a version taken off sale, offers "Refund unopened order".
- **After the case opens**: "Confirm receipt" releases the payment to the seller; "Hand out confirmation" only signs, spending no gas, for the seller or anyone to submit; "Request refund", within the confirmation window, advances the litigation fee and the judge rules over every tier of the terms; in a dispute, submit evidence and read the seller's settlement offer from the board, then sign it or accept by call; "Settle at deadline" once a deadline has passed; "Withdraw" recovers overpaid or stray tokens after the order ends.
- **Import**: drop an order file and the order is rebuilt from the chain on this machine.
- **Wallet**: the current key's settlement tokens and ETH, a receiving QR code, sending ("All" sets aside the transfer's fee for ETH) and the transaction list; after a key change, money paid to a former key is listed under "On former keys", and "Move to current key" brings it over.

### Identity, keys and security

- **First-run wizard**: set the passcode, create an identity (generate twelve recovery words, import existing words or restore a whole-machine backup), choose the network, choose Seller or Buyer, give the payout address and export a whole-machine backup. A payment link that arrives before any identity exists waits, and the app goes back to it when the wizard ends.
- **Two seats**: the seller and the buyer each have their own keys, switched at the top of the sidebar; a seat can hold several keys and switch between them.
- **Passcode and locking**: the passcode is eight letters or digits, and one too easy to guess is refused with the rule it breaks; the app locks after 15 idle minutes by default; after five wrong passcodes in a row only recovery remains. A forgotten passcode is recovered with the primary identity's recovery words, its key file or a whole-machine backup.
- **Key rotation**: with "Keep identity" on, the app first lists the transactions to send, the cases moving to the new key and the orders and products to register; confirmed, the old key declares and the new key accedes, and the identity and its data stay where they are; the new key's twelve words are shown once.
- **Backups**: a whole-machine backup is encrypted with a backup password and can be exported, viewed and restored; a key file brings back the primary identity only. When the key store cannot be read, this machine's data can be moved aside to start over, with nothing deleted.

### Networks

- **Ethereum mainnet and Sepolia**: each home chooses its network when it is made and can switch later in Settings > Network; the app reads, scans and lists the orders of the network you are on only, and refuses by name an endpoint table that answers another chain.
- **Nodes**: the factory endpoints of every network are filled in on first start; RPC nodes are added and removed one at a time; "REST API mode" adds services such as Etherscan or Blockscout; chain readings are compared across the nodes, the card saying "Agreed" or "Single node"; "Most questions per node" bounds the questions each node is asked per read.
- **Proxy**: follow the system (its automatic configuration script included), off, or a custom proxy (HTTP, HTTPS, SOCKS5 or SOCKS4, with a user name and password if needed); no password is written in the clear.
- **Past contracts**: after the contract changes generation, "Show past contracts" in Settings > Network lists the cases on the past contract, read and written under their own contract.

### Command line and AI apps

- **The `eravon` command line**: every seller and buyer action is a verb named with its seat, every verb prints exactly one JSON answer, and the exit codes 0 to 4 each have their meaning; `eravon contract` gives every verb, flag and refusal. The full reference is `CLI-SCHEMA.md`.
- **Through the desktop**: with `--desktop <data folder>` the running desktop app does the verb with its own unlocked key; a request that signs or sends first raises "The command line asks you to sign" in the window, for you to approve or decline.
- **With a credential**: once "With a credential" is turned on with a validity in Settings > Command line and AI control, the command line and AI apps write this machine's data without the passcode while the desktop does not have that home open; each program brings a program key of its own (the environment variable `ERAVON_CLI_PASS`), and each key can be taken back alone.
- **AI apps**: `eravon mcp` offers these verbs through the Model Context Protocol (MCP), and "Connect an AI app" copies the configuration; a passcode, a private key or a recovery phrase is never a parameter.
- **Enable the eravon command**: one switch puts the command line that ships with the app on the terminal's command path.

### Interface

- Chinese and English, switched at any time; the time zone is UTC or follows the system; the theme is light, dark or follows the system.
- Reminders arrive as system notifications; with the app already open, an `eravon://` link clicked again goes to the open one.
- With ZIKARON linked, its disclosure kits are listed in the evidence sheets of both seats, to submit as evidence.

### Platforms

- macOS 11 or later on Apple silicon: `.dmg` and `.pkg`.
- Linux x86_64 with glibc 2.31 or later: `.deb` and AppImage.
- Windows 10 and 11 on x86_64: a zip to unpack and run.
- Every package carries the third-party licences. The macOS app is self-signed and not notarized by Apple, and the Linux and Windows packages are not signed; the README's "Install" section says what to do.

### Known limits

- Ethereum mainnet and Sepolia only; no L2.
- The desktop app has no judge seat.
- Company mode is not listed in the desktop settings for now; `seller-settings-company` and `buyer-settings-company` on the command line turn it on and off.
- The app carries no file for you: delivered texts, evidence originals, sealed packages and complaint files are handed over by each party through its own channel.
- A series of stages takes one candidate, and the buyer cannot open a later stage; a later stage posted after a key rotation can be paid by nobody, so publish every stage of a series before rotating the key.
- A case on a past contract lacks settling by call, cancelling, the expiry refund, the draw and opening, and a past contract's listing opens no new case.
- The command line does not change the four settings only the window needs: auto-lock, the refresh period, the language and the appearance.
- In the AppImage the command line is not exposed, and neither "Enable the eravon command" nor "Connect an AI app" is available; run straight from the dmg, both wait until the app is in Applications.
