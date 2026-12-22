
#[cfg(test)]
pub(super) use tests::FLAG;

#[cfg(test)]
mod tests {
    use super::super::bench::{alone, kinds, Bench, INSTANCE, NOW};
    use eravon_casepost::host::Host;
    use super::super::ops;
    use eravon_casepost::letter::{Line, Type};
    use eravon_casepost::post;

    pub(crate) const FLAG: &str = "ERAVON_POST_BENCH_CHILD";

    fn text_of(b: &post::Book, text: &str) -> bool {
        b.entries.iter().any(|e| e.letter.content == text)
    }

    #[test]
    fn a_letter_sent_from_this_home_reaches_the_other_party_and_theirs_reaches_this_home() {
        if !alone("house::post::bench_live::tests::a_letter_sent_from_this_home_reaches_the_other_party_and_theirs_reaches_this_home", FLAG) {
            return;
        }
        let b = Bench::new("letter");
        let here = b.here();
        let out = post::send(&here, &b.me, &b.case().kept(), "all", "交付包已上传,请查收。", None).expect("this home sends");
        let row = out.to.iter().find(|d| d.address.eq_ignore_ascii_case(&b.seller.me)).expect("the seller is a recipient");
        assert_eq!(row.state, "delivered", "{:?}", out.to);
        assert_eq!(b.pull_seller().kept, 1, "victim: a seller who never sees the buyer's letter");
        assert!(text_of(&b.seller.book(), "交付包已上传,请查收。"));
        post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "收到,今天看。", None).expect("the seller answers");
        assert!(b.pull_here().kept >= 1);
        assert!(text_of(&b.book_here(), "收到,今天看。"), "victim: a buyer whose home drops the seller's answer");
    }

    #[test]
    fn a_fetched_file_lands_on_disk_and_the_sender_reads_the_receipt() {
        if !alone("house::post::bench_live::tests::a_fetched_file_lands_on_disk_and_the_sender_reads_the_receipt", FLAG) {
            return;
        }
        let b = Bench::new("file");
        let sent = post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "合同在附件里", Some(("合同.pdf".into(), b"%PDF the contract".to_vec()))).expect("the seller sends a file");
        b.pull_here();
        let here = b.here();
        let (stored, file) = post::fetch_file(&here, &b.me, &b.case().kept(), &sent.id).expect("this home fetches the file");
        let dir = b.root.join("kept");
        std::fs::create_dir_all(&dir).expect("the folder files land in");
        let landed = ops::land(&dir.display().to_string(), &file.blob.name, &file.blob.x, &file.plain).expect("the file lands");
        assert_eq!(std::fs::read(&landed).expect("the landed file reads"), b"%PDF the contract", "victim: a buyer whose fetched contract is not the one sent");
        assert_eq!(post::fetched(&here, &b.me, &b.case().kept(), &stored, &file, &landed).expect("the receipt goes out"), "sent");
        let book = b.book_here();
        assert!(book.files.iter().any(|(id, state, path)| *id == sent.id && state == "fetched" && path.as_deref() == Some(landed.as_str())), "the book keeps where the file landed: {:?}", book.files);
        b.pull_seller();
        let to_buyer = b.seller.book().deliveries(&sent.id).into_iter().find(|d| d.address.eq_ignore_ascii_case(&b.me)).expect("the buyer's row");
        assert_eq!(to_buyer.state, "received", "victim: a seller who cannot tell the buyer has the contract in hand");
    }

    #[test]
    fn muting_a_case_is_written_into_its_book() {
        if !alone("house::post::bench_live::tests::muting_a_case_is_written_into_its_book", FLAG) {
            return;
        }
        let b = Bench::new("mute");
        assert!(!b.book_here().mute);
        ops::mute(&b.data, &b.me, &b.case(), true, NOW).expect("muting is written");
        assert!(b.book_here().mute, "victim: a person who muted a case and is still reminded after the home reopens");
        post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "静音期间的一封", None).expect("the seller sends");
        b.pull_here();
        let book = b.book_here();
        assert!(book.mute && text_of(&book, "静音期间的一封"), "a muted case still keeps its letters");
        ops::mute(&b.data, &b.me, &b.case(), false, NOW).expect("unmuting is written");
        assert!(!b.book_here().mute);
    }

    #[test]
    fn closing_receiving_here_is_what_the_other_party_reads_and_reopening_too() {
        if !alone("house::post::bench_live::tests::closing_receiving_here_is_what_the_other_party_reads_and_reopening_too", FLAG) {
            return;
        }
        let b = Bench::new("closed");
        let here = b.here();
        post::receiving(&here, &b.me, &b.case().kept(), false).expect("this home closes receiving");
        assert!(b.book_here().closed);
        b.pull_seller();
        let out = post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "关闭之后", None).expect("the seller sends");
        let to_buyer = out.to.iter().find(|d| d.address.eq_ignore_ascii_case(&b.me)).expect("the buyer's row");
        assert_eq!(to_buyer.state, "closed", "victim: a seller told a letter reached a buyer who closed receiving: {:?}", out.to);
        post::receiving(&here, &b.me, &b.case().kept(), true).expect("this home reopens");
        b.pull_seller();
        let out = post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "重新打开之后", None).expect("the seller sends again");
        let to_buyer = out.to.iter().find(|d| d.address.eq_ignore_ascii_case(&b.me)).expect("the buyer's row");
        assert_eq!(to_buyer.state, "delivered", "victim: a buyer who reopened and is still treated as closed: {:?}", out.to);
        assert!(kinds(&b.seller.book()).contains(&Type::Opened));
    }

    #[test]
    fn evidence_reaches_the_judge_line_only_once_its_manifest_is_on_chain() {
        if !alone("house::post::bench_live::tests::evidence_reaches_the_judge_line_only_once_its_manifest_is_on_chain", FLAG) {
            return;
        }
        let b = Bench::new("evidence");
        let judge = b.judge();
        judge.setup(true).expect("the judge sets up");
        let drop = b.root.join("drop");
        std::fs::create_dir_all(&drop).expect("a drop folder");
        std::fs::write(drop.join(super::super::evidence::packed_name(0, "合同.pdf")), b"%PDF the contract").expect("a file");
        std::fs::write(drop.join("transcript.html"), b"<html>messages</html>").expect("the transcript");
        let (items, origins) = eravon_dispute::evidence::items("", None, None, Some(&drop.display().to_string())).expect("the dropped files");
        let ev = eravon_dispute::evidence::sheet_for(items, origins, &b.me, INSTANCE, &format!("0x{:0>64}", "7"), 1, &format!("0x{}", "ee".repeat(20)), None).expect("a manifest");
        let held = eravon_dispute::seal::held(&ev.origins, &ev.bytes).expect("the originals read");
        let s = eravon_dispute::outbox::submit(&b.data, crate::house::seam::WRITER, NOW, &b.me, INSTANCE, 1, "0x7", &held, Some(&[b.pick()])).expect("the evidence is staged");
        eravon_dispute::outbox::counted(&b.data, crate::house::seam::WRITER, NOW, &b.me, &s.id, 2).expect("the messages are counted");
        let manifest = eravon_casepost::hexs::prefixed(&ev.manifest);
        let first = b.evidence_rows();
        assert_eq!(first.len(), 1, "the card is on the judge line as soon as it is staged: {first:?}");
        b.pull_here();
        let staged = eravon_dispute::outbox::list(&b.data, &b.me).expect("the outbox");
        assert_eq!(staged.len(), 1);
        assert_eq!(staged[0].state, eravon_dispute::outbox::WAITING, "nothing leaves before the chain holds the manifest");
        assert!(judge.pull(&b.chain.reading()).expect("the judge pulls").iter().all(|k| k.letter.kind != Type::Evidence), "victim: a judge handed evidence the chain never committed");
        b.chain.commit(&manifest, &b.me);
        b.pull_here();
        let staged = eravon_dispute::outbox::list(&b.data, &b.me).expect("the outbox");
        assert_eq!(staged[0].state, eravon_dispute::outbox::DELIVERED, "{}", staged[0].why);
        assert_eq!(b.evidence_rows(), vec![(first[0].0.clone(), eravon_dispute::outbox::DELIVERED.to_string())], "victim: a person who just submitted evidence and sees the card vanish while its own copy is on the way");
        b.pull_here();
        assert_eq!(b.evidence_rows(), vec![(first[0].0.clone(), eravon_dispute::outbox::DELIVERED.to_string())], "once its own copy is in the book it is still that one card");
        let got = judge.pull(&b.chain.reading()).expect("the judge pulls");
        let k = got.iter().find(|k| k.letter.kind == Type::Evidence).expect("victim: a judge who never gets the evidence committed on chain");
        assert!(matches!(k.letter.line, Line::Party(_)), "the evidence goes on the party's private line with the judge: {:?}", k.letter.line);
        assert_eq!(k.letter.manifest.as_deref().map(str::to_ascii_lowercase), Some(manifest.to_ascii_lowercase()));
        let age = &b.age;
        let open = |parts: &[(String, Vec<u8>)]| parts.iter().find(|(n, _)| *n == format!("{}{}", eravon_dispute::seal::MANIFEST_NAME, eravon_dispute::seal::SEALED_SUFFIX)).and_then(|(_, x)| galeed_evidence::decrypt(age, x));
        assert_eq!(judge.judged(k, &open, &|m| m.eq_ignore_ascii_case(&manifest)), Ok(()), "the judge opens the manifest sealed to them and finds it the one on chain");
        assert_eq!(staged[0].messages, 2);
    }

    #[test]
    fn a_file_name_the_evidence_list_refuses_is_renamed_and_two_alike_stay_apart() {
        use super::super::evidence::packed_name;
        assert_eq!(packed_name(0, "contract.pdf"), "contract.pdf");
        assert_eq!(packed_name(1, "合同.pdf"), "file-2.pdf", "victim: a person whose evidence with a Chinese file name is refused by the list");
        assert_eq!(packed_name(2, "说明"), "file-3");
        for n in ["file-2.pdf", "file-3", "contract.pdf"] {
            assert!(eravon_dispute::evidence::packable(n), "{n}");
        }
    }

    #[test]
    fn the_time_messages_were_set_up_is_the_first_one_and_a_later_publish_keeps_it() {
        if !alone("house::post::bench_live::tests::the_time_messages_were_set_up_is_the_first_one_and_a_later_publish_keeps_it", FLAG) {
            return;
        }
        let b = Bench::new("since");
        assert_eq!(super::super::keep::me_of(&b.data, &b.me).since, NOW);
        let later = b.here_at(NOW + 3600);
        let set = later.set().expect("set up here");
        assert!(post::publish(&later, &b.me, &set, true).iter().all(|(_, ok)| *ok));
        let mine = super::super::keep::me_of(&b.data, &b.me);
        assert_eq!(mine.since, NOW, "victim: a person reading back who sees messages set up after half a day of talk");
        assert!(mine.published.iter().any(|(_, t)| *t == NOW + 3600), "the later publish is still recorded as a publish");
    }

    #[test]
    fn a_judge_change_shows_two_rows_and_marks_the_letters_of_the_judge_who_left() {
        let old = "0x00000000000000000000000000000000000000d1".to_string();
        let new = "0x00000000000000000000000000000000000000d2".to_string();
        let marks = super::super::page::seat_marks(&[("Seated", std::slice::from_ref(&old)), ("Committed", &["0x01".to_string(), "0xbb".to_string()]), ("Seated", std::slice::from_ref(&new))]);
        assert_eq!(marks, vec![("judgeOn", old.clone()), ("evidenceIn", "0xbb".to_string()), ("judgeSwap", new.clone())], "victim: a party who never learns the judge changed");
        let case = super::super::bench::case();
        let reading = eravon_casepost::member::Reading { case: case.clone(), roles: "buyer,seller".into(), parties: vec!["0x00000000000000000000000000000000000000b1".into(), "0x00000000000000000000000000000000000000b2".into()], seats: vec![eravon_casepost::member::SeatRead { judge: new.clone(), state: eravon_casepost::member::SEATED }], current: vec![] };
        let members = reading.members().expect("members");
        let me = "0x00000000000000000000000000000000000000b1";
        let mut book = super::super::keep::fresh(me, &case, "buyer", INSTANCE);
        let mut d = eravon_casepost::letter::Draft::new(&case, &Line::Group, Type::Note);
        d.content = "原判官的话".into();
        let ev = eravon_casepost::event::Event { id: [9; 32], pubkey: [3; 32], created_at: NOW, kind: eravon_casepost::KIND_LETTER, tags: d.tags(), content: d.content.clone(), sig: [0; 64] };
        book.push(Line::Group, ev, Vec::new(), &old, false, NOW, 0);
        let judges = vec![old.clone(), new.clone()];
        let shown = super::super::rows::Shown { me, book: &book, members: Some(&members), labels: &[], live: false, pulled_at: None, outbox: &[], judges: &judges };
        let list = shown.list(&Line::Group, 0, 200, false, None);
        let from = super::super::rows::get(&super::super::rows::list(&list, "messages")[0], "from").cloned().expect("a sender");
        assert!(super::super::rows::flag(&from, "former"), "victim: a party reading old letters as if the judge who left still sat");
        assert_eq!(super::super::rows::text(&from, "seat"), "judge", "victim: a party who cannot tell the words of the judge who left from a stranger's");
    }

    #[test]
    fn letters_pushed_while_another_machine_writes_reach_the_book_once_this_one_takes_over_and_listens_again() {
        if !alone("house::post::bench_live::tests::letters_pushed_while_another_machine_writes_reach_the_book_once_this_one_takes_over_and_listens_again", FLAG) {
            return;
        }
        let b = Bench::new("takeover");
        let c = super::super::ops::CaseRef { case: super::super::bench::case(), title: INSTANCE.into(), seat: eravon_store::vault::Seat::Buyer };
        let kept = |text: &str| ops::book_of(&b.data, &b.me, &c).is_ok_and(|bk| text_of(&bk, text));
        let heard_within = |text: &str, secs: u64| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
            while std::time::Instant::now() < until {
                if kept(text) {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            kept(text)
        };
        let facts = super::super::facts::CaseFacts { chain: 1, venue: INSTANCE.to_string(), case_id: super::super::bench::case().case_id.clone(), roles: "buyer,seller".into(), parties: b.chain.parties.borrow().clone(), seats: vec![(b.chain.judge.clone(), 0)], accepted: 0, current: Vec::new(), phase: 2, events: Vec::new(), block: 1, read: u64::MAX, ev_read: u64::MAX };
        super::super::facts::keep_case(&b.data, &b.me, &facts).expect("the facts are kept");
        let mut first = super::super::listen::Listener::start(b.session.fork().expect("a fork"), b.data.clone(), std::sync::Arc::new(|| NOW)).expect("the listener starts");
        post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "接手之前已在线上", None).expect("the other party sends");
        assert!(heard_within("接手之前已在线上", 10), "the open line hears a letter while this machine writes");
        let home = eravon_store::writer::Home::of(&b.data);
        let mark = eravon_store::lock::mark_path(&home);
        std::fs::create_dir_all(mark.parent().expect("the mark's folder")).expect("the mark's folder");
        eravon_store::writer::let_go(&b.data);
        std::fs::write(&mark, b"another-machine\n").expect("another machine's mark");
        assert_eq!(eravon_store::writer::take(&b.data).expect("the home is taken again"), eravon_store::lock::Mode::OtherMachine);
        post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "只读期间推来的一句", None).expect("the other party sends while this machine only reads");
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert_eq!(eravon_store::writer::take_over(&b.data).expect("this machine takes over"), eravon_store::lock::Mode::Writer);
        assert!(!heard_within("只读期间推来的一句", 3), "the line that heard the letter while reading only could not keep it and does not hear it again");
        first.stop();
        let mut again = super::super::listen::Listener::start(b.session.fork().expect("a fork"), b.data.clone(), std::sync::Arc::new(|| NOW)).expect("the listener starts again");
        let heard = heard_within("只读期间推来的一句", 10);
        again.stop();
        assert!(heard, "victim: one who takes over writing on a new machine and does not see the letters that came while it only read until the next unlock");
    }

    #[test]
    fn a_transcript_names_each_member_by_the_seat_word_of_its_language() {
        let case = super::super::bench::case();
        let judge = "0x00000000000000000000000000000000000000d2";
        let reading = eravon_casepost::member::Reading { case, roles: "buyer,seller".into(), parties: vec!["0x00000000000000000000000000000000000000b1".into(), "0x00000000000000000000000000000000000000b2".into()], seats: vec![eravon_casepost::member::SeatRead { judge: judge.into(), state: eravon_casepost::member::SEATED }], current: vec![] };
        let members = reading.members().expect("members");
        let roles = |lang| super::super::evidence::people_of(&members, lang).into_iter().map(|p| p.role).collect::<Vec<_>>();
        assert_eq!(roles(crate::house::i18n::Lang::Zh), vec!["买家", "卖家", "判官"], "victim: a judge handed a Chinese transcript whose speakers are named buyer, seller and judge in English");
        assert_eq!(roles(crate::house::i18n::Lang::En), vec!["Buyer", "Seller", "Judge"]);
    }

    #[test]
    fn a_company_seat_is_answered_as_company_on_its_case() {
        let case = super::super::bench::case();
        let me = "0x00000000000000000000000000000000000000b1";
        let book = super::super::keep::fresh(me, &case, "seller", INSTANCE);
        let company = "0x00000000000000000000000000000000000000c0";
        let judge = "0x00000000000000000000000000000000000000d2";
        let reading = eravon_casepost::member::Reading { case: case.clone(), roles: "buyer,seller".into(), parties: vec!["0x00000000000000000000000000000000000000b2".into(), company.into()], seats: vec![eravon_casepost::member::SeatRead { judge: judge.into(), state: eravon_casepost::member::SEATED }], current: vec![] };
        let members = reading.members().expect("members");
        let shown = super::super::rows::Shown { me, book: &book, members: Some(&members), labels: &[], live: false, pulled_at: None, outbox: &[], judges: &[] };
        let out = shown.lines(&[Line::Group], &[], true, true, true);
        assert!(super::super::rows::flag(&out, "company"), "victim: a company seat offered a messaging key it does not have");
        let rows = super::super::rows::list(&out, "members");
        let mine = rows.iter().find(|m| super::super::rows::flag(m, "me")).cloned().expect("this seat");
        assert_eq!(super::super::rows::text(&mine, "state"), "company");
        let seats: Vec<String> = rows.iter().filter(|m| !super::super::rows::flag(m, "me")).map(|m| super::super::rows::text(m, "seat")).collect();
        assert_eq!(seats, vec!["buyer".to_string(), "judge".to_string()], "victim: a company seller shown its own company address as a seller not set up");
    }

    #[test]
    fn a_resend_reaches_only_the_recipient_tapped() {
        if !alone("house::post::bench_live::tests::a_resend_reaches_only_the_recipient_tapped", FLAG) {
            return;
        }
        let b = Bench::new("resend");
        let judge = b.judge();
        let jkey = judge.setup(true).expect("the judge sets up").member("key").and_then(|v| v.str()).expect("the judge's messaging key").to_string();
        b.refusing(&[jkey.clone(), b.seller_key()]);
        let here = b.here();
        let sent = post::send(&here, &b.me, &b.case().kept(), "all", "请两位查看", None);
        let id = match sent {
            Ok(o) => o.id,
            Err(_) => b.book_here().entries.iter().find(|e| e.mine).map(|e| e.letter.id_hex()).expect("the letter is kept even when no inbox took it"),
        };
        let rows = b.book_here().deliveries(&id);
        assert!(rows.iter().all(|r| r.state == "failed"), "both inboxes refused: {rows:?}");
        b.refusing(&[]);
        let judge_at = b.chain.judge.clone();
        let out = post::resend(&here, &b.me, &b.case().kept(), &id, Some(&judge_at), &eravon_casepost::host::InTurn).expect("the resend to the judge").out();
        let state = |who: &str| out.to.iter().find(|d| d.address.eq_ignore_ascii_case(who)).map(|d| d.state.clone()).unwrap_or_default();
        assert_eq!(state(&judge_at), "delivered");
        assert_eq!(state(&b.seller.me), "failed", "victim: a seller sent a copy nobody asked to resend to");
        assert!(judge.pull(&b.chain.reading()).expect("the judge pulls").iter().any(|k| k.letter.event.id_hex() == id));
        assert_eq!(b.pull_seller().kept, 0, "the seller's inbox got nothing from a resend tapped on the judge");
        let out = post::resend(&here, &b.me, &b.case().kept(), &id, Some(&b.seller.me), &eravon_casepost::host::InTurn).expect("the resend to the seller").out();
        assert_eq!(out.to.iter().filter(|d| d.state == "delivered").count(), 2);
        assert_eq!(b.pull_seller().kept, 1);
    }

    #[test]
    fn a_resend_that_reaches_none_of_those_it_was_aimed_at_is_refused_as_a_send_is() {
        if !alone("house::post::bench_live::tests::a_resend_that_reaches_none_of_those_it_was_aimed_at_is_refused_as_a_send_is", FLAG) {
            return;
        }
        let b = Bench::new("resend-refused");
        let judge = b.judge();
        let jkey = judge.setup(true).expect("the judge sets up").member("key").and_then(|v| v.str()).expect("the judge's messaging key").to_string();
        let judge_at = b.chain.judge.clone();
        let facts = super::super::facts::CaseFacts { chain: 1, venue: INSTANCE.to_string(), case_id: super::super::bench::case().case_id.clone(), roles: "buyer,seller".into(), parties: b.chain.parties.borrow().clone(), seats: vec![(judge_at.clone(), 0)], accepted: 0, current: Vec::new(), phase: 2, events: Vec::new(), block: 1, read: u64::MAX, ev_read: u64::MAX };
        super::super::facts::keep_case(&b.data, &b.me, &facts).expect("the facts are kept");
        let in_office = |k: &str| super::super::facts::keep_key(&b.data, &b.me, &super::super::facts::SeatKey { chain: 1, current: k.to_string(), block: 1, read: u64::MAX }).expect("the key in office is kept");
        in_office(&b.me);
        let x = ops::Sending { s: &b.session, data: &b.data, me: &b.me, now: NOW, inline: false };
        let c = ops::CaseRef { case: super::super::bench::case(), title: INSTANCE.into(), seat: eravon_store::vault::Seat::Buyer };
        let code = |r: Result<ops::Out, String>| r.err().map(|e| e.split_once(':').map_or(e.clone(), |(n, _)| n.to_string()));
        let resent = |only: Option<&str>| ops::resend(&x, &c, &id_of(&b), only).map(|s| s.out());
        b.refusing(&[jkey.clone(), b.seller_key()]);
        assert_eq!(code(ops::send(&x, &c, "all", "请两位查看", None)), Some(ops::E_UNSENT.to_string()), "no station took it");
        assert_eq!(code(resent(None)), Some(ops::E_UNSENT.to_string()), "victim: one told a resend went out that no station took");
        b.refusing(&[jkey.clone()]);
        let o = resent(None).expect("the seller's station takes it");
        assert!(o.to.iter().any(|d| d.address.eq_ignore_ascii_case(&b.seller.me) && d.done()), "{:?}", o.to);
        assert_eq!(code(resent(None)), Some(ops::E_UNSENT.to_string()), "victim: one told a resend went out while the only one it was aimed at got nothing, because another got the message before");
        assert_eq!(code(resent(Some(&judge_at))), Some(ops::E_UNSENT.to_string()), "a resend named on the judge looks at the judge's row");
        in_office("0x00000000000000000000000000000000000000ee");
        assert_eq!(code(resent(None)), Some(ops::E_NOT_CURRENT.to_string()), "victim: one told a resend went out under a key handed over, which sends nothing");
        in_office(&b.me);
        b.refusing(&[]);
        let o = resent(Some(&judge_at)).expect("the resend to the judge goes out");
        assert!(o.to.iter().any(|d| d.address.eq_ignore_ascii_case(&judge_at) && d.done()), "{:?}", o.to);
    }

    fn id_of(b: &Bench) -> String {
        b.book_here().entries.iter().find(|e| e.mine).map(|e| e.letter.id_hex()).expect("the letter is kept")
    }

    #[test]
    fn a_key_added_while_unlocked_is_heard_on_the_open_line_without_a_restart() {
        if !alone("house::post::bench_live::tests::a_key_added_while_unlocked_is_heard_on_the_open_line_without_a_restart", FLAG) {
            return;
        }
        let b = Bench::new("keys");
        let mut listener = super::super::listen::Listener::start(b.session.fork().expect("a fork"), b.data.clone(), std::sync::Arc::new(|| NOW)).expect("the listener starts");
        let added = {
            use eravon_vault::{identity, register, roles::Role};
            let s = eravon_vault::key::Secret::take([0x53; 32]).expect("a second key");
            let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the second key is listed");
            let old = row.home(Role::Grantee).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&b.data)))).expect("the register follows");
            let a = row.address(Role::Grantee).expect("a seated key").hex().to_ascii_lowercase();
            eravon_vault::store::open_write(&b.data, crate::house::seam::WRITER, NOW).expect("the store opens").init_identity(&a, NOW).expect("the second key is in the store");
            a
        };
        let here = b.here();
        assert!(post::publish(&here, &added, &here.set().expect("set up here"), true).iter().all(|(_, ok)| *ok), "the new key publishes its binding");
        *b.chain.parties.borrow_mut() = vec![added.clone(), super::super::bench::address(&super::super::bench::SELLER)];
        let facts = super::super::facts::CaseFacts { chain: 1, venue: INSTANCE.to_string(), case_id: super::super::bench::case().case_id.clone(), roles: "buyer,seller".into(), parties: b.chain.parties.borrow().clone(), seats: vec![(b.chain.judge.clone(), 0)], accepted: 0, current: Vec::new(), phase: 2, events: Vec::new(), block: 1, read: u64::MAX, ev_read: u64::MAX };
        super::super::facts::keep_case(&b.data, &added, &facts).expect("the facts are kept");
        std::thread::sleep(super::super::listen::KEYS_EVERY + std::time::Duration::from_millis(500));
        post::send(&b.seller, &b.seller.me, &b.seller.case(), "all", "给新钥的一句", None).expect("the other party sends");
        let c = super::super::ops::CaseRef { case: super::super::bench::case(), title: INSTANCE.into(), seat: eravon_store::vault::Seat::Buyer };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut heard = false;
        while std::time::Instant::now() < until && !heard {
            heard = ops::book_of(&b.data, &added, &c).is_ok_and(|bk| text_of(&bk, "给新钥的一句"));
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        listener.stop();
        assert!(heard, "victim: one who adds an identity while unlocked and never hears letters to it until the next unlock");
    }

    #[test]
    fn a_key_that_never_published_its_binding_publishes_it_with_its_first_letter_and_is_read() {
        if !alone("house::post::bench_live::tests::a_key_that_never_published_its_binding_publishes_it_with_its_first_letter_and_is_read", FLAG) {
            return;
        }
        let b = Bench::new("unpublished");
        let added = {
            use eravon_vault::{identity, register, roles::Role};
            let s = eravon_vault::key::Secret::take([0x54; 32]).expect("a key in office after a rotation");
            let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the key is listed");
            let old = row.home(Role::Grantee).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&b.data)))).expect("the register follows");
            let a = row.address(Role::Grantee).expect("a seated key").hex().to_ascii_lowercase();
            eravon_vault::store::open_write(&b.data, crate::house::seam::WRITER, NOW).expect("the store opens").init_identity(&a, NOW).expect("the key is in the store");
            a
        };
        eravon_vault::accounts::switch(&b.data, eravon_store::vault::Seat::Buyer, &added).expect("the key is this seat's key in office");
        *b.chain.parties.borrow_mut() = vec![added.clone(), super::super::bench::address(&super::super::bench::SELLER)];
        let facts = super::super::facts::CaseFacts { chain: 1, venue: INSTANCE.to_string(), case_id: super::super::bench::case().case_id.clone(), roles: "buyer,seller".into(), parties: b.chain.parties.borrow().clone(), seats: vec![(b.chain.judge.clone(), 0)], accepted: 0, current: Vec::new(), phase: 2, events: Vec::new(), block: 1, read: u64::MAX, ev_read: u64::MAX };
        super::super::facts::keep_case(&b.data, &added, &facts).expect("the facts are kept");
        super::super::facts::keep_key(&b.data, &added, &super::super::facts::SeatKey { chain: 1, current: added.clone(), block: 1, read: u64::MAX }).expect("the key in office is kept");
        let x = ops::Sending { s: &b.session, data: &b.data, me: &added, now: NOW, inline: false };
        let c = ops::CaseRef { case: super::super::bench::case(), title: INSTANCE.into(), seat: eravon_store::vault::Seat::Buyer };
        let out = ops::send(&x, &c, "all", "换钥之后的头一句", None).expect("the key in office sends");
        let row = out.to.iter().find(|d| d.address.eq_ignore_ascii_case(&b.seller.me)).expect("the seller is a recipient");
        assert_eq!(row.state, "delivered", "{:?}", out.to);
        assert_eq!(b.pull_seller().kept, 1, "victim: a seller told nothing of a letter the buyer's key in office sent before that key published its binding");
        assert!(text_of(&b.seller.book(), "换钥之后的头一句"));
    }
}
