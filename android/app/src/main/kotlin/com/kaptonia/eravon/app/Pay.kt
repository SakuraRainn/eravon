package com.kaptonia.eravon.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

@Composable
fun PayPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = payShown(ui)
    val o = s.obj("opened")
    val inner = s.obj("inner")
    when {
        inner != null && o != null -> PayInner(host, act, inner)
        o != null && resultShown(ui) -> PayResult(host, act, o)
        o != null && companyShown(ui) -> CompanyResult(host, act, o)
        o != null && ui.payPage == "terms" -> TermsPage(o)
        o != null && ui.payPage == "addr" -> AddrPage(host, o)
        payOpenShown(ui) && o != null -> PayOpen(host, act, o)
        else -> LinkPage(host, act, s)
    }
    if (ui.payConfirm && o != null) ConfirmSheet(host, o)
    ui.addChain?.let { AddChainDialog(host, it) }
}

@Composable
private fun LinkPage(host: Host, act: MainActivity, s: JSONObject) {
    val ui = host.ui
    FaceOwns(ui, "paylink")
    val tab = s.optString("tab", "pay")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp)) {
            listOf("pay" to "PlTabPay", "import" to "SetImport").forEachIndexed { i, (v, k) ->
                SegmentedButton(selected = tab == v, onClick = { host.step("pl-tab", "v" to v) }, shape = SegmentedButtonDefaults.itemShape(i, 2)) { Text(w(k)) }
            }
        }
        if (tab == "import") {
            ImportTab(host, act, s.obj("import") ?: JSONObject())
            return@Column
        }
        var link by remember(s.optString("link")) { mutableStateOf(s.optString("link")) }
        val opening = s.optBoolean("opening")
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
            OutlinedTextField(value = link, onValueChange = { Touch.hit(); link = it }, label = { Text(w("PlPasteLabel")) }, placeholder = { Text("eravon://open?e=…") }, minLines = 2, maxLines = 4, textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace), modifier = Modifier.fillMaxWidth())
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                FilledTonalButton(onClick = { startScan(host, act) }) {
                    Icon(Sym.qrCodeScanner, contentDescription = null, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(w("PhoneScan"))
                }
                FilledTonalButton(onClick = { act.pasted()?.let { link = it } }) {
                    Icon(Sym.contentPaste, contentDescription = null, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(8.dp))
                    Text(w("OrdersPaste"))
                }
                BusyButton(opening, { host.openLink(link.trim()) }, enabled = link.isNotBlank()) { Text(w("PlOpen")) }
            }
        }
        if (opening) Loading()
        s.obj("failed")?.takeIf { !opening }?.let { f ->
            Gap(16)
            Box2(f.obj("box"))
            if (!f.isNull("addChain")) {
                Gap(8)
                Item(f.optString("addLabel"), sub = Words.fill("ChainNumbered", "${f.optLong("addChain")}"), lead = Sym.addLink, onClick = { ui.addChain = f.optLong("addChain") }, trailing = { Chev() })
            }
        }
        Trouble(ui.troubleOn("paylink"))
        Gap(24)
    }
}

@Composable
private fun ImportTab(host: Host, act: MainActivity, i: JSONObject) {
    Item(i.obj("file")?.optString("name") ?: w("PickFile"), sub = i.obj("file")?.optString("size") ?: "", lead = Sym.folderOpen, onClick = { act.pick { p -> if (p != null) host.step("pl-file", "path" to p.file.path, face = "paylink") } })
    i.obj("said")?.let { Gap(8); SaidNote(it) }
    Box(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        BusyButton(host.ui.flying("paylink-import"), { host.step("pl-import", face = "paylink") }, enabled = !i.isNull("file") && !i.optBoolean("done"), modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("SetImport"), fontSize = 16.sp) }
    }
    Trouble(host.ui.troubleOn("paylink"))
}

