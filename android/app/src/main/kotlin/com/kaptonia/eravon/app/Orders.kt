package com.kaptonia.eravon.app

import android.graphics.Bitmap
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

private val ORDER_TABS = listOf("overview", "delivery", "dispute", "record", "fee")

private val SEND_KIND = mapOf("openSend" to "bo-open-case", "expireSend" to "bo-expire", "cancelSend" to "bo-cancel", "advanceSend" to "bo-advance", "confirmHandSend" to "bo-confirm-hand")

private val KEY_KIND = mapOf(
    "confirm" to "bo-confirm-open", "confirmSend" to "bo-confirm", "confirmHand" to "bo-confirm-hand", "confirmHandSend" to "bo-confirm-hand",
    "dispute" to "bo-refund-open", "disputeSend" to "bo-dispute", "commit" to "bo-evidence-open", "commitSend" to "bo-commit",
    "settle" to "bo-offer", "offersScan" to "bo-offers-scan", "settleCall" to "bo-settle", "settleSign" to "bo-settle",
    "advance" to "bo-advance", "advanceSend" to "bo-advance", "expire" to "bo-expire", "expireSend" to "bo-expire",
    "cancel" to "bo-cancel", "cancelSend" to "bo-cancel", "openCase" to "bo-open-case", "openSend" to "bo-open-case",
    "pay" to "bo-pay", "sweep" to "bo-owed", "sweepSend" to "bo-sweep",
)

fun keyBusy(ui: Ui, tag: String): Boolean = KEY_KIND[tag]?.let { ui.flying(it) } ?: false

