
#[cfg(test)]
mod tests {
    use crate::vaultverbs::rotate::{self, In, Reach, BOTH_SEATS};
    use eravon_standard::{call, sol};
    use eravon_store::vault::Seat;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    const PIN: &str = "48261537";
    const PHRASE: &str = "test test test test test test test test test test test junk";
    const NOW: u64 = 1_790_000_000;
    const WRITER: &str = "rotate-live";
    const GWEI: u128 = 1_000_000_000;

    #[derive(Default)]
    struct Book {
        chain: u64,
        down: bool,
        limits: u32,
        l1: u128,
        jumps: u32,
        stuck: bool,
        keeps_up: bool,
        held: BTreeMap<String, u128>,
        revoked: Vec<String>,
        current: BTreeMap<String, String>,
        pending: BTreeMap<String, String>,
        entered: Vec<String>,
        consents: Vec<String>,
        natives: BTreeMap<String, u128>,
        counts: BTreeMap<String, u64>,
        sent: Vec<(String, String, &'static str)>,
    }

    fn hex(b: &[u8]) -> String {
        eravon::hexfmt::encode(b)
    }

    fn word(n: u128) -> String {
        format!("{n:064x}")
    }

    fn addr(a: &str) -> String {
        format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
    }

    fn key_at(data: &[u8], i: usize) -> String {
        format!("0x{}", &hex(data.get(4 + 32 * i..36 + 32 * i).unwrap_or(&[0; 32]))[26..])
    }

    impl Book {
        fn view(&self, data: &[u8]) -> String {
            let is = |f: sol::Fun| data.get(..4) == Some(f.selector().as_slice());
            let zero = "0".repeat(64);
            if is(sol::SUCCESSION_CURRENT) {
                let k = key_at(data, 0);
                return addr(self.current.get(&k).unwrap_or(&k));
            }
            if is(sol::SUCCESSION_PENDING) {
                return self.pending.get(&key_at(data, 0)).map_or(zero, |k| addr(k));
            }
            if is(sol::SUCCESSION_ENTERED) {
                return word(u128::from(self.entered.contains(&key_at(data, 0))));
            }
            if is(sol::ERC20_BALANCE_OF) {
                return word(self.held.get(&key_at(data, 0)).copied().unwrap_or(0));
            }
            if data.get(..4) == Some(&eravon_terms::derive::keccak(b"getEthBalance(address)")[..4]) {
                return word(self.natives.get(&key_at(data, 0)).copied().unwrap_or(0));
            }
            if data.get(..4) == Some(&eravon::cryptox::keccak256(b"getL1Fee(bytes)")[..4]) {
                return word(self.l1);
            }
            zero
        }

        fn many(&self, b: &[u8]) -> Option<String> {
            if b.get(..4)? != [0x82, 0xad, 0x56, 0xcb] {
                return None;
            }
            let b = &b[4..];
            let at = |i: usize| b.get(i + 24..i + 32).map_or(0, |w| w.iter().fold(0usize, |n, x| (n << 8) | *x as usize));
            let arr = at(0);
            let n = at(arr);
            let base = arr + 32;
            let (mut head, mut tail, mut off) = (word(0x20) + &word(n as u128), String::new(), 32 * n);
            for i in 0..n {
                let t = base + at(base + 32 * i);
                let bytes = t + at(t + 64);
                let out = self.view(b.get(bytes + 32..bytes + 32 + at(bytes))?);
                let one = [word(1), word(0x40), word((out.len() / 2) as u128), out].concat();
                head.push_str(&word(off as u128));
                off += one.len() / 2;
                tail.push_str(&one);
            }
            Some(head + &tail)
        }

        fn take(&mut self, raw: &[u8]) -> Result<String, String> {
            let tx = eravon_chain::tx::from_raw(raw).expect("a signed transaction");
            let from = hex(&tx.sender.expect("its sender"));
            let to = hex(&tx.to.expect("its receiver"));
            let items = eravon_chain::rlp::decode_all(&raw[1..]).expect("rlp");
            let num = |i: usize| items.list().expect("a list")[i].bytes().expect("a number").iter().fold(0u128, |n, x| (n << 8) | u128::from(*x));
            let plain = tx.input.is_empty() && num(6) > self.natives.get(&from).copied().unwrap_or(0) / 2;
            if plain && self.jumps > 0 {
                self.jumps -= 1;
                self.l1 += self.l1 / 4;
            }
            let (value, want) = (num(6), num(3) * num(4) + num(6) + if plain && self.stuck { u128::MAX / 2 } else { self.l1 });
            let hash = hex(&tx.hash);
            let have = self.natives.get(&from).copied().unwrap_or(0);
            if have < want {
                return Err(format!("insufficient funds for gas * price + value: have {have} want {want}"));
            }
            let is = |f: sol::Fun| tx.input.get(..4) == Some(f.selector().as_slice());
            if is(sol::REVOKE) && self.keeps_up {
                return Err("replacement transaction underpriced".into());
            }
            let what = if is(sol::SUCCESSION_DECLARE) {
                self.pending.insert(from.clone(), key_at(&tx.input, 0));
                "declare"
            } else if is(sol::SUCCESSION_ACCEDE) {
                let holder = key_at(&tx.input, 0);
                assert_eq!(self.pending.remove(&holder).as_deref(), Some(from.as_str()), "only the key declared accedes");
                self.current.insert(holder.clone(), from.clone());
                self.entered.extend([holder, from.clone()]);
                "accede"
            } else if is(sol::CONSENT) {
                self.consents.push(hex(&tx.input[tx.input.len() - 32..]));
                "consent"
            } else if is(sol::REVOKE) {
                self.revoked.push(hex(&tx.input[tx.input.len() - 32..]));
                "revoke"
            } else {
                "coin"
            };
            *self.natives.entry(from.clone()).or_default() -= value + 21_000 * num(3);
            *self.natives.entry(to).or_default() += value;
            *self.counts.entry(from.clone()).or_default() += 1;
            self.l1 += self.l1 / 8;
            self.sent.push((hash.clone(), from, what));
            Ok(hash)
        }