@Composable
private fun PayOpen(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    FaceOwns(ui, "paylink")
    val key = o.obj("payKey") ?: JSONObject()
    val paying = ui.flying("paylink-pay") || ui.flying("paylink-company")
    Pull(ui.reading("paylink") || ui.reading("sync"), { host.step("refresh") }) {
        Column(Modifier.fillMaxSize()) {
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                if (o.optBoolean("backRefused")) Note(w("PlBackRefused"), Sym.warning)
                o.text("followed")?.let { Note(it, Sym.info) }
                o.text("oldHeld")?.let { Note(it, Sym.warning) }
                if (o.optBoolean("countBad")) Note(w("PlCountBad"), Sym.warning)
                Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 20.dp)) {
                    Text(o.optString("title"), fontSize = 22.sp, lineHeight = 28.sp)
                    Box(Modifier.padding(top = 10.dp)) { BigAmount(o.obj("amount")?.optString("shown") ?: "", 36) }
                }
                o.obj("again")?.let { g ->
                    Banner("", tone = "info", head = g.optString("head"))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                        OutlinedButton(onClick = { host.step("pl-fresh") }, enabled = !paying) { Text(w("PlAgainFresh")) }
                        Button(onClick = { ui.payConfirm = true; host.step("pl-pay", face = "paylink") }, enabled = !paying && g.optBoolean("enabled")) { Text(w("PlAgainPay")) }
                    }
                }
                o.obj("heldUnread")?.let { h ->
                    Banner(h.optString("detail"), tone = "warn", head = h.optString("head"))
                    Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                        OutlinedButton(onClick = { host.step("pl-fresh") }, enabled = !paying) { Text(w("PlAgainFresh")) }
                    }
                }
                Verify(o)
                Head(w("GoodsBasics"))
                Kv(w("PlTitle"), o.optString("title"))
                Kv(w("OrdersAmount"), o.optString("amountFull"))
                Quantity(host, o, paying)
                Kv(w("GoodsT1"), o.optString("t1"))
                Kv(w("GoodsT2"), o.optString("t2"))
                Kv(w("PlSource"), o.optString("sourceShort"), mono = true)
                Kv(w("PlStepBalance"), o.text("balance") ?: w("SetNotRead"), quiet = o.isNull("balance"))
                Kv(w("IdSeatAuthor"), o.optString("sellerShort"), mono = true, copy = o.optString("seller"), act = act)
                Kv(w("PlHistory"), "", chevron = true, onClick = { host.step("pl-history", "a" to o.optString("seller")) })
                o.text("gap")?.let { Note(it, Sym.warning) }
                o.obj("described")?.let { d ->
                    Head(w("GoodsDescribed"))
                    Item(w("PlSegGoods"), tv = d.optString("goods"), onClick = { host.step("pd-doc", "k" to "goods") }, trailing = { Chev() })
                    Item(w("GoodsDeliveryNote"), tv = d.optString("delivery"), onClick = { host.step("pd-doc", "k" to "delivery") }, trailing = { Chev() })
                    d.text("page")?.let { page -> Item(w("GoodsPage"), sub = page, trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) }, onClick = { host.step("url-open", "k" to "goods-page") }) }
                }
                Head(w("GoodsLadder"))
                val rungs = o.arr("rungs")
                for (i in 0 until rungs.length()) {
                    val p = rungs.optJSONArray(i) ?: continue
                    val v = p.optString(1)
                    Kv(p.optString(0), if (v.contains(" · ")) v.substringBeforeLast(" · ") + "\n" + v.substringAfterLast(" · ") else v)
                }
                o.obj("terms")?.let { t ->
                    Head(w("PlStepTerms"))
                    if (t.optString("human").isNotBlank()) Prose(t.optString("human"))
                    Item(w("PlTerms"), onClick = { ui.payPage = "terms" }, trailing = { Chev() })
                }
                Head(w("PlCands"))
                for (c in o.arr("cands").objects()) CandRow(host, c)
                Head(w("PlHistory"))
                for (h in o.arr("histories").objects()) Item(h.optString("label"), onClick = { host.step("pl-history", "a" to h.optString("address")) }, trailing = { Chev() })
                o.obj("covenant")?.let { cv ->
                    Head(w("CandsGuildLaw"))
                    KvList(cv.optJSONArray("rows"))
                    cv.text("text")?.let { Prose(it) }
                    cv.text("unread")?.let { Note(it, Sym.warning, bad = true) }
                    if (cv.optBoolean("loading")) Loading()
                }
                val lapses = o.arr("lapses").objects()
                if (lapses.isNotEmpty()) {
                    Head(w("CandsQLapse"))
                    for (l in lapses) {
                        if (l.has("err")) Item(l.optString("title"), sub = l.optString("err"), wrap = true)
                        else Item(l.optString("title"), sub = l.optString("sub"), tv = l.optString("word"), onClick = { host.step("lapse-open", "a" to l.optString("key")) })
                    }
                }
                val p = o.obj("payout") ?: JSONObject()
                val mine = p.optString("accepted").isEmpty() || p.optString("accepted").equals(o.optString("source"), ignoreCase = true)
                Head(w("PlPayout"))
                Item(if (mine) w("WlCurrent") else w("PhoneOtherAddress"), sub = short(p.optString("accepted").ifEmpty { o.optString("source") }), onClick = { ui.payOther = !mine; ui.payPage = "addr" }, trailing = { Chev() }, subTint = null)
                p.text("why")?.let { Note(it, Sym.error, bad = true) }
                o.text("write")?.let { Note(it, Sym.warning) }
                Batch(host, act, o)
                if (o.obj("batch") == null) Paid(host, o)
                Gap(16)
            }
            Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainer)) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().heightIn(min = 80.dp).padding(horizontal = 16.dp, vertical = 12.dp)) {
                    Column(Modifier.weight(1f)) {
                        Text(key.optString("why").ifEmpty { o.optString("title") }, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                        Text(if (o.optLong("count", 1) != 1L) o.optString("total") else o.optString("amountFull"), fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.Medium)
                    }
                    Spacer(Modifier.width(16.dp))
                    BusyButton(paying, { ui.payConfirm = true }, enabled = key.optBoolean("enabled"), modifier = Modifier.height(56.dp)) { Text(if (o.optBoolean("company")) w("OrdersCompanyExportKey") else key.optString("word"), fontSize = 16.sp) }
                }
            }
        }
    }
}