@Composable
fun OrdersPage(host: Host) {
    val ui = host.ui
    val s = ui.orders?.obj("shown")
    FaceOwns(ui, "orders")
    Pull(ui.reading("bo") || ui.reading("sync"), { host.step("refresh") }) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            if (PageState(host, s)) return@Column
            s!!
            val search = s.obj("search") ?: JSONObject()
            var q by remember(search.optString("q")) { mutableStateOf(search.optString("q")) }
            SearchPill(q, {
                q = it
                host.step("bo-search", "q" to it, "from" to search.optString("from"), "to" to search.optString("to"))
            }, w("BoSearchHint")) { RangeKey(search.optString("from"), search.optString("to")) { f, t -> host.step("bo-search", "q" to q, "from" to f, "to" to t) } }
            Box(Modifier.padding(horizontal = 16.dp)) { RangeChip(search.optString("from"), search.optString("to"), search.optString("range")) { host.step("bo-search", "q" to q, "from" to "", "to" to "") } }
            SaidNote(search.obj("said"))
            s.text("queued")?.let { line ->
                Gap(8)
                Item(line, lead = Sym.hourglassTop, onClick = { host.go("queue") }, trailing = { Chev() })
            }
            if (s.has("going")) {
                val done = s.optBoolean("doneTab")
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 8.dp)) {
                    SegmentedButton(selected = !done, onClick = { host.step("bo-list-tab", "v" to "active") }, shape = SegmentedButtonDefaults.itemShape(0, 2)) { Text("${w("OrdersActive")} ${s.optInt("going")}") }
                    SegmentedButton(selected = done, onClick = { host.step("bo-list-tab", "v" to "done") }, shape = SegmentedButtonDefaults.itemShape(1, 2)) { Text("${w("Done")} ${s.optInt("done")}") }
                }
            }
            SaidNote(s.obj("said"))
            Box2(s.obj("unscanned"))
            val list = s.obj("list")
            when (list?.optString("state")) {
                "ok" -> {
                    val rows = list.arr("rows").objects()
                    if (rows.isEmpty() && ui.reading("bo")) Loading() else if (rows.isEmpty()) Empty(w("OrdersNone")) else for (r in rows) OrderLine(host, r, home = false)
                }
                "error" -> Box2(list.obj("box"))
                else -> Loading()
            }
            Spacer(Modifier.height(88.dp))
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun OrderPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val o = ui.orders?.obj("shown")?.obj("open") ?: run {
        Loading()
        return
    }
    val inner = o.obj("inner")
    if (inner != null) {
        OrderInner(host, act, o, inner)
        return
    }
    if (ui.complain.open) {
        ComplaintPage(host, act, o)
        return
    }
    val tab = o.optString("tab", "overview")
    FaceOwns(ui, "order:$tab")
    val card = o.obj("card")
    val budget = o.obj("budget")?.takeIf { it.optString("form") != "error" }
    val keys = when {
        budget != null -> JSONArray().also { a -> budget.arr("keys").objects().forEach { a.put(it) }; budget.obj("pay")?.let { a.put(it) } }
        else -> card?.optJSONArray("main") ?: JSONArray()
    }
    val lead = card?.text("lead")
    val list = keys.objects().sortedBy { if (it.optString("act") == lead) 0 else 1 }
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f)) {
            Pull(ui.reading("bo") || ui.reading("sync"), { host.step("refresh") }) {
                LazyColumn(Modifier.fillMaxSize()) {
                    item { OrderHead(ui, o, card, budget) }
                    stickyHeader {
                        TabStrip(ORDER_TABS.map { Words.named("bo.tab.$it") }, ORDER_TABS.indexOf(tab).coerceAtLeast(0)) { host.step("bo-tab", "v" to ORDER_TABS[it]) }
                    }
                    item {
                        Column {
                            SaidNote(o.obj("said"))
                            Trouble(ui.troubleOn("order:$tab"))
                            when (tab) {
                                "delivery" -> {
                                    val d = o.obj("delivery") ?: JSONObject()
                                    Head(w("BoTabDelivery"))
                                    Kv(w("SetZkState"), d.optString("state"))
                                    KvList(d.arr("rows"))
                                }
                                "dispute" -> DisputeTab(host, act, o)
                                "record" -> {
                                    val r = o.obj("record") ?: JSONObject()
                                    val rows = r.arr("rows")
                                    if (rows.length() == 0) Empty(r.optString("empty")) else {
                                        Timeline((rows.length() - 1 downTo 0).mapNotNull { rows.optJSONArray(it) }.map { it.optString(1) to it.optString(0) })
                                    }
                                }
                                "fee" -> {
                                    val f = o.obj("fee") ?: JSONObject()
                                    Head(w("BoTabFee"))
                                    KvList(f.arr("rows"))
                                    Head(w("OrdersEvClosed"))
                                    KvList(f.arr("split"))
                                }
                                else -> Overview(host, act, o)
                            }
                            Gap(88)
                        }
                    }
                }
            }
        }
        if (budget?.optString("form") == "pay") {
            PayBar(host, act, o, budget, list)
        } else if (list.isNotEmpty()) {
            val why = list.firstOrNull { !it.optBoolean("enabled") && it.optString("why").isNotEmpty() }?.optString("why")
            BotBar(why) {
                list.forEachIndexed { i, k ->
                    val go = { hit(host, k.optString("act"), OVERVIEW) }
                    if (i == 0) MainKey(k.optString("label"), go, enabled = k.optBoolean("enabled"), busy = keyBusy(ui, k.optString("act")))
                    else SubKey(k.optString("label"), go, enabled = k.optBoolean("enabled") && !keyBusy(ui, k.optString("act")))
                }
            }
        }
    }
    OrderSheets(host, act, o)
}