        fn answer(&mut self, body: &str) -> String {
            let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
            let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '\u{7d}']).next()).unwrap_or("1").trim().to_string();
            let params: Vec<eravon::json::Value> = req.member("params").and_then(|x| x.as_arr()).cloned().unwrap_or_default();
            let first = params.first().and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
            let head = 0x40 + self.sent.len();
            let found = self.sent.iter().any(|(h, ..)| *h == first);
            let said = match req.member("method").and_then(|m| m.as_str()).unwrap_or("") {
                "eth_chainId" => format!("\"0x{:x}\"", self.chain),
                "eth_blockNumber" => format!("\"0x{head:x}\""),
                "eth_getBlockByNumber" | "eth_getBlockByHash" => format!("{{\"baseFeePerGas\":\"0x{GWEI:x}\",\"hash\":\"0x{}\",\"number\":\"0x{head:x}\",\"parentHash\":\"0x{}\",\"timestamp\":\"0x{NOW:x}\"}}", "ab".repeat(32), "aa".repeat(32)),
                "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".into(),
                "eth_getCode" => if self.l1 > 0 && first == hex(&eravon_chain::send::DATA_FEE_ORACLE) { "\"0x60\"".into() } else { "\"0x\"".into() },
                eravon_chain::seam::M_GET_LOGS => "[]".into(),
                "eth_call" => {
                    let data = params.first().and_then(|x| x.member("data").or_else(|| x.member("input"))).and_then(|v| v.as_str()).and_then(eravon::hexfmt::decode).unwrap_or_default();
                    format!("\"0x{}\"", self.many(&data).unwrap_or_else(|| self.view(&data)))
                }
                "eth_getBalance" => format!("\"0x{:x}\"", self.natives.get(&first).copied().unwrap_or(0)),
                "eth_getTransactionCount" if self.limits > 0 => {
                    self.limits -= 1;
                    return format!("{{\"error\":{{\"code\":-32005,\"message\":\"rate limit exceeded\"}},\"id\":{id},\"jsonrpc\":\"2.0\"}}");
                }
                "eth_getTransactionCount" => format!("\"0x{:x}\"", self.counts.get(&first).copied().unwrap_or(0)),
                "eth_estimateGas" => "\"0x5208\"".into(),
                "eth_sendRawTransaction" => match self.take(&eravon::hexfmt::decode(&first).unwrap_or_default()) {
                    Ok(h) => format!("\"{h}\""),
                    Err(why) => return format!("{{\"error\":{{\"code\":-32000,\"message\":\"{why}\"}},\"id\":{id},\"jsonrpc\":\"2.0\"}}"),
                },
                "eth_getTransactionReceipt" if found => format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x1\",\"transactionHash\":\"{first}\",\"transactionIndex\":\"0x0\"}}", "ab".repeat(32)),
                _ => "null".into(),
            };
            format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{said}}}")
        }
    }

    struct Node {
        url: String,
        book: Arc<Mutex<Book>>,
    }

    impl Node {
        fn start(chain: u64) -> Node {
            let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let url = format!("http://{}", l.local_addr().expect("addr"));
            let book = Arc::new(Mutex::new(Book { chain, ..Book::default() }));
            let held = book.clone();
            std::thread::spawn(move || {
                for mut s in l.incoming().flatten() {
                    let held = held.clone();
                    std::thread::spawn(move || {
                        let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                        let body = loop {
                            match s.read(&mut buf) {
                                Ok(0) | Err(_) => return,
                                Ok(n) => raw.extend_from_slice(&buf[..n]),
                            }
                            let text = String::from_utf8_lossy(&raw).to_string();
                            if let Some(i) = text.find("\r\n\r\n") {
                                let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                                if raw.len() >= i + 4 + len {
                                    break text[i + 4..].to_string();
                                }
                            }
                        };
                        let mut b = held.lock().unwrap_or_else(|e| e.into_inner());
                        if b.down {
                            return;
                        }
                        let said = b.answer(&body);
                        drop(b);
                        let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).as_bytes());
                    });
                }
            });
            Node { url, book }
        }

        fn on<R>(&self, f: impl FnOnce(&mut Book) -> R) -> R {
            f(&mut self.book.lock().unwrap_or_else(|e| e.into_inner()))
        }

        fn whats(&self, from: &str) -> Vec<&'static str> {
            self.on(|b| b.sent.iter().filter(|(_, f, _)| f == from).map(|(.., w)| *w).collect())
        }
    }

    struct Home {
        data: String,
        s: eravon_vault::session::Session,
        seller: String,
        buyer: String,
    }

    fn home(nodes: &[&Node]) -> Home {
        use eravon_vault::onboard;
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let data = eravon_vault::testing::fresh();
        let seller = onboard::land(&data, onboard::Mode::First, Seat::Seller, "主钥", false, onboard::Source::Words(PHRASE), PIN, None, None, NOW).expect("first run").address.to_ascii_lowercase();
        let mut s = eravon_vault::session::Session::locked(&data);
        s.unlock(PIN).expect("opens");
        let (row, _) = eravon_vault::records::seat_of(&seller).expect("the identity");
        let buyer = row.address(eravon_vault::vault::role_of(Seat::Buyer)).expect("the buyer key").hex().to_ascii_lowercase();
        onboard::seat(&data, Seat::Buyer, &buyer, eravon_vault::chains::Ground::On(1), NOW).expect("the buyer seat");
        for k in [&seller, &buyer] {
            eravon_vault::store::change_home(&data, k, |h| {
                for (i, n) in nodes.iter().enumerate() {
                    let c = eravon_seal::ground::Chain { nodes: vec![n.url.clone()], ..eravon_seal::ground::Chain::new(n.on(|b| b.chain), eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
                    if i == 0 { eravon_vault::chains::only(h, c) } else { eravon_vault::chains::put(h, c, eravon_vault::chains::Measured::default()) }
                }
            })
            .expect("the nodes are kept");
        }
        Home { data, s, seller, buyer }
    }

    impl Home {
        fn go(&self, old: &str) -> rotate::Done {
            let reach = Reach { opts: crate::send::Opts { wait: Some(5), ..Default::default() }, ..Reach::default() };
            let i = In { data: &self.data, s: &self.s, reach: &reach, seat: Seat::Seller, old, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS };
            rotate::continue_on(&i, WRITER).expect("the rotation runs")
        }

        fn listed(&self, old: &str) -> rotate::Checklist {
            let reach = Reach::default();
            rotate::listed(&In { data: &self.data, s: &self.s, reach: &reach, seat: Seat::Seller, old, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS }).expect("listed").2
        }

        fn office(&self, seat: Seat) -> String {
            eravon_vault::accounts::active(&self.data, seat).expect("read").expect("a key in office").to_ascii_lowercase()
        }

        fn sells(&self, id: &str, owner: &str, signer: &str, chain: u64) -> String {
            self.version(id, owner, signer, chain, if signer == owner { 1 } else { 2 }, Some(NOW + 1_000_000), true, false).1
        }

        #[allow(clippy::too_many_arguments)]
        fn version(&self, id: &str, owner: &str, signer: &str, chain: u64, version: u64, posted: Option<u64>, current: bool, buyer_may_open: bool) -> (String, String) {
            use eravon_goods::{draft::Draft, goods, terms};
            let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
            let judges = vec![eravon_goods::resolve::JudgeEl { judge: "0x00000000000000000000000000000000000000b1".into(), amanah_hash: format!("0x{}", "11".repeat(32)), quote: "0x0102".into(), source: None }];
            let doc = terms::generate(&terms::Parts {
                chain_id: chain, name: id, description: "", delivery_note: "", goods_private: false, delivery_private: false, seller_key: signer, seller_payout: signer, seller_fund: signer,
                token: "0x00000000000000000000000000000000000000a4", amount: "1000", t1_secs: 86_400, t2_secs: 3_600, open_window: 7_200, buyer_may_open, ladder: &ladder, judges: &judges, guilds: &[], nonce: version, expiry: 2_000_000_000, series: None,
            });
            let st = eravon_vault::store::open_write(&self.data, WRITER, NOW).expect("writable");
            let tid = format!("terms-{id}-v{version}");
            let put = |kind, id: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]| {
                let _ = st.put(owner, kind, id, fields, parts, NOW).expect("written");
            };
            let hash = hex(&eravon_terms::doc::terms_hash(&doc.bytes));
            put(eravon_store::record::Kind::TermsDocument, &tid, &[("termsHash".to_string(), hash.clone())], &[(goods::PART_TERMS.to_string(), doc.bytes.clone())]);
            let mut listing = vec![("version".to_string(), version.to_string())];
            if let Some(until) = posted {
                listing.extend([("expiry".to_string(), until.to_string()), ("postedTx".to_string(), format!("0x{version:064x}")), ("link".to_string(), format!("eravon://open?e=v{version}"))]);
            }
            put(eravon_store::record::Kind::Payload, &goods::listing_id(id, version), &listing, &[]);
            let fields = [("draft", "false"), ("listed", "true"), ("version", version.to_string().as_str()), (goods::TERMS_ID, tid.as_str())].map(|(k, v)| (k.to_string(), v.to_string()));
            if current {
                put(eravon_store::record::Kind::Product, id, &fields, &[(goods::PART_DRAFT.to_string(), Draft { name: id.to_string(), ..Draft::default() }.seal())]);
            }
            let t = eravon_terms::doc::terms(&doc.bytes).expect("terms");
            (hex(&eravon_terms::derive::offer_digest_at(&t, 0).expect("an offer")), hash)
        }
    }

    #[test]
    fn a_chain_that_was_down_has_its_old_links_taken_down_when_it_is_back_and_the_card_names_the_key_in_office() {
        let (a, b) = (Node::start(1), Node::start(11_155_111));
        let h = home(&[&a, &b]);
        for n in [&a, &b] {
            n.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18)), (h.buyer.clone(), 10u128.pow(18))].into());
        }
        h.sells("g-a", &h.seller, &h.seller, 1);
        let kept = h.sells("g-b", &h.seller, &h.seller, 11_155_111);
        b.on(|x| x.down = true);
        let one = h.go(&h.seller);
        let new = h.office(Seat::Seller);
        assert!(new != h.seller && one.new == new && !one.left.is_empty(), "one chain handed over, the other stopped: {:?}", one.left);
        assert!(one.owed.iter().any(|x| x.chain == 11_155_111 && x.id == "g-b"), "victim: a seller not told that a link on the stopped chain waits: {:?}", one.owed);
        h.sells("g-b", &h.seller, &new, 11_155_111);
        b.on(|x| x.down = false);
        let two = h.go(&h.seller);
        assert!(b.on(|x| x.revoked.contains(&kept) && x.consents.is_empty()), "victim: a seller whose old links on a chain that was down stay up after the key is changed: {:?}", b.on(|x| x.sent.iter().map(|s| s.2).collect::<Vec<_>>()));
        assert!(two.left.is_empty() && two.owed.is_empty() && two.owed_other == 0, "{:?} {:?}", two.left, two.owed);
        assert_eq!(two.new, new, "victim: one who copies the new key off the card and is paid on the key just retired");
    }

    #[test]
    fn every_version_still_out_goes_down_with_the_key_whatever_its_setting_and_no_other() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        let far = Some(NOW + 1_000_000);
        let old = h.version("g-a", &h.seller, &h.seller, 1, 1, far, false, false).1;
        let on_sale = h.version("g-a", &h.seller, &h.seller, 1, 2, far, false, true).1;
        let lapsed = h.version("g-b", &h.seller, &h.seller, 1, 1, Some(NOW - 1), false, false).1;
        let never_out = h.version("g-a", &h.seller, &h.seller, 1, 3, None, true, true).1;
        let never_out_b = h.version("g-b", &h.seller, &h.seller, 1, 2, None, true, false).1;
        let l = h.listed(&h.seller);
        assert_eq!((l.terms.len(), l.offers.len(), l.kept.len(), l.txs), (2, 0, 0, 4), "victim: a seller shown another number than what goes out: two versions down, a declaration and an accession");
        let one = h.go(&h.seller);
        assert!(one.left.is_empty(), "{:?}", one.left);
        let mut down = a.on(|x| x.revoked.clone());
        down.sort();
        let mut want = vec![old, on_sale];
        want.sort();
        assert_eq!(down, want, "victim: a seller who changed the key and whose old links are still up; nor one that lapsed ({lapsed}) or was never out ({never_out}, {never_out_b})");
        assert!(a.on(|x| x.consents.is_empty()), "victim: a buyer who pays an old link a key change made good again");
        assert_eq!(a.whats(&h.office(Seat::Seller)).first(), Some(&"accede"), "the key is changed before anything goes down");
        let kept = eravon_goods::goods::relist::versions(&h.data, &h.seller, "g-a").expect("read");
        assert_eq!(kept.iter().map(|v| (v.version, v.revoked)).collect::<Vec<_>>(), vec![(1, true), (2, true), (3, false)], "each version is kept as what it is");
        assert!(eravon_goods::goods::list(&h.data, &h.seller, "").expect("listed").iter().find(|r| r.id == "g-a").is_some_and(|r| r.revoked), "and the product as taken down");
        let new = h.office(Seat::Seller);
        let again = h.version("g-a", &h.seller, &new, 1, 4, far, true, false).1;
        assert!(!a.on(|x| x.revoked.contains(&again)) && eravon_goods::goods::payable(&h.data, &h.seller, "g-a", NOW).expect("read").iter().any(|v| v.version == 4), "published again under the new key, the new version stands");
        assert!(matches!(rotate::seg_of(&wire_of(&a), &new, None), rotate::Seg::Open), "and its key is the one in office");
    }

    fn wire_of(n: &Node) -> crate::shared::Wire {
        let chain = n.on(|b| b.chain);
        crate::shared::Wire { t: eravon_chain::transport::Auto::web_roots().expect("a transport"), table: eravon_chain::endpoints::Table::new(chain, vec![n.url.clone()]).expect("a table"), source: crate::home::Source::Inline, chain_id: chain, logic: eravon_literals::constants::STANDARD_TABLE.logic.to_string(), registries: Vec::new() }
    }

    fn ordered(h: &Home, id: &str, version: u64, at: &str) {
        use eravon_watch::order::{part_terms, save, Order, State};
        let v = eravon_goods::goods::relist::versions(&h.data, &h.seller, id).expect("read").into_iter().find(|v| v.version == version).expect("the version");
        let o = Order { id: format!("o-{id}-{version}"), instance: at.into(), state: State::Awaiting, open_by: NOW + 5_000, expiry: 2_000_000_000, token: "0x00000000000000000000000000000000000000a4".into(), case_id: format!("0x{}", "cd".repeat(32)), buyer_key: h.buyer.clone(), buyer_payout: h.buyer.clone(), verdict: "payable".into(), need: "1000".into(), candidate: 0, balance: "0".into(), gap: "1000".into(), note: String::new(), notice: String::new(), notice_at: 0, deploy_tx: String::new(), expire_tx: String::new(), source: "paste".into(), opened: 0, extra: Vec::new() };
        save(&h.data, WRITER, NOW, &h.seller, &o, &[(part_terms(), v.terms)]).expect("kept");
    }

    #[test]
    fn a_version_with_a_paid_order_not_yet_opened_stays_up_and_the_rest_goes_down() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        let far = Some(NOW + 1_000_000);
        let quiet = h.version("g-a", &h.seller, &h.seller, 1, 1, far, false, false).1;
        let (offer, open) = h.version("g-a", &h.seller, &h.seller, 1, 2, far, false, true);
        let unpaid = h.version("g-a", &h.seller, &h.seller, 1, 3, far, true, false).1;
        let at = |n: u8| format!("0x{}", format!("{n:02x}").repeat(20));
        for v in 1..=3 {
            ordered(&h, "g-a", v, &at(v as u8));
        }
        a.on(|x| x.held = [(at(1), 400), (at(2), 1000)].into());
        let l = h.listed(&h.seller);
        assert_eq!((l.terms.len(), l.offers.len(), l.kept.len(), l.txs), (1, 1, 2, 4));
        a.on(|x| x.keeps_up = true);
        assert_eq!(h.go(&h.seller).owed.len(), 1, "the one to take down did not go through");
        a.on(|x| x.keeps_up = false);
        let one = h.go(&h.office(Seat::Seller));
        assert!(one.left.is_empty() && one.owed.is_empty(), "{:?}", one.left);
        assert_eq!(a.on(|x| x.revoked.clone()), vec![unpaid], "victim: a buyer who paid (400 of 1000 on {quiet}, all of it on {open}) and whose order opens into a refund because its version was taken down");
        assert_eq!(a.on(|x| x.consents.clone()), vec![offer], "victim: a buyer who may open the order paid and finds the offer signed by a key no longer in office");
        assert!(h.go(&h.office(Seat::Seller)).left.is_empty() && a.on(|x| x.revoked.len()) == 1, "a run again takes none of them down");
    }

    #[test]
    fn a_key_change_is_done_though_no_link_could_be_taken_down_and_going_on_takes_them_down() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| (x.natives, x.keeps_up) = ([(h.seller.clone(), 10u128.pow(18))].into(), true));
        let far = Some(NOW + 1_000_000);
        let (first, second) = (h.version("g-a", &h.seller, &h.seller, 1, 1, far, false, true).1, h.version("g-a", &h.seller, &h.seller, 1, 2, far, true, false).1);
        let one = h.go(&h.seller);
        let new = h.office(Seat::Seller);
        assert!(new != h.seller && a.on(|x| x.current.get(&h.seller) == Some(&new)), "victim: a seller whose key change is held up by an old link");
        assert_eq!((one.owed.len(), one.left.len(), a.on(|x| x.revoked.len())), (2, 2, 0), "both said as still to do: {:?} {:?}", one.owed, one.left);
        ordered(&h, "g-a", 1, &format!("0x{}", "01".repeat(20)));
        a.on(|x| (x.keeps_up, x.held) = (false, [(format!("0x{}", "01".repeat(20)), 1000)].into()));
        let two = h.go(&new);
        assert_eq!((two.new, a.on(|x| x.revoked.clone())), (new, vec![second]), "victim: a buyer whose payment came in between ({first}), taken down when the change went on");
        assert!(two.left.is_empty() && two.owed.is_empty() && a.on(|x| x.consents.len()) == 1, "{:?} {:?}", two.left, two.owed);
    }

    #[test]
    fn a_link_the_former_key_signed_is_no_link_that_still_takes_orders() {
        let (a, b) = (Node::start(1), Node::start(11_155_111));
        let h = home(&[&a, &b]);
        for n in [&a, &b] {
            n.on(|x| (x.natives, x.keeps_up) = ([(h.seller.clone(), 10u128.pow(18))].into(), true));
        }
        let far = Some(NOW + 1_000_000);
        h.version("g-a", &h.seller, &h.seller, 1, 1, far, false, false);
        h.version("g-a", &h.seller, &h.seller, 1, 2, far, true, false);
        h.version("g-b", &h.seller, &h.seller, 11_155_111, 1, far, true, false);
        let seen = |me: &str, id: &str| {
            let v = eravon_goods::goods::view(&h.data, me, id, NOW).expect("viewed");
            (v.links.iter().map(|l| l.version).collect::<Vec<_>>(), v.rekeyed, v.ended_with_the_key(), v.current_link().is_some())
        };
        assert_eq!(seen(&h.seller, "g-a"), (vec![2, 1], 0, false, true));
        b.on(|x| x.down = true);
        h.go(&h.seller);
        let new = h.office(Seat::Seller);
        assert_eq!(seen(&new, "g-a"), (vec![], 2, true, false), "victim: a seller whose product page says a link still takes orders when no buyer can pay it");
        assert_eq!(seen(&new, "g-b"), (vec![1], 0, false, true), "a chain the change has not reached: the former key is still in office there");
        b.on(|x| x.down = false);
        h.go(&new);
        assert_eq!(seen(&new, "g-b"), (vec![], 1, true, false));
        h.version("g-a", &h.seller, &new, 1, 3, far, true, false);
        assert_eq!(seen(&new, "g-a"), (vec![3], 2, false, true), "published again, the new link is the one shown");
    }

    #[test]
    fn what_a_former_version_left_to_register_is_taken_down_instead() {
        use eravon_store::settings::{hand_on, HandOn};
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| (x.natives, x.keeps_up) = ([(h.seller.clone(), 10u128.pow(18))].into(), true));
        let (offer, terms) = h.version("g-a", &h.seller, &h.seller, 1, 1, Some(NOW + 1_000_000), true, true);
        h.go(&h.seller);
        let new = h.office(Seat::Seller);
        eravon_vault::store::change_identity(&h.data, &new, |t| t.hand_on = vec![HandOn { chain: 1, from: h.seller.clone(), kind: hand_on::OFFER.into(), id: "g-a".into(), digest: offer, logic: String::new(), how: hand_on::REGISTER.into(), landed: false }]).expect("as a former version left it");
        a.on(|x| x.keeps_up = false);
        let two = h.go(&new);
        assert!(two.left.is_empty() && two.owed.is_empty(), "{:?} {:?}", two.left, two.owed);
        assert_eq!(a.on(|x| (x.revoked.clone(), x.consents.len())), (vec![terms], 0), "victim: a seller who updates half way through a key change and has old links made good again");
    }

    #[test]
    fn a_fee_that_climbs_while_the_rest_is_moved_is_met_and_a_rest_that_stays_is_no_failed_change() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| (x.natives, x.l1, x.jumps) = ([(h.seller.clone(), 10u128.pow(18))].into(), 10u128.pow(12), 1));
        h.sells("g-a", &h.seller, &h.seller, 1);
        let one = h.go(&h.seller);
        assert!(one.left.is_empty() && one.unswept.is_empty() && one.unswept_why.is_empty(), "victim: one whose change is told as failed for a few wei: {:?} {:?}", one.left, one.unswept_why);
        assert!(one.swept.iter().any(|s| matches!(s.how, rotate::Sweep::Moved { .. })), "{:?}", one.swept);
        let b = Node::start(1);
        let h = home(&[&b]);
        b.on(|x| (x.natives, x.l1, x.stuck) = ([(h.seller.clone(), 10u128.pow(18))].into(), 10u128.pow(12), true));
        h.sells("g-a", &h.seller, &h.seller, 1);
        let two = h.go(&h.seller);
        assert!(two.left.is_empty() && h.office(Seat::Seller) == two.new, "the change is done: {:?}", two.left);
        assert_eq!((two.unswept.clone(), two.unswept_why.len()), (vec![1], 1), "and what stayed behind is said on its own");
        b.on(|x| x.stuck = false);
        let three = h.go(&h.seller);
        assert!(three.unswept.is_empty() && three.swept.iter().any(|s| matches!(s.how, rotate::Sweep::Moved { .. })), "run again, it goes on with the rest: {:?} {:?}", three.unswept, three.unswept_why);
    }

    #[test]
    fn a_seat_never_used_on_chain_takes_its_new_key_here_and_the_next_change_goes_through() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        h.sells("g-a", &h.seller, &h.seller, 1);
        let one = h.go(&h.seller);
        let (seller, buyer) = (h.office(Seat::Seller), h.office(Seat::Buyer));
        assert!(one.left.is_empty() && one.owed_other == 0, "victim: a seller whose buyer seat was never used, told it lacks ETH: {:?}", one.left);
        assert!(seller != h.seller && buyer != h.buyer, "both seats have their new key");
        assert!(a.whats(&h.buyer).is_empty() && a.whats(&buyer).is_empty(), "nothing is sent for the buyer seat");
        assert_eq!(a.whats(&h.seller).first(), Some(&"declare"));
        let two = h.go(&seller);
        assert!(two.left.is_empty() && h.office(Seat::Seller) != seller && h.office(Seat::Buyer) != buyer, "victim: a seller who cannot change the key again: {:?}", two.left);
        assert!(rotate::turned_before(&h.data, &h.seller) && !rotate::turned_before(&home(&[&a]).data, &h.seller), "a key changed once is known as such");
    }

    fn asked(h: &Home) -> crate::fault::R<rotate::Done> {
        let reach = Reach { opts: crate::send::Opts { wait: Some(5), ..Default::default() }, ..Reach::default() };
        rotate::continue_on(&In { data: &h.data, s: &h.s, reach: &reach, seat: Seat::Buyer, old: &h.buyer, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS }, WRITER)
    }

    #[test]
    fn an_identity_never_used_is_changed_here_once_its_chains_are_read_and_not_a_step_before() {
        let (a, b) = (Node::start(1), Node::start(11_155_111));
        let h = home(&[&a, &b]);
        b.on(|x| x.down = true);
        let f = asked(&h).expect_err("one chain cannot be read");
        assert!(matches!(&f, crate::fault::Fault::Down { token, why, .. } if token == rotate::E_ROTATE_UNSURE && why.contains("11155111") && why.contains(&h.buyer)), "victim: one with a new identity and no ETH who is asked for a network fee and is not told which chain could not be read: {f:?}");
        assert!(eravon_vault::accounts::next_of(&h.data, &h.buyer).is_none() && eravon_vault::accounts::next_of(&h.data, &h.seller).is_none(), "no key is made and no chain is left half way");
        b.on(|x| (x.down, x.limits) = (false, 4));
        let one = asked(&h).expect("read after waiting out the limit");
        assert!(one.left.is_empty() && one.sent.is_empty() && one.judged.is_empty(), "{:?} {:?}", one.left, one.judged);
        assert!(h.office(Seat::Buyer) != h.buyer && h.office(Seat::Seller) != h.seller, "both seats have their new key");
        assert!(a.on(|x| x.sent.is_empty()) && b.on(|x| x.sent.is_empty()), "nothing is sent");
    }

    fn keeps(h: &Home, owner: &str, kind: eravon_store::record::Kind, id: &str, fields: &[(&str, &str)]) {
        let st = eravon_vault::store::open_write(&h.data, WRITER, NOW).expect("writable");
        let fields: Vec<(String, String)> = fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        st.put(owner, kind, id, &fields, &[], NOW).expect("written");
    }

    #[test]
    fn what_this_device_keeps_for_itself_is_no_use_of_the_key_and_what_went_out_under_it_is() {
        use eravon_store::record::Kind as K;
        let a = Node::start(1);
        let h = home(&[&a]);
        keeps(&h, &h.buyer, K::CasePost, eravon_dispute::host::SELF_ID, &[("since", "1"), ("pub:0xb1 wss://relay.example.test", "2")]);
        for (kind, id, fields) in [
            (K::CasePost, "facts-0123456789abcdef", vec![]),
            (K::CasePost, "facts-key-1", vec![]),
            (K::CasePost, "words-on-their-way", vec![]),
            (K::OrderLabel, "label-1", vec![]),
            (K::NotificationRead, "read-1", vec![]),
            (K::Product, "p-draft", vec![("draft", "true"), ("listed", "true")]),
        ] {
            keeps(&h, &h.buyer, kind, id, &fields);
        }
        let one = asked(&h).expect("victim: one with a new identity and no ETH, whose window took in mail once, asked for a network fee to change a key nothing was ever done with");
        assert!(one.left.is_empty() && one.sent.is_empty() && one.judged.is_empty(), "{:?} {:?}", one.left, one.judged);
        assert!(h.office(Seat::Buyer) != h.buyer && a.on(|x| x.sent.is_empty()), "changed here, nothing sent");
        for (kind, id, fields) in [
            (K::Product, "p-out", vec![("draft", "false"), ("listed", "false")]),
            (K::TermsDocument, "terms-1", vec![]),
            (K::OfferSignature, "sig-1", vec![]),
            (K::Payload, "listing-1", vec![]),
            (K::Receipt, "receipt-1", vec![]),
            (K::OrderFile, "pack-1", vec![]),
            (K::Dossier, "dossier-1", vec![]),
            (K::DeliveryListing, "delivery-1", vec![]),
            (K::TxReceipt, "tx-1", vec![]),
            (K::EvidenceOutbox, "evidence-1", vec![]),
            (K::CasePost, "post-0123456789abcdef", vec![]),
        ] {
            let h = home(&[&a]);
            keeps(&h, &h.buyer, kind, id, &fields);
            let reach = Reach::default();
            let i = In { data: &h.data, s: &h.s, reach: &reach, seat: Seat::Buyer, old: &h.buyer, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS };
            assert!(matches!(rotate::used_on_chain(&i, Seat::Buyer, &h.buyer), rotate::Trace::Used(why) if why.contains(kind.word()) && why.contains(id)), "{}: victim: a seller whose links others hold die with no word on chain; and the record is named", kind.word());
        }
    }

    #[test]
    fn a_new_key_made_beside_another_takes_a_name_no_identity_here_has() {
        let of = |labels: &[&str]| rotate::unused_label(&labels.iter().map(|l| l.to_string()).collect::<Vec<_>>(), "k");
        assert_eq!(of(&["a"]), "k");
        assert_eq!(of(&["a", "k"]), "k 2");
        assert_eq!(of(&["k", "K 2", " k 3 "]), "k 4", "victim: one with five rows of one name in the menu, who takes payment on the wrong one");
    }

    #[test]
    fn a_key_that_signed_in_to_a_site_has_been_used_and_its_change_is_told_on_chain() {
        let a = Node::start(1);
        let h = home(&[&a]);
        let reach = Reach::default();
        let i = In { data: &h.data, s: &h.s, reach: &reach, seat: Seat::Buyer, old: &h.buyer, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS };
        assert_eq!(rotate::used_on_chain(&i, Seat::Buyer, &h.buyer), rotate::Trace::Unused);
        crate::deskops::web::signed(&h.s, &h.buyer, "sign in to site.example").expect("signed");
        assert!(matches!(rotate::used_on_chain(&i, Seat::Buyer, &h.buyer), rotate::Trace::Used(_)), "victim: one whose account at a site hangs on a key changed without a word on chain");
        assert_eq!(rotate::used_on_chain(&i, Seat::Seller, &h.seller), rotate::Trace::Unused, "the other key never signed in");
        let kept = eravon_vault::store::read_identity(&h.data, &h.buyer).expect("reads");
        assert!(kept.has_signed_out(&h.buyer) && !String::from_utf8_lossy(&kept.seal()).contains("site.example"), "which site is not kept");
    }

    #[test]
    fn a_change_left_at_the_first_step_on_every_chain_finishes_here_when_the_key_was_never_used() {
        let a = Node::start(1);
        let h = home(&[&a]);
        let (new, _) = eravon_vault::accounts::next_words(&h.s, &h.buyer).expect("a new key waits");
        for (seat, old) in [(Seat::Buyer, &h.buyer), (Seat::Seller, &h.seller)] {
            let next = if seat == Seat::Buyer { new.clone() } else { eravon_vault::accounts::next_of(&h.data, old).expect("the other seat's") };
            eravon_vault::store::change_identity(&h.data, &next, |t| t.rotation.push(eravon_store::settings::Passed { from: old.clone(), chain: 1, ..Default::default() })).expect("left at the first step");
        }
        let one = asked(&h).expect("victim: one whose change stopped for a fee it never needed, asked for it again on every run");
        assert!(one.left.is_empty() && one.sent.is_empty() && h.office(Seat::Buyer).eq_ignore_ascii_case(&new), "{:?} {:?}", one.left, one.sent);
        assert_eq!(one.owed_other, 0);
    }

    #[test]
    fn a_seat_that_cannot_be_judged_waits_and_the_one_in_use_goes_on() {
        let (a, b) = (Node::start(1), Node::start(11_155_111));
        let h = home(&[&a, &b]);
        for n in [&a, &b] {
            n.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        }
        h.sells("g-a", &h.seller, &h.seller, 1);
        b.on(|x| x.down = true);
        let one = h.go(&h.seller);
        assert_ne!(h.office(Seat::Seller), h.seller, "the seller seat is changed where its chain answers");
        assert!(one.left.iter().any(|l| l.detail.contains(rotate::E_ROTATE_UNSURE) && l.what.eq_ignore_ascii_case(&h.buyer)), "the buyer seat is named as waiting: {:?}", one.left);
        assert!(one.judged.iter().any(|(s, _)| *s == Seat::Seller), "why the seller seat goes on chain is said: {:?}", one.judged);
        assert_eq!(h.office(Seat::Buyer), h.buyer);
        b.on(|x| x.down = false);
        let two = h.go(&h.seller);
        assert!(two.left.is_empty() && h.office(Seat::Buyer) != h.buyer, "victim: a seller whose other seat stays on the old key for good: {:?}", two.left);
        assert!(a.whats(&h.buyer).is_empty() && b.whats(&h.buyer).is_empty(), "nothing is sent for it");
    }

    #[test]
    fn the_fee_handed_to_the_new_key_covers_an_l1_fee_that_rises_before_it_is_used() {
        let a = Node::start(10);
        a.on(|x| x.l1 = 222_998_308);
        let h = home(&[&a]);
        a.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        h.sells("g-a", &h.seller, &h.seller, 10);
        let one = h.go(&h.seller);
        assert!(one.left.is_empty(), "victim: one whose key change stops half way for a few wei: {:?}", one.left);
        assert_eq!(a.whats(&h.office(Seat::Seller)).iter().filter(|w| **w == "accede").count(), 1);
    }

    #[test]
    fn a_key_that_cannot_pay_is_named_with_its_seat_and_what_is_missing() {
        let a = Node::start(1);
        let h = home(&[&a]);
        h.sells("g-a", &h.seller, &h.seller, 1);
        let reach = Reach { opts: crate::send::Opts { wait: Some(5), ..Default::default() }, ..Reach::default() };
        let i = In { data: &h.data, s: &h.s, reach: &reach, seat: Seat::Seller, old: &h.seller, now: NOW, let_expire: &[], coins: Some(&[]), sends: &BOTH_SEATS };
        let f = rotate::continue_on(&i, WRITER).expect_err("nothing to pay with");
        let crate::fault::Fault::Down { token, why, .. } = &f else { panic!("{f:?}") };
        let (seat, key, rest) = rotate::fee_whose(why).expect("whose key");
        assert_eq!((token.as_str(), seat, key.as_str()), (rotate::E_ROTATE_FEE, Some(Seat::Seller), h.seller.as_str()), "victim: one told a wallet lacks ETH while the wallet on the screen has plenty");
        assert!(crate::send::fee_gap(&rest).is_some_and(|g| g.wei.parse::<u128>().is_ok_and(|n| n > 0)), "{rest}");
        assert!(call::declare(&h.seller).is_ok());
    }

    #[test]
    fn going_on_with_nothing_left_does_not_change_the_key_again_unless_it_is_asked_for() {
        let a = Node::start(1);
        let h = home(&[&a]);
        a.on(|x| x.natives = [(h.seller.clone(), 10u128.pow(18))].into());
        h.sells("g-a", &h.seller, &h.seller, 1);
        let run = |extra: &[(&str, &str)]| {
            let mut s = eravon_vault::session::Session::locked(&h.data);
            s.unlock(PIN).expect("opens");
            let mut c = crate::home::session_ctx(h.data.clone(), NOW, WRITER.into(), Seat::Seller, s);
            c.stand_on(1);
            let f = crate::shared::Flags::named(&[&[("continue", "true"), ("send", "true"), ("leave-coins", "true"), ("wait", "5")], extra].concat());
            crate::vaultverbs::rotateverb::rotate(&c, &f)
        };
        run(&[]).expect("the first change is started by the same command");
        let (key, sent) = (h.office(Seat::Seller), a.on(|x| x.sent.len()));
        assert_ne!(key, h.seller);
        let f = run(&[]).expect_err("nothing left");
        assert!(matches!(&f, crate::fault::Fault::Down { token, why, .. } if token == rotate::E_ROTATE_NOTHING_LEFT && why.contains(&key) && why.contains("--once-more")), "{f:?}");
        assert_eq!((h.office(Seat::Seller), a.on(|x| x.sent.len())), (key.clone(), sent), "victim: one who pressed twice and changed the key again");
        run(&[("once-more", "true")]).expect("asked for by name");
        assert_ne!(h.office(Seat::Seller), key);
    }
}
