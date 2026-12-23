#[cfg(test)]
pub(crate) mod stub {
    use eravon_standard::{call, sol};
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    pub(crate) const AT: u64 = super::super::bench::NOW;

    #[derive(Default)]
    pub(crate) struct Told {
        pub raws: Vec<Vec<u8>>,
        pub commits: Vec<(String, String)>,
        pub held: Option<usize>,
        pub reverted: Vec<String>,
        pub mined: u64,
        pub seats: Vec<(String, u8, u64)>,
        pub rekeyed: Vec<(String, String)>,
        pub party: Option<String>,
        pub down: bool,
        pub asked: usize,
        pub natives: Vec<(String, u128)>,
        pub base_fee: Option<u64>,
        pub headless: bool,
        pub methods: Vec<String>,
    }

    impl Told {
        fn seen(&self) -> usize {
            self.held.unwrap_or(self.commits.len())
        }
    }

    pub(crate) struct Stub {
        pub url: String,
        pub told: Arc<Mutex<Told>>,
    }

    pub(crate) struct Parties {
        pub seller: String,
        pub buyer: String,
        pub sender: String,
        pub instance: String,
        pub case_id: [u8; 32],
    }

    fn hex(b: &[u8]) -> String {
        eravon::hexfmt::encode(b)
    }

    fn word(n: u64) -> String {
        format!("{n:064x}")
    }

    fn addr(a: &str) -> String {
        format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
    }

    fn view(data: &[u8], p: &Parties, t: &Told) -> String {
        let is = |d: &[u8]| data.get(..4) == d.get(..4);
        if is(&call::view(sol::STATUS).expect("status")) {
            return [word(3), word(t.seats.len().max(1) as u64)].into_iter().chain((2..16).map(|_| word(0))).collect();
        }
        if is(&call::view(sol::STAGE).expect("stage")) {
            return [addr(&p.seller), addr(&p.buyer), word(0), word(0), word(0), word(7)].concat();
        }
        if is(&call::view(sol::PARTY_ROLES).expect("partyRoles")) {
            let roles = "buyer,seller";
            return [word(0x20), word(roles.len() as u64), format!("{:0<64}", &hex(roles.as_bytes())[2..])].concat();
        }
        if is(&call::seat_of(&p.case_id, 0).expect("seatOf")) {
            let (judge, state, accepted) = t.seats.get(at(data, 4 + 32)).cloned().unwrap_or_else(|| (p.seller.clone(), 0, 1));
            let buyer = t.party.as_ref().unwrap_or(&p.buyer);
            let parties = [buyer, &p.seller, &p.seller, buyer, &p.seller];
            let mut s = vec![word(0x20), addr(&judge), word(0), word(0), word(0), word(1), word(AT + 1_000_000), word(accepted), word(u64::from(state))];
            s.extend((8..15).map(|_| word(0)));
            s.push(word(16 * 32));
            s.push(word(parties.len() as u64));
            s.extend(parties.iter().map(|x| addr(x)));
            return s.concat();
        }
        if is(&call::succession_current(&[0u8; 20]).expect("current")) {
            let asked = hex(data.get(4..36).unwrap_or(&[0; 32]))[2..].to_string();
            return t.rekeyed.iter().find(|(was, _)| addr(was) == asked).map_or(asked, |(_, now)| addr(now));
        }
        if is(&eravon_terms::derive::keccak(b"getEthBalance(address)")) {
            let who = format!("0x{}", hex(data.get(16..36).unwrap_or(&[0; 20])).trim_start_matches("0x"));
            return format!("{:064x}", t.natives.iter().find(|(a, _)| *a == who).map_or(1_000_000_000_000_000_000, |(_, n)| *n));
        }
        if is(&eravon_terms::derive::keccak(b"getBasefee()")) {
            return word(0);
        }
        (0..8).map(|_| word(0)).collect()
    }

    fn at(b: &[u8], i: usize) -> usize {
        b.get(i + 24..i + 32).map_or(0, |w| w.iter().fold(0usize, |n, x| (n << 8) | *x as usize))
    }