@Composable
private fun PayBar(host: Host, act: MainActivity, o: JSONObject, b: JSONObject, keys: List<JSONObject>) {
    val ui = host.ui
    val go = { k: JSONObject ->
        when (k.optString("act")) {
            "wallet" -> host.openWallet(b.optString("uri"))
            "copy" -> act.copy(o.optString("instance"))
            else -> hit(host, k.optString("act"), OVERVIEW)
        }
    }
    val main = keys.firstOrNull { it.optString("act") == "pay" }
    val rest = keys.filter { it !== main }
    val why = keys.firstOrNull { !it.optBoolean("enabled") && it.optString("why").isNotEmpty() }?.optString("why")
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background)) {
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        if (!why.isNullOrEmpty()) Text(why, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 20.dp, end = 16.dp, top = 8.dp))
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            main?.let { k -> Row { MainKey(k.optString("label"), { go(k) }, enabled = k.optBoolean("enabled"), busy = keyBusy(ui, "pay")) } }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (k in rest) {
                    OutlinedButton(onClick = { go(k) }, enabled = k.optBoolean("enabled") && !keyBusy(ui, k.optString("act")), contentPadding = PaddingValues(horizontal = 8.dp), modifier = Modifier.weight(1f).height(48.dp)) {
                        Text(k.optString("label"), fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

@Composable
private fun OrderHead(ui: Ui, o: JSONObject, card: JSONObject?, budget: JSONObject?) {
    val h = o.obj("head") ?: return
    val amount = h.optString("amount")
    val meta2 = h.optString("placed")
    val meta = budget?.optString("sub") ?: card?.optString("deadline") ?: ""
    val warn = budget?.optString("form") in setOf("lapsed", "short")
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 20.dp)) {
        Text(h.optString("title"), fontSize = 22.sp, lineHeight = 28.sp)
        TagLine(listOf(h.optString("say") to h.optString("shade"), (card?.text("past") ?: "") to "grey"), Modifier.padding(top = 4.dp))
        h.text("number")?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        if (amount.isNotEmpty()) Box(Modifier.padding(top = 4.dp)) { BigAmount(amount) }
        if (meta.isNotEmpty()) Text(meta, fontSize = 14.sp, lineHeight = 20.sp, color = if (warn) LocalTones.current.warn else MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
        if (meta2.isNotEmpty()) Text(meta2, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

private const val OVERVIEW = "order:overview"

fun phoneKeys(keys: JSONArray?): JSONArray? = keys

fun hit(host: Host, tag: String, face: String = "order:sheet") {
    val ui = host.ui
    when (tag) {
        "commitSend" -> host.boHit(tag, ui.evPath?.file?.path ?: "", ui.evNote, ui.evKit, face = face)
        "settle", "sweep", "sweepSend" -> host.boHit(tag, if (tag == "settle") ui.offerIn else ui.sweepToken, face = face)
        else -> host.boHit(tag, face = face)
    }
}

@Composable
private fun KeyRow(host: Host, k: JSONObject) {
    val ui = host.ui
    val busy = keyBusy(ui, k.optString("act"))
    Item(k.optString("label"), sub = if (k.optBoolean("enabled")) "" else k.optString("why"), enabled = k.optBoolean("enabled") && !busy, onClick = { hit(host, k.optString("act"), OVERVIEW) }, trailing = { if (busy) Spin() else Chev() })
}

@Composable
private fun Overview(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    o.obj("card")?.text("outcome")?.let { Kv(w("OrdersResult"), it) }
    o.obj("budget")?.let { b -> BudgetPart(host, act, o, b) }
    val b = o.obj("basics") ?: JSONObject()
    Head(w("GoodsBasics"))
    var numberOpen by remember { mutableStateOf(false) }
    Kv(w("OrdersColNo"), b.optString("number"), mono = true, chevron = true, onClick = { numberOpen = true })
    if (numberOpen) NumberSheet(host, act, b) { numberOpen = false }
    PartyRow(host, act, w("IdSeatAuthor"), b.optString("seller"), b.optString("sellerLabel"), b.optString("instance"))
    Kv(w("PlHistory"), "", chevron = true, onClick = if (b.optString("seller").isNotEmpty()) ({ host.step("bo-history") }) else null)
    b.obj("lfGap")?.let { Kv(w("BoColLfGap"), it.optString("text"), quiet = it.optBoolean("bad")) }
    Kv(w("OrdersColDeadline"), b.optString("deadline"))
    if (b.optBoolean("judgeGo")) Kv(w("PlCands"), b.optString("judge"), chevron = true, onClick = { host.step("case-judge", "tab" to "0") }) else Kv(w("PlCands"), b.optString("judge"))
    val doc = b.text("goodsDoc")
    if (doc != null) Kv(w("OrdersGoodsDetail"), doc, chevron = true, onClick = { host.step("case-docs", "tab" to "0") }) else Kv(w("OrdersGoodsDetail"), b.optString("goodsMissing"), quiet = true)
    b.text("openBy")?.let { Kv(w("SetOpenWindow"), it) }
    b.text("refundTo")?.let { Kv(w("BoRefundTo"), short(it), mono = true, copy = it, act = act) }
    b.text("receipt")?.let { rc ->
        Kv(w("PlCopyReceipt"), "", onClick = { act.copy(rc) }, chevron = true)
        Kv(w("BoReceiptQr"), "", onClick = { host.step("bo-sheet", "v" to "receipt") }, chevron = true)
    }
    b.text("backHost")?.let { h -> Kv(w("BoBackPage"), h, chevron = true, onClick = { host.step("bo-back-page") }) }
    val ops = o.arr("ops").objects()
    val complain = o.optBoolean("canComplain")
    if (ops.isNotEmpty() || complain) {
        Head(w("OrdersOps"))
        for (k in ops) KeyRow(host, k)
        if (complain) Item(w("OrdersComplain"), enabled = !ui.flying("bo-complaint-open"), onClick = {
            ui.complain.clear()
            ui.complain.open = true
            host.step("complaint-open", face = "complaint")
        }, trailing = { Chev() })
    }
    Gap(8)
    Fold(w("ToastDetail")) { KvList(o.arr("details"), mono = true) }
}

@Composable
private fun BudgetPart(host: Host, act: MainActivity, o: JSONObject, b: JSONObject) {
    val ui = host.ui
    if (b.optString("form") == "error") {
        Gap(8)
        Box2(b.obj("box"))
        return
    }
    Head(b.optString("title"))
    val cancel = b.obj("cancel")
    if (b.optString("form") == "pay") {
        Qr(b.optString("uri"), 184)
        Kv(w("BoPayAddr"), short(o.optString("instance")), mono = true, copy = o.optString("instance"), act = act)
        Kv(w("BoArrived"), b.optString("waiting"))
        return
    } else {
        for (f in b.arr("facts").objects()) {
            val v = f.opt("v")
            Kv(f.optString("k"), if (v is JSONObject) v.optString("shown") else "$v", mono = f.optString("k") == w("BoRefundTo"))
        }
    }
    cancel?.let { KeyRow(host, it) }
}

@Composable
fun Qr(text: String, size: Int = 200) {
    val bmp = remember(text) { qrBitmap(text) } ?: return
    Box(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 12.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.clip(RoundedCornerShape(16.dp)).background(androidx.compose.ui.graphics.Color.White).padding(12.dp)) {
            Image(bmp.asImageBitmap(), contentDescription = null, modifier = Modifier.size(size.dp))
        }
    }
}


fun qrBitmap(text: String): Bitmap? {
    val m = runCatching { uniffi.eravon_mobile.qrModules(text) }.getOrNull() ?: return null
    val n = m.size
    if (n == 0) return null
    val bmp = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
    bmp.eraseColor(android.graphics.Color.WHITE)
    for (y in 0 until n) for (x in 0 until n) if (m[y][x]) bmp.setPixel(x, y, android.graphics.Color.BLACK)
    return Bitmap.createScaledBitmap(bmp, n * 8, n * 8, false)
}

@Composable
private fun DisputeTab(host: Host, act: MainActivity, o: JSONObject) {
    val d = o.obj("dispute")
    if (d == null) {
        Empty(w("BoNoDispute"))
        return
    }
    Head(w("OrdersClaimSection"))
    KvList(d.arr("rows"))
    val seal = d.obj("seal") ?: JSONObject()
    Head(w("SealSection"))
    val ui = host.ui
    val sub = listOf(seal.optString("sub"), seal.optString("nothing")).filter { it.isNotEmpty() }.joinToString("\n")
    Row(verticalAlignment = Alignment.Top, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 24.dp, top = 12.dp, bottom = 20.dp)) {
        Icon(Sym.gavel, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(24.dp))
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(seal.optString("who"), fontSize = 16.sp, lineHeight = 24.sp)
            if (sub.isNotEmpty()) Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        val reading = ui.flying("bo-judge") || ui.flying("bo-case-judge")
        val sealing = ui.flying("bo-seal")
        when {
            seal.has("read") -> SmallKey(seal.optString("read"), reading) { host.step("bo-evidence-judge", "sheet" to "false") }
            seal.optBoolean("sealable") && seal.optString("go") == "export" -> SmallKey(seal.optString("exportLabel"), sealing) { sealExport(host) }
            seal.optBoolean("sealable") && seal.optString("go") == "audit" -> SmallKey(seal.optString("exportLabel"), reading) { host.step("cand-audit", "a" to seal.optString("address")) }
            seal.optBoolean("sealable") -> SmallKey(seal.optString("exportLabel"), false, enabled = false) {}
        }
    }
    o.obj("sealed")?.let { s ->
        SaidNote(s.obj("said"))
        s.text("line")?.let { line ->
            Banner(line, Sym.checkCircle, "ok")
            val files = sealedFiles(s.arr("files").let { a -> (0 until a.length()).map { a.optString(it) } })
            Item(w("PhonePickFolder"), lead = Sym.folderOpen, onClick = { act.storeFolder(files) { ok -> if (ok == false) ui.say(w("LandIoSay"), bad = true) } }, trailing = { Chev() })
            Item(w("PhoneShare"), lead = Sym.share, onClick = { act.share(files) }, trailing = { Chev() })
        }
    }
}

fun sealedFiles(paths: List<String>): List<java.io.File> = paths.map { java.io.File(it) }

@Composable
fun SmallKey(label: String, busy: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    FilledTonalButton(onClick = onClick, enabled = enabled && !busy, modifier = Modifier.padding(start = 8.dp).height(32.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp)) {
        if (busy) {
            Spin(16)
            Spacer(Modifier.width(6.dp))
        }
        Text(label, fontSize = 13.sp)
    }
}

private fun sealExport(host: Host) {
    val dir = host.dirs.fresh(host.dirs.outbox)
    host.step("bo-evidence-seal", "dir" to dir.path, face = "order:dispute")
}

@Composable
private fun OrderSheets(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    val sheet = o.text("sheet")
    val close = { w: String -> host.step("bo-sheet-close", "w" to w) }
    @Composable
    fun Sheet(title: String, onClose: () -> Unit, body: @Composable () -> Unit) {
        FaceOwns(ui, "order:sheet")
        BottomSheet(onClose, title) {
            body()
            Trouble(ui.troubleOn("order:sheet"), inset = false)
        }
    }
    o.obj("confirm")?.let { c ->
        if (c.has("rows")) Sheet(w("BoActConfirm"), { close("card") }) {
            SheetKvList(c.arr("rows"))
            DetailFold(c.arr("raw"))
            SheetKeys(c.optString("send"), { hit(host, "confirmSend") }, busy = keyBusy(ui, "confirmSend"), back = w("CfBack"), onBack = { close("card") })
        } else SaidNote(c.obj("said"))
    }
    o.obj("refund")?.let { r ->
        if (r.has("rows")) Sheet(w("BoActDispute"), { close("refund") }) {
            SheetKvList(r.arr("rows"))
            DetailFold(r.arr("raw"))
            SheetKeys(r.optString("send"), { hit(host, "disputeSend") }, busy = keyBusy(ui, "disputeSend"), back = w("CfBack"), onBack = { close("refund") })
        } else SaidNote(r.obj("said"))
    }
    o.obj("kits")?.let { k ->
        Sheet(w("OrdersEvidenceKey"), { close("kits") }) {
            SaidNote(k.obj("said"))
            val kits = k.arr("list").objects()
            if (kits.isEmpty() && k.has("none")) Text(k.optString("none"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 8.dp))
            for (kit in kits) Item(kit.optString("id"), sub = kit.optString("sub"), onClick = { ui.evKit = if (ui.evKit == kit.optString("id")) null else kit.optString("id") }, leading = { RadioButton(selected = ui.evKit == kit.optString("id"), onClick = null) })
            Item(w("PickFile"), sub = ui.evPath?.name ?: "", lead = Sym.attachFile, onClick = { act.pick { p -> if (p != null) ui.evPath = p } })
            Item(w("PhonePickFolder"), lead = Sym.folderOpen, onClick = { act.pickFolder { p -> if (p != null) ui.evPath = p } })
            Line(w("BoNote"), ui.evNote, { ui.evNote = it }, modifier = Modifier.padding(top = 8.dp))
            SheetKeys(w("OrdersEvidenceKey"), {
                hit(host, "commitSend")
                ui.evPath = null
                ui.evNote = ""
            }, enabled = ui.evKit != null || ui.evPath != null, busy = keyBusy(ui, "commitSend"))
        }
    }
    o.obj("settle")?.let { st ->
        Sheet(w("BoActSettle"), { close("offer") }) {
            if (st.has("rows")) {
                SheetKvList(st.arr("rows"))
                if (st.optBoolean("company")) SheetKeys(w("OrdersCompanyExportKey"), { hit(host, "settleCall") }, busy = keyBusy(ui, "settleCall"))
                else SheetKeys(w("BoActSettle"), { hit(host, "settleCall") }, busy = keyBusy(ui, "settleCall"))
            } else {
                SaidNote(st.obj("said"))
                OutlinedTextField(value = ui.offerIn, onValueChange = { Touch.hit(); ui.offerIn = it }, placeholder = { Text("eravon://open?e=…") }, minLines = 2, textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace), modifier = Modifier.fillMaxWidth(), trailingIcon = { TextButton(onClick = { act.pasted()?.let { ui.offerIn = it } }) { Text(w("OrdersPaste")) } })
                OutlinedButton(onClick = { if (ui.offerIn.isNotBlank()) hit(host, "settle") }, modifier = Modifier.fillMaxWidth().padding(top = 20.dp).height(56.dp)) { Text(w("BoOfferRead"), fontSize = 16.sp) }
                SheetKeys(w("BoOffersScan"), { hit(host, "offersScan") }, busy = keyBusy(ui, "offersScan"))
            }
        }
    }
    o.obj("timeout")?.let { t ->
        Sheet(t.optString("title"), { close("timeout") }) {
            SheetKvList(t.arr("rows"))
            val short = t.optBoolean("short")
            t.text("line")?.let { Banner(it, if (short) Sym.error else Sym.info, if (short) "bad" else "info", modifier = Modifier.padding(top = 12.dp)) }
            SheetKeys(t.optString("send"), { hit(host, t.optString("tag")) }, enabled = !short, busy = ui.flying(SEND_KIND[t.optString("tag")] ?: ""), back = w("CfBack"), onBack = { close("timeout") })
        }
    }
    o.obj("handed")?.let { h ->
        Sheet(w("BoHandedTitle"), { close("handed") }) {
            SheetKv("to", h.optString("to"), mono = true)
            SheetKv("data", h.optString("data"), mono = true)
            SheetKeys(w("OrdersCopy"), { act.copy(h.optString("data")) })
        }
    }
    if (sheet == "receipt") {
        val rc = o.obj("basics")?.text("receipt")
        if (rc != null) Sheet(w("BoReceiptQr"), { close("timeout") }) {
            Text(w("BoReceiptSend"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Qr(rc)
            SheetKeys(w("PlCopyReceipt"), { act.copy(rc) }, back = w("CfBack"), onBack = { close("timeout") })
        }
    }
    o.obj("sweep")?.let { sw ->
        Sheet(w("BoActSweep"), { close("owed") }) {
            sw.text("reading")?.takeIf { it.isNotEmpty() }?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            SaidNote(sw.obj("said"))
            sw.text("unread")?.let { Banner(it, Sym.warning) }
            sw.text("nothing")?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            if (sw.optBoolean("rereads")) OutlinedButton(onClick = { host.step("bo-sheet", "v" to "sweep") }, enabled = !keyBusy(ui, "sweepSend")) { Text(sw.optString("reread")) }
            for (r in sw.arr("rows").objects()) {
                val token = r.optString("token")
                Item(r.optString("amount"), trailing = {
                    TextButton(onClick = { ui.sweepToken = token; hit(host, "sweepSend") }, enabled = !keyBusy(ui, "sweepSend")) { Text(w("BoActSweep")) }
                })
            }
        }
    }
}

@Composable
fun DetailFold(rows: JSONArray?) {
    if (rows == null || rows.length() == 0) return
    var open by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp).clip(RoundedCornerShape(8.dp)).clickable { open = !open }.padding(vertical = 8.dp)) {
        Text(w("ToastDetail"), fontSize = 14.sp, color = MaterialTheme.colorScheme.primary)
        Icon(if (open) Sym.expandLess else Sym.expandMore, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp))
    }
    if (open) SheetKvList(rows, mono = true)
}


@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun OrderInner(host: Host, act: MainActivity, o: JSONObject, x: JSONObject) {
    FaceOwns(host.ui, "order:" + x.optString("kind"))
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        when (x.optString("kind")) {
            "judge" -> x.obj("bench")?.let { Bench(host, act, it, x.optInt("tab")) }
            "docs" -> x.obj("docs")?.let { Papers(host, act, it, x.optInt("tab")) }
            "history" -> HistoryPage(x.obj("history"))
            "lapse" -> LapsePage(x.obj("lapse"))
        }
        Gap(32)
    }
}