@Composable
private fun Verify(o: JSONObject) {
    var open by remember { mutableStateOf(false) }
    val state = o.optString("stepsState")
    val pass = state == "pass"
    val due = state == "due"
    val steps = o.arr("steps").objects()
    val c = MaterialTheme.colorScheme
    Item(o.optString("stepsSummary"), lead = if (pass) Sym.verifiedUser else if (due) Sym.schedule else Sym.gppBad, onClick = { open = !open }, trailing = { Icon(if (open) Sym.expandLess else Sym.expandMore, contentDescription = null, tint = c.onSurfaceVariant) })
    if (open) for (st in steps) {
        val ok = st.optBoolean("pass")
        val wait = st.optBoolean("due")
        Item(st.optString("title"), sub = st.optString("why"), lead = if (ok) Sym.check else if (wait) Sym.schedule else Sym.close, wrap = true, trailing = { Tag(st.optString("word"), if (ok) "ok" else if (wait) "" else "bad") })
    }
}

@Composable
private fun CandRow(host: Host, c: JSONObject) {
    val ui = host.ui
    val on = c.optBoolean("on")
    val choosable = c.optBoolean("choosable")
    val cs = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxWidth()
            .background(if (on) cs.primary.copy(alpha = 0.08f) else androidx.compose.ui.graphics.Color.Transparent)
            .clickable(enabled = choosable && !on) { host.step("pl-pick", "n" to "${c.optLong("n")}") }
            .padding(start = 16.dp, end = 24.dp, top = 16.dp, bottom = 16.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            RadioButton(selected = on, onClick = null, enabled = choosable, modifier = Modifier.size(24.dp))
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f)) {
                Text(c.optString("who"), fontSize = 16.sp, lineHeight = 24.sp, color = if (choosable) cs.onSurface else cs.onSurface.copy(alpha = 0.5f))
                if (c.optBoolean("pricedAtOpen")) TagLine(listOf(w("CasePricedAtOpen") to "grey"), Modifier.padding(top = 2.dp))
                Row(Modifier.fillMaxWidth().padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (cell in 0 until c.arr("cells").length()) {
                        val pr = c.arr("cells").optJSONArray(cell)
                        Column(Modifier.weight(1f)) {
                            Text(pr.optString(0), fontSize = 12.sp, lineHeight = 16.sp, color = cs.onSurfaceVariant)
                            Text(pr.optString(1), fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.padding(top = 2.dp))
                        }
                    }
                }
                c.text("note")?.takeIf { it.isNotEmpty() }?.let {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 10.dp)) {
                        Icon(if (c.arr("addChains").length() > 0) Sym.help else Sym.block, contentDescription = null, tint = cs.onSurfaceVariant, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = cs.onSurfaceVariant)
                    }
                }
            }
        }
    }
    for (a in c.arr("addChains").objects()) {
        Row(Modifier.padding(start = 40.dp)) {
            Item(a.optString("label"), lead = Sym.addLink, onClick = { ui.addChain = a.optLong("chain") }, trailing = { Chev() })
        }
    }
}

