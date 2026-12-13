# Changelog

[中文](CHANGELOG.md) | English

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