@Composable
private fun Bench(host: Host, act: MainActivity, b: JSONObject, tab: Int) {
    PageHead(b.optString("title"), b.optString("sub")) { Tag(b.optString("pill"), b.optString("shade")) }
    TabStrip(b.arr("tabs").texts(), tab) { host.step("case-judge", "tab" to "$it") }
    val body = b.obj("body") ?: JSONObject()
    if (body.optBoolean("loading")) Loading()
    if (body.obj("box") != null) Gap(8)
    Box2(body.obj("box"))
    for (r in body.arr("rows").objects()) {
        when (r.optString("kind")) {
            "copy" -> Kv(r.optString("k"), short(r.optString("v")), mono = true, copy = r.optString("v"), act = act)
            "link" -> Item(r.optString("k"), sub = r.optString("v"), trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) }, onClick = { host.step("url-open", "k" to "judge-home") })
            else -> Kv(r.optString("k"), r.optString("v"), quiet = r.optString("kind") == "quiet")
        }
    }
    body.text("note")?.let { Head(body.optString("noteHead")); Prose(it) }
    body.text("head")?.let { Head(it) }
    body.text("text")?.let { Prose(it) }
    val rows = body.optJSONArray("rows")
    if (rows != null && rows.length() > 0 && rows.optJSONArray(0) != null) KvList(rows)
    body.obj("lapse")?.let { l -> Gap(8); Kv(l.optString("k"), l.optString("v"), chevron = true, onClick = { host.step("lapse-open") }) }
    body.optJSONArray("details")?.let { det -> Gap(16); Fold(w("ToastDetail")) { KvList(det, mono = true) } }
}