@Composable
private fun Quantity(host: Host, o: JSONObject, paying: Boolean) {
    val max = o.optLong("countMax", 1)
    if (max <= 1) {
        Kv(w("PlQuantity"), w("ErrEPAYCOUNTSTAGED"))
        return
    }
    val n = o.optLong("count", 1)
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp)) {
        Text(w("PlQuantity"), fontSize = 16.sp, modifier = Modifier.weight(1f))
        IconButton(onClick = { host.step("pl-count", "v" to (n - 1).toString()) }, enabled = !paying && n > 1) { Text("−", fontSize = 20.sp) }
        Text(n.toString(), fontSize = 16.sp, fontFamily = FontFamily.Monospace)
        IconButton(onClick = { host.step("pl-count", "v" to (n + 1).toString()) }, enabled = !paying && n < max) { Text("+", fontSize = 20.sp) }
    }
}

@Composable
private fun Batch(host: Host, act: MainActivity, o: JSONObject) {
    val b = o.obj("batch") ?: return
    val ui = host.ui
    val n = b.optLong("n")
    Gap(16)
    b.obj("short")?.let { s ->
        Item(w(if (s.optBoolean("fee")) "PlShortFee" else "PlShortBalance"), lead = Sym.warning, wrap = true)
        Item(Words.fill(if (s.optBoolean("fee")) "PlShortFeeN" else "PlShortBalanceN", n.toString(), s.optString("need"), s.optString("gap")), wrap = true)
        Item(Words.fill("PlCoversN", s.optLong("covers").toString()), wrap = true)
        return
    }
    if (ui.flying("paylink-pay")) {
        Item(Words.fill("PlOrderKN", b.optLong("order").toString(), n.toString()), lead = Sym.hourglassTop, wrap = true)
        if (b.optBoolean("stopping")) Item(w("PlStopping"), wrap = true)
        else Item(w("PlStop"), lead = Sym.close, onClick = { host.step("pl-stop") })
        return
    }
    val placed = b.optLong("placed")
    if (b.optBoolean("done")) Item(Words.fill("PlAllPaidN", n.toString()), lead = Sym.checkCircle, wrap = true)
    else {
        Item(Words.fill("PlPlacedN", placed.toString(), n.toString()), lead = Sym.warning, wrap = true)
        b.text("stopped")?.let { Item(it, wrap = true) }
    }
    for (r in b.arr("rows").objects()) Item(r.optString("short") + " · " + r.optString("state"), onClick = { host.step("home-order", "i" to r.optString("instance")) }, trailing = { Chev() })
    if (b.optBoolean("backLong")) {
        Item(w("PlBackTooLong"), lead = Sym.warning, wrap = true)
        Item(w("PlBackTooLongNext"), wrap = true)
    }
    if (placed < n && o.optLong("countMax", 1) > 1) Item(Words.fill("PlMoreN", (n - placed).toString()), lead = Sym.refresh, onClick = { host.step("pl-count", "v" to (n - placed).toString()); ui.payConfirm = true })
    val rc = b.text("receipts")
    if (rc != null && (o.obj("back") == null || b.optBoolean("backLong"))) Item(w("PlCopyAll"), lead = Sym.contentCopy, onClick = { act.copy(rc) })
    o.obj("back")?.takeIf { !b.optBoolean("backLong") }?.let { bk -> Item(bk.optString("key"), sub = bk.optString("going"), lead = Sym.undo, onClick = { host.step("pl-back") }, trailing = { Chev() }) }
}

@Composable
private fun Paid(host: Host, o: JSONObject) {
    val p = o.obj("paid") ?: return
    Gap(16)
    if (p.optString("stop") == "failed") {
        Box2(p.obj("box"))
        return
    }
    val c = MaterialTheme.colorScheme
    p.obj("line")?.let { l ->
        val tone = l.optString("tone")
        Item(l.optString("text"), lead = when (tone) { "ok" -> Sym.checkCircle; "wait" -> Sym.hourglassTop; else -> Sym.warning }, wrap = true)
    }
    p.obj("said")?.let { Item(it.optString("head"), lead = Sym.error, wrap = true) }
    p.obj("goOrder")?.let { g -> Item(g.optString("label"), lead = Sym.receiptLong, onClick = { host.step("home-order", "i" to g.optString("instance")) }, trailing = { Chev() }) }
    o.obj("back")?.let { b -> Item(b.optString("key"), sub = b.optString("going"), lead = Sym.undo, onClick = { host.step("pl-back") }, trailing = { Chev() }) }
    val det = p.arr("details")
    if (det.length() > 0) Fold(w("ToastDetail")) { KvList(det, mono = true) }
}

