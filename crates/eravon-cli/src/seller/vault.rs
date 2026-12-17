use super::*;

pub(super) fn vault_init(c: &Ctx, f: &Flags) -> R<Out> {
    let passcode = f.opt("--passcode").ok_or_else(|| Fault::Arg("要 --passcode".into()))?;
    let (phrase, out) = crate::home::words_asked(f)?;
    let label = f.opt("--label").unwrap_or_else(|| "主钥".to_string());
    let landed = crate::home::landing_on(c, f, None, f.opt_int("--chain")?)?;
    let s = c.write()?;
    if h2::vault::exists(&c.data) {
        return Err(Fault::Exists(format!("{} 里已经有一本密钥库了", c.data)));
    }
    let mut born = h2::vault::create(
        &passcode,
        c.seat,
        &label,
        phrase.as_deref(),
        c.now,
    )
    .map_err(home::down)?;
    if let Some(at) = out.as_deref() {
        crate::home::words_out(at, &born.phrase)?;
    }
    let g = eravon_store::settings::Global { seller_ready: true, last_writer: c.writer.clone(), ..Default::default() };
    let aside = born.write(&c.data).map_err(home::down)?;
    c.open_now(&passcode)?;
    h2::accounts::switch(&c.data, c.seat, &born.address).map_err(home::down)?;
    s.init(&g)?;
    s.init_identity(&born.address, c.now)?;
    h2::firstseat::mark(&c.data, &born.address).map_err(home::down)?;
    h2::store::change_home(&c.data, &born.address, |h| h2::store::found_on(h, landed.ground, landed.testing))?;
    let (params, ms) = born.sealed_at;
    Ok(ok(vec![
        ("address", Out::S(born.address.clone())),
        ("identities", Out::N(h2::vault::count(&c.data).map_err(home::down)? as u64)),
        ("kdfLogN", Out::N(u64::from(params.log_n))),
        ("kdfMs", Out::N(ms)),
        ("seat", Out::S(c.seat.word().to_string())),
    ].into_iter().chain(aside.map(|e| ("trouble", Out::A(vec![Out::S(format!("{}:{}", e.name(), e.detail()))]))))
    .collect()))
}

pub(super) fn vault_import(c: &Ctx, f: &Flags) -> R<Out> {
    if f.one("--key").is_some() {
        return Err(home::down(h2::add::outside_key()));
    }
    let given = f.opt("--label");
    let label = given.clone().unwrap_or_else(|| "既有钥".to_string());
    let s = c.write()?;
    let session = c.session(f.one("--passcode"))?;
    let was = h2::accounts::active(&c.data, c.seat).ok().flatten();
    let landing = home::landing(c, f, was.as_deref())?;
    let address = h2::add::made(&session, c.seat, &label, given.is_some()).map_err(home::down)?;
    let mut after = home::After::default();
    let born = after.land(&s, &c.data, &address, landing, c.now);
    let identities = after.note(h2::vault::read(&c.data).map_err(home::down)).map_or(0, |v| v.identities.len() as u64);
    let mut out = vec![
        ("address", Out::S(address)),
        ("identities", Out::N(identities)),
        ("kind", Out::S("existing".into())),
    ];
    out.extend(born);
    out.extend(after.rows());
    Ok(ok(out))
}

pub(super) fn vault_unlock(c: &Ctx, f: &Flags) -> R<Out> {
    let session = c.session(f.one("--passcode"))?;
    let v = session.vault().map_err(home::down)?;
    let mut opened = Vec::new();
    for i in &v.identities {
        if session.key_for(&i.address).is_ok() {
            opened.push(i.address.clone());
        }
    }
    let door = if session.is_open() { h2::seam::GATE_OPEN } else { h2::seam::GATE_LOCKED };
    Ok(ok(vec![
        ("door", Out::S(door.into())),
        ("open", Out::B(session.is_open())),
        ("opened", strs(&opened)),
        ("wrongCount", Out::N(u64::from(h2::vault::wrong_count(&c.data).map_err(home::down)?))),
    ]))
}

pub(super) fn vault_lock(c: &Ctx, _f: &Flags) -> R<Out> {
    let mut session = c.session_mut()?;
    session.lock();
    let (door, wrong) = h2::vault::gate(&c.data).map_err(home::down)?;
    Ok(ok(vec![
        ("door", Out::S(door.to_string())),
        ("open", Out::B(session.is_open())),
        ("wrongCount", Out::N(u64::from(wrong))),
    ]))
}

pub(super) fn vault_derive(c: &Ctx, f: &Flags) -> R<Out> {
    let role = f.opt("--role").ok_or_else(|| Fault::Arg("要 --role".into()))?;
    let session = c.session(f.one("--passcode"))?;
    let who = c.who(f.one("--address"))?;
    let (path, address) = h2::add::derive_role(&session, &who, &role, 0).map_err(home::down)?;
    Ok(ok(vec![("address", Out::S(address)), ("path", Out::S(path)), ("role", Out::S(role))]))
}

pub(super) fn vault_passcode(c: &Ctx, f: &Flags) -> R<Out> {
    let old = f.opt("--passcode").ok_or_else(|| Fault::Arg("要 --passcode".into()))?;
    let new = f.opt("--new-passcode").ok_or_else(|| Fault::Arg("要 --new-passcode".into()))?;
    let again = f.opt("--again").ok_or_else(|| Fault::Arg("要 --again".into()))?;
    let _s = c.write()?;
    h2::vault::passcode(&c.data, &old, &new, &again).map_err(home::down)?;
    Ok(ok(vec![("changed", Out::B(true)), ("wrongCount", Out::N(0))]))
}

pub(super) fn vault_recover(c: &Ctx, f: &Flags) -> R<Out> {
    let phrase = f.opt("--phrase").ok_or_else(|| Fault::Arg("要 --phrase(十二个词)".into()))?;
    let new = f.opt("--new-passcode").ok_or_else(|| Fault::Arg("要 --new-passcode".into()))?;
    let again = f.opt("--again").ok_or_else(|| Fault::Arg("要 --again".into()))?;
    let _s = c.write()?;
    h2::vault::recover(&c.data, &phrase, &new, &again).map_err(home::down)?;
    Ok(ok(vec![("recovered", Out::B(true)), ("wrongCount", Out::N(0))]))
}

pub(super) fn vault_list(c: &Ctx, _f: &Flags) -> R<Out> {
    let n = h2::vault::count(&c.data).map_err(home::down)?;
    let v = match h2::vault::read(&c.data) {
        Ok(v) => v,
        Err(h2::vfault::Fault::Locked) => {
            let wrong = h2::vault::wrong_count(&c.data).map_err(home::down)?;
            return Ok(ok(vec![("count", Out::N(n as u64)), ("locked", Out::B(true)), ("wrongCount", Out::N(u64::from(wrong)))]));
        }
        Err(e) => return Err(home::down(e)),
    };
    Ok(ok(vec![
        ("count", Out::N(v.identities.len() as u64)),
        (
            "identities",
            Out::A(
                v.identities
                    .iter()
                    .map(|i| {
                        Out::O(vec![
                            ("address", Out::S(i.address.clone())),
                            ("createdAt", Out::S(i.created.clone())),
                            ("kind", Out::S(i.kind.word().to_string())),
                            ("label", Out::S(i.label.clone())),
                            ("primary", Out::B(i.primary)),
                            ("seat", Out::S(i.seat.word().to_string())),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("locked", Out::B(false)),
        ("wrongCount", Out::N(u64::from(h2::vault::wrong_count(&c.data).map_err(home::down)?))),
    ]))
}