@Composable
private fun Papers(host: Host, act: MainActivity, p: JSONObject, tab: Int) {
    PageHead(p.optString("title"), p.optString("sub"))
    TabStrip(p.arr("tabs").texts(), tab) { host.step("case-docs", "tab" to "$it") }
    val body = p.obj("body") ?: JSONObject()
    if (body.optBoolean("loading")) Loading()
    if (body.obj("box") != null) Gap(8)
    Box2(body.obj("box"))
    body.text("missing")?.let { Gap(8); Note(it, Sym.warning) }
    when (tab) {
        0 -> {
            body.text("head")?.let { Head(it); KvList(body.arr("rows")) }
            body.text("text")?.let { Head(body.optString("textHead")); Prose(it, mono = true) }
        }
        1, 2 -> {
            body.text("body")?.let { DocBody(host, act, body.optString("head"), it, body.arr("images"), body.text("page"), null, null, null) }
            body.optJSONArray("details")?.let { Gap(16); Fold(w("ToastDetail")) { KvList(it, mono = true) } }
        }
        else -> {
            KvList(body.arr("rows"), mono = true)
            Gap(16)
            Item(w("CaseExportAll"), lead = Sym.iosShare, onClick = { hit(host, "export") }, trailing = { Text(w("IdExportGroup"), fontSize = 14.sp, color = MaterialTheme.colorScheme.primary) })
        }
    }
}