@Composable
private fun ConfirmSheet(host: Host, o: JSONObject) {
    val ui = host.ui
    val c = o.obj("confirm")
    val company = o.optBoolean("company")
    val paying = ui.flying("paylink-pay")
    var started by remember { mutableStateOf(false) }
    LaunchedEffect(paying) {
        if (paying) started = true
        else if (started) {
            started = false
            ui.payConfirm = false
        }
    }
    val title = if (company) w("OrdersCompanyExportKey") else if (o.obj("again") != null) w("PlAgainPay") else o.obj("payKey")?.optString("word") ?: w("PlTabPay")
    if (paying && !company) {
        BottomSheet({}, w("DoingPay"), lock = true) {
            val at = o.optInt("payStep", 0)
            val n = o.optLong("count", 1)
            if (n > 1) {
                Text(Words.fill("PlOrderKN", o.optLong("payOrder", 1).toString(), n.toString()), fontSize = 16.sp, modifier = Modifier.padding(bottom = 8.dp))
                if (o.optBoolean("payHalting")) Text(w("PlStopping"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                else OutlinedButton(onClick = { host.step("pl-stop") }) { Text(w("PlStop")) }
            }
            PaySteps(listOf(w("PhoneSignOrder"), w("PhonePreOpenCheck"), w("PlTabPay"), w("WlKindOpen")), at)
        }
        return
    }
    BottomSheet({ ui.payConfirm = false }, title) {
        if (c != null) {
            SheetKvList(c.arr("rows"))
            c.text("separate")?.let { Banner(it, Sym.info, "note", modifier = Modifier.padding(top = 12.dp)) }
            for (m in 0 until c.arr("missing").length()) Banner(c.arr("missing").optString(m), Sym.info, "note", modifier = Modifier.padding(top = 12.dp))
            if (c.optBoolean("covenant")) {
                o.obj("covenant")?.let { cv ->
                    Gap(8)
                    var lawOpen by remember { mutableStateOf(false) }
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clickable { lawOpen = !lawOpen }.padding(vertical = 12.dp)) {
                        Text(w("CandsGuildLaw"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                        Icon(if (lawOpen) Sym.expandLess else Sym.expandMore, contentDescription = null)
                    }
                    if (lawOpen) {
                        SheetKvList(cv.optJSONArray("rows"))
                        cv.text("text")?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, modifier = Modifier.padding(vertical = 8.dp)) }
                    }
                }
            }
            DetailFold(c.arr("raw"))
        }
        Trouble(ui.troubleOn("paylink"), inset = false)
        SheetKeys(title, { started = false; host.step("pl-pay", face = "paylink"); if (company) ui.payConfirm = false }, enabled = c != null, back = w("CfBack"), onBack = { ui.payConfirm = false })
    }
}

@Composable
fun PaySteps(names: List<String>, at: Int, done: String = "") {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        names.forEachIndexed { i, t ->
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().height(48.dp)) {
                when {
                    i < at -> Icon(Sym.checkCircle, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(20.dp))
                    i == at -> Spin(20, 2)
                    else -> Box(Modifier.size(20.dp).clip(CircleShape).background(c.outlineVariant).padding(2.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceContainerLow))
                }
                Spacer(Modifier.width(16.dp))
                Text(t, fontSize = 16.sp, color = if (i > at) c.onSurfaceVariant else c.onSurface, modifier = Modifier.weight(1f))
                if (i < at && done.isNotEmpty()) Text(done, fontSize = 14.sp, color = LocalTones.current.ok)
            }
        }
    }
}

@Composable
private fun TermsPage(o: JSONObject) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Prose(o.obj("terms")?.optString("text") ?: "", mono = true)
        Gap(24)
    }
}

@Composable
private fun AddrPage(host: Host, o: JSONObject) {
    val ui = host.ui
    val p = o.obj("payout") ?: JSONObject()
    val source = o.optString("source")
    var other by remember { mutableStateOf(ui.payOther) }
    var typed by remember { mutableStateOf(if (ui.payOther) p.optString("value") else "") }
    var sent by remember { mutableStateOf("") }
    val held = p.text("why") != null && p.optString("tried") == sent && sent.isNotEmpty()
    LaunchedEffect(p.optString("accepted"), p.optString("why")) {
        if (sent.isNotEmpty() && p.text("why") == null && p.optString("accepted").equals(sent, ignoreCase = true)) {
            sent = ""
            ui.payPage = ""
        }
    }
    FaceOwns(ui, "paylink:addr")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Gap(8)
            Choice(w("WlCurrent"), !other, sub = short(source)) { other = false }
            Choice(w("PhoneOtherAddress"), other) { other = true }
            if (other) {
                OutlinedTextField(
                    value = typed,
                    onValueChange = { Touch.hit(); typed = it.trim(); host.payoutTyped(typed) },
                    label = { Text(w("PlPayout")) },
                    placeholder = { Text("0x…") },
                    singleLine = true,
                    isError = held,
                    supportingText = if (held) ({ Text(p.optString("why")) }) else null,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
                    modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp),
                )
            }
            Trouble(ui.troubleOn("paylink:addr"))
        }
        BotBar {
            MainKey(w("PlPayoutSave"), {
                val a = if (other) typed else source
                sent = a
                host.step("pl-payout", "a" to a, face = "paylink:addr")
            }, enabled = !other || typed.isNotEmpty())
        }
    }
}