    fn many(b: &[u8], p: &Parties, told: &Told) -> Option<String> {
        if b.get(..4)? != [0x82, 0xad, 0x56, 0xcb] {
            return None;
        }
        let b = &b[4..];
        let arr = at(b, 0);
        let n = at(b, arr);
        let base = arr + 32;
        let (mut head, mut tail, mut off) = (word(0x20) + &word(n as u64), String::new(), 32 * n);
        for i in 0..n {
            let t = base + at(b, base + 32 * i);
            let bytes = t + at(b, t + 64);
            let len = at(b, bytes);
            let out = view(b.get(bytes + 32..bytes + 32 + len)?, p, told);
            let one = [word(1), word(0x40), word((out.len() / 2) as u64), out].concat();
            head.push_str(&word(off as u64));
            off += one.len() / 2;
            tail.push_str(&one);
        }
        Some(head + &tail)
    }

    fn body_of(s: &mut std::net::TcpStream) -> Option<String> {
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match s.read(&mut buf) {
                Ok(0) | Err(_) => return None,
                Ok(n) => raw.extend_from_slice(&buf[..n]),
            }
            let text = String::from_utf8_lossy(&raw).to_string();
            if let Some(i) = text.find("\r\n\r\n") {
                let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                if raw.len() >= i + 4 + len {
                    return Some(text[i + 4..].to_string());
                }
            }
        }
    }

    fn row(p: &Parties, topics: &[String], data: &str, tx: &str, index: usize) -> String {
        let topics = topics.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(",");
        format!("{{\"address\":\"{}\",\"blockHash\":\"0x{}\",\"blockNumber\":\"0x30\",\"data\":\"0x{data}\",\"logIndex\":\"0x{index:x}\",\"removed\":false,\"topics\":[{topics}],\"transactionHash\":\"{tx}\",\"transactionIndex\":\"0x0\"}}", p.instance, "ab".repeat(32))
    }

    fn logs(t: &Told, p: &Parties, asked: &str) -> String {
        let opened = row(p, &[hex(&sol::OPENED.topic0()), hex(&p.case_id), format!("0x{}", addr(&p.seller)), format!("0x{}", addr(&p.buyer))], &[addr(&p.seller), word(1000), word(0)].concat(), &format!("0x{}", "11".repeat(32)), 0);
        let committed = sol::event_by_topic(&eravon_terms::derive::keccak(b"Committed(bytes32,address,bytes32)")).expect("the event");
        let mut all = vec![(sol::OPENED.topic0(), opened)];
        for (i, (tx, manifest)) in t.commits.iter().take(t.seen()).enumerate().filter(|(_, (tx, manifest))| !manifest.is_empty() && !t.reverted.contains(tx)) {
            all.push((committed.topic0(), row(p, &[hex(&committed.topic0()), hex(&p.case_id), format!("0x{}", addr(&p.sender))], manifest, tx, i + 1)));
        }
        let named = all.iter().any(|(t0, _)| asked.contains(&hex(t0)));
        format!("[{}]", all.into_iter().filter(|(t0, _)| !named || asked.contains(&hex(t0))).map(|(_, r)| r).collect::<Vec<_>>().join(","))
    }

    fn answer(body: &str, told: &Mutex<Told>, p: &Parties) -> String {
        let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
        let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
        let params: Vec<eravon::json::Value> = req.member("params").and_then(|x| x.as_arr()).cloned().unwrap_or_default();
        let first = params.first().and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
        let mut t = told.lock().unwrap_or_else(|e| e.into_inner());
        let place = t.commits.iter().position(|(tx, _)| *tx == first);
        t.methods.push(method.clone());
        match method.as_str() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{:x}\"", 0x40 + t.mined),
            "eth_getBlockByNumber" if t.headless && first != "latest" => "null".to_string(),
            "eth_getBlockByNumber" | "eth_getBlockByHash" => format!("{{\"baseFeePerGas\":\"0x{:x}\",\"hash\":\"0x{}\",\"number\":\"0x{:x}\",\"parentHash\":\"0x{}\",\"timestamp\":\"0x{AT:x}\"}}", t.base_fee.unwrap_or(1_000_000_000), "ab".repeat(32), 0x40 + t.mined, "aa".repeat(32)),
            "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
            "eth_getCode" if first == p.instance => format!("\"{}\"", hex(&eravon_terms::derive::runtime(eravon_literals::constants::STANDARD_TABLE.logic))),
            "eth_getCode" => "\"0x\"".to_string(),
            "eth_getLogs" => logs(&t, p, &body.to_ascii_lowercase()),
            "eth_call" => {
                let data = params.first().and_then(|x| x.member("data").or_else(|| x.member("input"))).and_then(|v| v.as_str()).and_then(eravon::hexfmt::decode).unwrap_or_default();
                format!("\"0x{}\"", many(&data, p, &t).unwrap_or_else(|| view(&data, p, &t)))
            }
            "eth_getBalance" => format!("\"0x{:x}\"", t.natives.iter().find(|(a, _)| *a == first).map_or(1_000_000_000_000_000_000, |(_, n)| *n)),
            "eth_getTransactionCount" => {
                let pending = params.get(1).and_then(|x| x.as_str()) == Some("pending");
                format!("\"0x{:x}\"", if pending { t.commits.len() } else { t.seen() })
            }
            "eth_estimateGas" => "\"0x5208\"".to_string(),
            "eth_sendRawTransaction" => {
                let bytes = eravon::hexfmt::decode(&first).unwrap_or_default();
                let h = hex(&eravon::cryptox::keccak256(&bytes));
                let mark = &call::Action::Commit { case_id: p.case_id, manifest: [0; 32] }.call(&p.instance).expect("a commit").data[..36].to_vec();
                let manifest = bytes.windows(mark.len()).position(|w| w == mark.as_slice()).map(|i| hex(&bytes[i + mark.len()..i + mark.len() + 32])[2..].to_string()).unwrap_or_default();
                t.raws.push(bytes);
                if !t.commits.iter().any(|(x, _)| *x == h) {
                    t.commits.push((h.clone(), manifest));
                }
                format!("\"{h}\"")
            }
            "eth_getTransactionReceipt" => match place.filter(|i| *i < t.seen()) {
                Some(_) => format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x{}\",\"transactionHash\":\"{first}\",\"transactionIndex\":\"0x0\"}}", "ab".repeat(32), u8::from(!t.reverted.contains(&first))),
                None => "null".to_string(),
            },
            "eth_getTransactionByHash" => match place {
                Some(_) => format!("{{\"blockNumber\":null,\"from\":\"{}\",\"hash\":\"{first}\",\"nonce\":\"0x0\",\"to\":\"{}\"}}", p.sender, p.instance),
                None => "null".to_string(),
            },
            _ => "null".to_string(),
        }
    }

    impl Stub {
        pub fn start(p: Parties) -> Stub {
            let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let url = format!("http://{}", l.local_addr().expect("addr"));
            let told: Arc<Mutex<Told>> = Arc::default();
            let (shared, p) = (told.clone(), Arc::new(p));
            std::thread::spawn(move || {
                for s in l.incoming().flatten() {
                    let (told, p) = (shared.clone(), p.clone());
                    std::thread::spawn(move || {
                        let mut s = s;
                        let Some(body) = body_of(&mut s) else { return };
                        let down = {
                            let mut t = told.lock().unwrap_or_else(|e| e.into_inner());
                            t.asked += 1;
                            t.down
                        };
                        if down {
                            return;
                        }
                        let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '\u{7d}']).next()).unwrap_or("1").trim().to_string();
                        let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{}}}", answer(&body, &told, &p));
                        let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
                    });
                }
            });
            Stub { url, told }
        }

        pub fn on<R>(&self, f: impl FnOnce(&mut Told) -> R) -> R {
            f(&mut self.told.lock().unwrap_or_else(|e| e.into_inner()))
        }

        pub fn sent(&self) -> usize {
            self.on(|t| t.raws.len())
        }

        pub fn mine(&self) {
            self.on(|t| {
                t.held = None;
                t.mined += 1;
            });
        }

        pub fn hold(&self) {
            self.on(|t| t.held = Some(t.commits.len()));
        }
    }
}