fun paidKey(ui: Ui): String? {
    val p = ui.paylink?.obj("shown")?.obj("opened")?.obj("paid") ?: return null
    return p.optLong("gen").toString()
}

fun resultShown(ui: Ui): Boolean = paidKey(ui)?.let { it != ui.resultFor && ui.paylink?.obj("shown")?.obj("opened")?.obj("paid")?.optBoolean("toOrder") != true } ?: false

private fun companyKey(ui: Ui): String? {
    val f = payShown(ui).obj("opened")?.optJSONArray("companyFiles") ?: return null
    return if (f.length() > 0) f.optString(0) else null
}

fun companyShown(ui: Ui): Boolean = companyKey(ui)?.let { it != ui.resultFor } ?: false

@Composable
private fun ResultFace(icon: androidx.compose.ui.graphics.vector.ImageVector, line: String?, below: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 48.dp, bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(56.dp))
        Spacer(Modifier.height(16.dp))
        if (!line.isNullOrEmpty()) Text(line, fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
        below()
    }
}

@Composable
private fun PayResult(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    val p = o.obj("paid") ?: return
    val done = { ui.resultFor = paidKey(ui) ?: "" }
    val stop = p.optString("stop")
    FaceOwns(ui, "paylink:result")
    val l = p.obj("line")
    val tone = l?.optString("tone") ?: if (stop == "failed" || p.has("said")) "bad" else "ok"
    val signed = stop !in setOf("stale", "revoked", "failed", "company")
    val back = o.obj("back")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            ResultFace(when (tone) { "ok" -> Sym.checkCircle; "wait" -> Sym.hourglassTop; else -> Sym.warning }, l?.optString("text")) {
                back?.text("going")?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp)) }
                if (back?.optBoolean("failed") == true) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
                        Icon(Sym.error, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(Words.fill("PlBackFailed", back.optString("shown")), fontSize = 14.sp, color = MaterialTheme.colorScheme.error)
                    }
                }
            }
            p.obj("box")?.let { Box2(it) }
            p.obj("said")?.let { s -> Banner("", Sym.error, "bad", head = s.optString("head")) }
            EthWayKey(host, p.obj("ethWay"))
            if (signed && p.optString("instance").isNotEmpty()) {
                Gap(16)
                Kv(w("PlSource"), o.optString("sourceShort"), mono = true)
                Kv(w("BoPayAddr"), short(p.optString("instance")), mono = true, copy = p.optString("instance"), act = act)
            }
            val det = p.arr("details")
            if (det.length() > 0) {
                Gap(16)
                Fold(w("ToastDetail")) { KvList(det, mono = true) }
            }
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            back?.let { b -> Button(onClick = { host.step("pl-back") }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(b.optString("key"), fontSize = 16.sp) } }
            if (signed && p.optString("instance").isNotEmpty()) {
                val go = {
                    done()
                    host.step("home-order", "i" to p.optString("instance"))
                    if (stop == "openMissed") host.boHit("openCase")
                }
                val label = w(if (stop == "openMissed") "BoActOpenCase" else "HomeGoOrder")
                if (back != null) FilledTonalButton(onClick = go, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(label, fontSize = 16.sp) }
                else Button(onClick = go, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(label, fontSize = 16.sp) }
            }
            if (signed && p.optString("instance").isNotEmpty()) TextButton(onClick = { done(); host.go(ui.lastTab) }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WizFinish"), fontSize = 16.sp) }
            else OutlinedButton(onClick = { done(); host.go(ui.lastTab) }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WizFinish"), fontSize = 16.sp) }
        }
    }
}

@Composable
private fun CompanyResult(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    val files = o.optJSONArray("companyFiles") ?: JSONArray()
    val list = (0 until files.length()).map { java.io.File(files.optString(it)) }
    val done = { ui.resultFor = companyKey(ui) ?: "" }
    FaceOwns(ui, "paylink:company")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            ResultFace(Sym.checkCircle, "${w("PlCompanyExported")} · ${list.firstOrNull()?.name ?: ""}") {}
            Gap(16)
            Item(w("PhonePickFolder"), lead = Sym.folderOpen, onClick = { act.storeFolder(list) { ok -> if (ok == false) ui.say(w("LandIoSay"), bad = true) } }, trailing = { Chev() })
            Item(w("PhoneShare"), lead = Sym.share, onClick = { act.share(list) }, trailing = { Chev() })
        }
        Box(Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
            Button(onClick = { done(); host.go(ui.lastTab) }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WizFinish"), fontSize = 16.sp) }
        }
    }
}

@Composable
fun DocBody(host: Host, act: MainActivity, head: String, body: String, images: JSONArray, page: String?, check: String?, checked: JSONObject?, digest: JSONObject?) {
    if (head.isNotEmpty()) Head(head)
    Prose(body)
    val imgs = images.objects()
    if (imgs.isNotEmpty()) {
        Head(w("GoodsImages"))
        for (im in imgs) Kv(im.optString("name"), im.optString("sha256").take(12) + "…", mono = true, copy = im.optString("sha256"), act = act)
        if (check != null) Item(w("GoodsImageCheck"), onClick = { act.pick { p -> if (p != null) host.step(check, "path" to p.file.path) } }, trailing = { Text(w("PickFile"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary) })
        checked?.let { c -> Banner(c.optString("line"), if (c.optBoolean("ok")) Sym.checkCircle else Sym.error, if (c.optBoolean("ok")) "ok" else "bad") }
    }
    page?.let { pg ->
        Head(w("GoodsLinkOut"))
        Item(w("GoodsPage"), sub = pg, trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) }, onClick = { host.step("url-open", "k" to "goods-page") })
    }
    digest?.let { g -> Gap(16); Fold(w("ToastDetail")) { Kv(g.optString("k"), g.optString("v"), mono = true) } }
}

@Composable
fun TextPage(host: Host, act: MainActivity, d: JSONObject, check: String?, attach: String?) {
    PageHead(d.optString("title"), d.optString("sub"))
    d.text("missing")?.let { Note(it, Sym.warning) }
    if (d.optBoolean("pick") && attach != null) {
        Gap(8)
        Item(w("PlSegCheck"), lead = Sym.attachFile, onClick = { act.pick { p -> if (p != null) host.step(attach, "path" to p.file.path) } }, trailing = { Text(w("PickFile"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary) })
    }
    val body = d.text("body")
    if (body != null) DocBody(host, act, d.optString("head"), body, d.arr("images"), d.text("page"), check, d.obj("checked"), d.obj("digest"))
    else d.obj("digest")?.let { g -> Gap(16); Fold(w("ToastDetail")) { Kv(g.optString("k"), g.optString("v"), mono = true) } }
}

@Composable
fun LapsePage(l: JSONObject?) {
    if (l == null) {
        Loading()
        return
    }
    PageHead(l.optString("title"), l.optString("sub"))
    Head(w("LapseCases"))
    for (r in l.arr("rows").objects()) Item(r.optString("title"), sub = r.optString("sub"), tv = r.optString("word"), wrap = true)
    Gap(16)
    Fold(w("ToastDetail")) { KvList(l.arr("details"), mono = true) }
}

@Composable
fun HistoryPage(h: JSONObject?) {
    if (h == null) return
    PageHead(h.optString("title"))
    val b = h.obj("body") ?: return
    when (b.optString("state")) {
        "ok" -> KvList(b.arr("rows"))
        "error" -> Box2(b.obj("box"))
        "loading" -> Loading()
    }
}

@Composable
private fun PayInner(host: Host, act: MainActivity, x: JSONObject) {
    FaceOwns(host.ui, "paylink:" + x.optString("kind"))
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        when (x.optString("kind")) {
            "doc" -> x.obj("doc")?.let { TextPage(host, act, it, check = "pd-image-check", attach = "pl-attach") }
            "lapse" -> LapsePage(x.obj("lapse"))
            "history" -> HistoryPage(x.obj("history"))
        }
        Gap(32)
    }
}

fun chainAddOf(ui: Ui): JSONObject = (if (ui.page == "settings") ui.settings?.obj("shown")?.obj("chainAdd") else payShown(ui).obj("chainAdd")) ?: JSONObject()

@Composable
fun AddChainDialog(host: Host, chain: Long) {
    val ui = host.ui
    val layout = remember { uniffi.eravon_mobile.chainCells() }
    val st = chainAddOf(ui)
    val presets = st.arr("presets").objects()
    val picked = presets.indexOfFirst { it.optLong("chainId") == chain }
    val offered = presets.isNotEmpty() && (chain == 0L || picked >= 0)
    var preset by remember(chain) { mutableStateOf(if (picked >= 0) picked else if (chain == 0L && presets.isNotEmpty()) 0 else -1) }
    var cells by remember(chain) { mutableStateOf(if (chain != 0L && picked < 0) uniffi.eravon_mobile.chainTyped(layout.blank, layout.chain, "$chain") else layout.blank) }
    val presetTyped = remember(chain) { mutableStateMapOf<Long, List<String>>() }
    val presetCells = { pr: JSONObject -> presetTyped[pr.optLong("chainId")] ?: pr.arr("cells").texts() }
    var sent by remember(chain) { mutableStateOf(false) }
    var fixedOpen by remember { mutableStateOf(false) }
    val face = "add-chain"
    val checking = st.optBoolean("checking")
    val busy = checking || ui.flying("vault")
    LaunchedEffect(st.optLong("saved", -1)) {
        val saved = st.optLong("saved", -1)
        if (sent && saved > 0) {
            sent = false
            ui.addChain = null
            if (ui.page == "paylink") host.step("pl-open", "link" to payKeyOf(ui))
        }
    }
    if (sent && checking) {
        BottomSheet({}, w("TaskChainCheck"), lock = true) {
            PaySteps(st.arr("contracts").texts(), st.optInt("at", 0), w("PlPass"))
        }
        return
    }
    AlertDialog(
        onDismissRequest = { if (!busy) ui.addChain = null },
        modifier = Modifier.touches(),
        title = { Text(w(if (offered) "ChainAddNetwork" else "PlAddChain")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                if (offered) {
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
                        val n = presets.size + 1
                        presets.forEachIndexed { i, pr -> SegmentedButton(selected = preset == i, onClick = { preset = i }, shape = SegmentedButtonDefaults.itemShape(i, n)) { Text(pr.optString("label"), maxLines = 1) } }
                        SegmentedButton(selected = preset < 0, onClick = { preset = -1 }, shape = SegmentedButtonDefaults.itemShape(n - 1, n)) { Text(w("SetTokensCustom")) }
                    }
                }
                if (preset >= 0 && preset < presets.size) {
                    val pr = presets[preset]
                    SheetKv(w("GoodsName"), pr.optString("label"))
                    SheetKv(w("SetChainId"), "${pr.optLong("chainId")}")
                    SheetKv(w("ContractToken"), pr.optString("token"), mono = true)
                    SheetKv(w("NetRpcTitle"), pr.arr("nodes").texts().joinToString("\n"), mono = true)
                    Line(w("NetLogIndexTitle"), presetCells(pr)[layout.indexes.toInt()], { v -> presetTyped[pr.optLong("chainId")] = uniffi.eravon_mobile.chainTyped(presetCells(pr), layout.indexes, v) }, enabled = !busy)
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        for ((label, at) in listOf("GoodsName" to layout.name, "SetChainId" to layout.chain, "BasisFrom" to layout.from, "NetRpcTitle" to layout.nodes, "NetLogIndexTitle" to layout.indexes, "ContractToken" to layout.token)) {
                            Line(w(label), cells[at.toInt()], { v -> cells = uniffi.eravon_mobile.chainTyped(cells, at, v) }, enabled = !busy)
                        }
                    }
                }
                val fixed = st.arr("fixed")
                if (fixed.length() > 0) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 12.dp).clickable { fixedOpen = !fixedOpen }.padding(vertical = 8.dp)) {
                        Text(w("PhoneFixedContracts"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary)
                        Icon(if (fixedOpen) Sym.expandLess else Sym.expandMore, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp))
                    }
                    if (fixedOpen) for (i in 0 until fixed.length()) fixed.optJSONArray(i)?.let { SheetKv(it.optString(0), short(it.optString(1)), mono = true) }
                }
                if (sent && !busy) {
                    st.text("said")?.let { Trouble(it, inset = false) }
                    SaidNote(st.obj("refused"))
                }
                Trouble(ui.troubleOn(face), inset = false)
            }
        },
        confirmButton = {
            TextButton(onClick = {
                sent = true
                val send = if (preset >= 0 && preset < presets.size) presetCells(presets[preset]) else cells
                host.family(JSONObject().put("do", "AddChain").put("cells", JSONArray(send)), face)
            }, enabled = !busy) { Text(w(if (chain == 0L) "ReadNetAdd" else "PlAddChain")) }
        },
        dismissButton = { TextButton(onClick = { ui.addChain = null }, enabled = !busy) { Text(w("CfBack")) } },
    )
    FaceOwns(ui, face)
}
