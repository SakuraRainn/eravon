package com.kaptonia.eravon.app

import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

fun short(a: String): String = if (a.length > 12) a.take(6) + "…" + a.takeLast(4) else a

private val MARKED = setOf("USDC", "EURC", "USDT", "WETH", "WBTC", "ETH")

private fun path(d: String) = PathParser().parsePathString(d).toPath()

@Composable
fun TokenIcon(sym: String, size: Int) {
    val c = MaterialTheme.colorScheme
    val bg = c.primaryContainer
    val fg = c.onPrimaryContainer
    if (sym !in MARKED) {
        Box(Modifier.size(size.dp).clip(CircleShape).background(bg), contentAlignment = Alignment.Center) {
            Text(sym.take(4), fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = fg, maxLines = 1)
        }
        return
    }
    Box(Modifier.size(size.dp), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size.dp)) {
            val k = this.size.width / 32f
            scale(k, k, pivot = Offset.Zero) {
                drawCircle(bg, 16f, Offset(16f, 16f))
                when (sym) {
                    "USDC", "EURC" -> drawPath(path("M11.6 7.6a9.6 9.6 0 0 0 0 16.8M20.4 7.6a9.6 9.6 0 0 1 0 16.8"), fg, style = Stroke(1.8f, cap = androidx.compose.ui.graphics.StrokeCap.Round))
                    "USDT" -> {
                        drawPath(path("M9 8.2h14v3.4h-5.3V24h-3.4V11.6H9z"), fg)
                        drawOval(fg, Offset(7.6f, 12.7f), Size(16.8f, 5.4f), style = Stroke(1.5f))
                    }
                    "WETH" -> {
                        drawCircle(fg.copy(alpha = 0.55f), 14.2f, Offset(16f, 16f), style = Stroke(1.6f))
                        drawPath(path("M16 6.2l5.9 9.8L16 19.5 10.1 16z"), fg)
                        drawPath(path("M16 20.9l5.9-3.6L16 25.8l-5.9-8.5z"), fg.copy(alpha = 0.8f))
                    }
                    "WBTC" -> {
                        drawCircle(fg, 14.6f, Offset(16f, 16f), style = Stroke(2f))
                        drawCircle(fg.copy(alpha = 0.55f), 11.6f, Offset(16f, 16f), style = Stroke(0.8f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2.2f))))
                    }
                    "ETH" -> {
                        drawPath(path("M16 6.2l5.9 9.8L16 19.5 10.1 16z"), fg)
                        drawPath(path("M16 20.9l5.9-3.6L16 25.8l-5.9-8.5z"), fg.copy(alpha = 0.8f))
                    }
                }
            }
        }
        val glyph = when (sym) { "USDC" -> "$"; "EURC" -> "€"; "WBTC" -> "₿"; else -> null }
        if (glyph != null) Text(glyph, fontSize = (size * 0.44f).sp, fontWeight = FontWeight.Bold, color = fg, modifier = Modifier.padding(top = 1.dp))
    }
}

private fun symOf(name: String): String = name.substringBefore(" ").trim()

@Composable
fun WalletPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = ui.wallet?.obj("shown")
    FaceOwns(ui, "wallet")
    val sw = s?.obj("swap")
    if (sw != null) {
        SwapPage(host, sw)
        return
    }
    val xc = s?.obj("cross")
    if (xc != null) {
        CrossPage(host, xc)
        return
    }
    Pull(ui.reading("wallet") || ui.reading("sync"), { host.step("refresh") }) {
        if (s == null || s.optString("state") != "ok") {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) { Loading() }
            return@Pull
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            s.text("write")?.let { Gap(8); Note(it, Sym.warning) }
            s.obj("fillSaid")?.let { Gap(8); SaidNote(it) }
            val b = s.obj("balance") ?: JSONObject()
            Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 20.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(b.optString("title"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Text(b.optString("sub"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    FilledTonalButton(onClick = { ui.receive = true }, modifier = Modifier.height(32.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 14.dp)) {
                        Icon(Sym.qrCode2, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(w("WlReceive"), fontSize = 13.sp)
                    }
                }
                Box(Modifier.padding(top = 4.dp)) { BigAmount("${b.optString("total")} USD", 36) }
                for (p in b.arr("perChain").objects()) Row(Modifier.fillMaxWidth().padding(top = 4.dp)) {
                    Text(p.optString("name"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                    Text("${p.optString("usd")} USD", fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                b.text("unpriced")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp)) }
            }
            s.obj("flows")?.let { FlowGroup(host, it, s.optString("litFlow")) }
            s.obj("purses")?.let { Section(it) {} }
            val per = b.arr("perChain").objects()
            for (c in s.arr("chains").objects()) {
                val fact = per.firstOrNull { it.optLong("chainId") == c.optLong("chainId") }
                Head(c.optString("name")) { fact?.let { Text("${it.optString("usd")} USD", fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.onSurfaceVariant) } }
                c.obj("section")?.let { Section(it) {} }
                val coins = c.arr("coins").objects()
                for (k in coins) {
                    val worth = k.obj("worth") ?: JSONObject()
                    CoinRow(k.optString("name"), worth.optString("text"), worth.optBoolean("unpriced"), k.optString("have"), !k.optBoolean("builtin", true), if (c.optBoolean("sendable")) ({ openSend(host, c.optLong("chainId"), k.optString("token")) }) else null)
                }
                c.obj("native")?.let { n ->
                    if (coins.isNotEmpty()) Gap(8)
                    if (n.has("unread")) Item(c.optString("nativeName"), sub = n.optString("unread"), lead = Sym.warning)
                    else CoinRow(c.optString("nativeName"), "", false, n.optString("have"), false, if (n.optBoolean("sendable")) ({ openSend(host, c.optLong("chainId"), "") }) else null)
                    c.text("unread")?.let { Item(it, lead = Sym.warning) }
                }
            }
            val formers = s.arr("formers").objects()
            if (formers.isNotEmpty()) {
                Head(w("WlFormerHead"))
                for (f in formers) {
                    Item(f.optString("head"), sub = f.optString("held"), lead = Sym.key, wrap = true, trailing = {
                        SmallKey(w("WlFormerMove"), s.optBoolean("formerBusy"), enabled = f.optBoolean("sendable")) { host.step("wl-former-move", "a" to f.optString("address"), "chain" to "${f.optLong("chainId")}", face = "wallet") }
                    })
                }
            }
            s.obj("said")?.takeIf { s.obj("sheet") == null }?.let { Gap(16); SaidNote(it) }
            Head(w("ExRows"))
            val txs = s.optJSONArray("txs")
            if (txs == null) s.obj("txsSection")?.let { Section(it) {} }
            else if (txs.length() == 0) Empty(w("HomeNone"))
            else {
                for (i in 0 until txs.length()) TxItem(host, txs.optJSONObject(i))
                if (s.optBoolean("txsMore")) Item(w("WlTxMore"), lead = Sym.schedule, onClick = { host.step("wl-txs", "open" to "true") }, trailing = { Chev() })
            }
            Gap(32)
        }
    }
    s?.obj("txsSheet")?.let { TxsSheet(host, it) }
    s?.obj("openTx")?.let { TxSheet(host, act, it) }
    s?.obj("sheet")?.let { SendSheet(host, act, it) }
    if (ui.receive) s?.obj("receive")?.let { ReceiveSheet(host, act, it, s.arr("chains").length()) }
    if (ui.findTx) s?.obj("more")?.obj("find")?.let { FindDialog(host, it) { ui.findTx = false } }
}

@Composable
private fun CoinRow(name: String, worth: String, unpriced: Boolean, have: String, custom: Boolean, onClick: (() -> Unit)?) {
    val c = MaterialTheme.colorScheme
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().height(if (worth.isNotEmpty() || custom) 72.dp else 64.dp).let { m -> if (onClick != null) m.then(Modifier.clickableRow(onClick)) else m }.padding(start = 16.dp, end = 24.dp),
    ) {
        TokenIcon(symOf(name), 40)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(name, fontSize = 16.sp, lineHeight = 24.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (worth.isNotEmpty() || custom) Row(verticalAlignment = Alignment.CenterVertically) {
                if (custom) Text(w("SetTokensCustom") + if (worth.isNotEmpty()) " · " else "", fontSize = 13.sp, lineHeight = 18.sp, color = c.onSurfaceVariant)
                if (worth.isNotEmpty()) Text(worth, fontSize = 14.sp, lineHeight = 20.sp, color = if (unpriced) LocalTones.current.warn else c.onSurfaceVariant)
            }
        }
        Selectable(Modifier.padding(start = 12.dp)) { Text(have, fontSize = 16.sp, lineHeight = 24.sp, fontFamily = FontFamily.Monospace) }
    }
}

private fun Modifier.clickableRow(f: () -> Unit): Modifier = this.clickable(onClick = f)

private fun openSend(host: Host, chain: Long, token: String) {
    host.ui.send.clear()
    host.step("wl-sheet", "open" to "true", "chain" to "$chain", "token" to token, face = "wallet:send")
    if (token.isEmpty()) host.step("wl-all", "token" to "", "to" to "", "chain" to "$chain", "fill" to "false")
}

@Composable
private fun TxSheet(host: Host, act: MainActivity, t: JSONObject) {
    BottomSheet({ host.step("wl-tx", "open" to "false") }, t.optString("title"), t.optString("at")) {
        val rows = t.arr("rows")
        for (i in 0 until rows.length()) {
            val p = rows.optJSONArray(i) ?: continue
            if (i == rows.length() - 1 && t.optString("shade").isNotEmpty()) {
                Column(Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
                    Text(p.optString(0), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    TagLine(listOf(p.optString(1) to t.optString("shade")), Modifier.padding(top = 2.dp))
                }
            } else SheetKv(p.optString(0), p.optString(1))
        }
        t.text("chain")?.let { SheetKv(w("SetChain"), it) }
        val mono = t.arr("mono")
        for (i in 0 until mono.length()) mono.optJSONArray(i)?.let { SheetKv(it.optString(0), it.optString(1), mono = true) }
        DetailFold(t.arr("detail"))
        Box(Modifier.padding(top = 20.dp)) {
            FilledTonalButton(onClick = { act.copy(t.optString("hash")) }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WlCopyHash"), fontSize = 16.sp) }
        }
    }
}

@Composable
private fun ReceiveSheet(host: Host, act: MainActivity, r: JSONObject, chains: Int) {
    BottomSheet({ host.ui.receive = false }, w("WlReceive")) {
        Qr(r.optString("code"), 208)
        Selectable(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) { Text(r.optString("address"), fontSize = 14.sp, lineHeight = 22.sp, fontFamily = FontFamily.Monospace, textAlign = androidx.compose.ui.text.style.TextAlign.Center, modifier = Modifier.fillMaxWidth()) }
        if (chains > 0) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center, modifier = Modifier.fillMaxWidth().padding(top = 10.dp)) {
            Icon(Sym.info, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(6.dp))
            Text(Words.fill("PhoneSameAddress", "$chains"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        SheetKeys(w("IdDoCopy"), {
            act.copy(r.optString("address"))
            host.step("wl-copy", "item" to "address")
        })
    }
}

private fun fieldOf(said: JSONObject?): String {
    if (said == null || !said.optBoolean("bad")) return ""
    val code = said.optString("detail").substringBefore(" ")
    return when {
        code.startsWith("E_P7_AMOUNT") || code.startsWith("E_P7_OVER") || code.startsWith("E_P7_DECIMALS") || code.startsWith("amount-") -> "amount"
        code.startsWith("E_VAULT_ADDRESS") -> "to"
        else -> ""
    }
}

@Composable
private fun SendSheet(host: Host, act: MainActivity, sh: JSONObject) {
    val ui = host.ui
    val f = ui.send
    val chain = "${sh.optLong("chainId")}"
    val token = sh.optString("token")
    val all = sh.obj("all")
    val busy = sh.optBoolean("busy")
    val said = ui.wallet?.obj("shown")?.obj("said")?.takeIf { it.optBoolean("bad") }
    var cleared by remember(said?.optString("detail")) { mutableStateOf("") }
    val field = fieldOf(said).takeIf { it != cleared } ?: ""
    LaunchedEffect(all?.optString("text")) {
        val t = all?.text("text") ?: return@LaunchedEffect
        if (all.optBoolean("fill") && t != f.filled) {
            f.amount = t
            f.filled = t
        }
    }
    FaceOwns(ui, "wallet:send")
    var picking by remember { mutableStateOf(false) }
    var from by remember { mutableStateOf("") }
    val coin = sh.optString("coin")
    BottomSheet({ if (!busy) host.step("wl-sheet", "open" to "false") }, lock = busy) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TokenIcon(symOf(coin), 24)
            Spacer(Modifier.width(8.dp))
            Text(sh.optString("title"), fontSize = 24.sp, lineHeight = 32.sp)
        }
        Text(sh.optString("sub"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp, bottom = 16.dp))
        OutlinedTextField(
            value = f.amount,
            onValueChange = { Touch.hit(); f.amount = it.trim(); if (field == "amount") cleared = "amount" },
            label = { Text(w("OrdersAmount")) },
            singleLine = true,
            isError = field == "amount",
            supportingText = if (field == "amount") ({ Text(said?.optString("head") ?: "") }) else null,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            suffix = { Text(coin) },
            trailingIcon = {
                TextButton(onClick = { host.step("wl-all", "token" to token, "to" to f.to.trim(), "chain" to chain) }, enabled = !sh.optBoolean("allBusy") && !busy) {
                    if (sh.optBoolean("allBusy")) { Spin(16); Spacer(Modifier.width(4.dp)) }
                    Text(w("WlMax"))
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = f.to,
            onValueChange = { Touch.hit(); f.to = it.trim(); from = ""; if (field == "to") cleared = "to" },
            label = { Text(w("WlTo")) },
            singleLine = true,
            isError = field == "to",
            supportingText = if (field == "to") ({ Text(said?.optString("head") ?: "") }) else if (from.isNotEmpty()) ({ Text(from) }) else null,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            trailingIcon = {
                Row {
                    TextButton(onClick = { act.pasted()?.let { f.to = it; from = "" } }) { Text(w("OrdersPaste")) }
                    sh.obj("picks")?.takeIf { p -> p.arr("book").length() + p.arr("seats").length() > 0 }?.let { TextButton(onClick = { picking = true }) { Text(it.optString("bookWord")) } }
                }
            },
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
        )
        SheetKvList(sh.arr("rows"))
        all?.text("said")?.let { Banner(all.optString("next"), Sym.info, "note", head = it, modifier = Modifier.padding(top = 12.dp)) }
        if (said != null && fieldOf(said).isEmpty()) Banner("", Sym.error, "bad", head = said.optString("head"), modifier = Modifier.padding(top = 12.dp))
        Trouble(ui.troubleOn("wallet:send"), inset = false)
        val ready = !busy && !sh.optBoolean("empty") && f.amount.isNotBlank() && f.to.isNotBlank()
        SheetKeys(w("WlSend"), { host.step("wl-send", "token" to token, "amount" to f.amount, "to" to f.to, "chain" to chain, face = "wallet:send") }, enabled = ready, busy = busy)
        if (busy) Busy(true, "DoingSend")
    }
    if (picking) sh.obj("picks")?.let { p -> PickSheet(p, { a, said -> f.to = a; from = said; picking = false }, { picking = false }) }
}

@Composable
fun QueuePage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = ui.queue?.obj("shown")
    FaceOwns(ui, "queue")
    if (s == null || s.optString("state") != "ok") {
        Loading()
        return
    }
    val open = s.obj("open")
    if (open != null) {
        QueueDirect(host, act, open)
        return
    }
    var q by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        SearchPill(q, { q = it }, s.optString("search"))
        for (b in s.arr("boxes").objects()) { Gap(8); Box2(b) }
        Gap(16)
        val rows = s.arr("rows").objects().filter { q.isBlank() || it.optString("find").lowercase().contains(q.trim().lowercase()) }
        if (rows.isEmpty()) Empty(if (s.optLong("count") == 0L) s.optString("empty") else s.optString("noMatch"))
        else for (r in rows) {
            Item(r.optString("title"), sub = r.optString("sub"), lead = Sym.hourglassTop, maxLines = 1, onClick = {
                if (r.optString("kind") == "direct") host.step("queue-direct-open", "tx" to r.optString("tx")) else host.step("home-order", "i" to r.optString("instance"))
            }, trailing = { Tag(r.optString("tag"), "grey") })
        }
        Gap(32)
    }
}

@Composable
private fun QueueDirect(host: Host, act: MainActivity, d: JSONObject) {
    val ui = host.ui
    FaceOwns(ui, "queue:direct")
    val checking = ui.flying("wallet-direct")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        PageHead(d.optString("title"), d.optString("chain"))
        Head(w("GoodsBasics"))
        val rows = d.arr("rows")
        for (i in 0 until rows.length()) {
            val p = rows.optJSONArray(i)
            val v = p.optString(1)
            Kv(p.optString(0), if (v.startsWith("0x")) short(v) else v, mono = v.startsWith("0x"), copy = v.takeIf { it.startsWith("0x") }, act = act)
        }
        d.optJSONArray("txs")?.takeIf { it.length() > 1 }?.let { t -> Fold(w("SetEvidence")) { for (i in 0 until t.length()) Kv("", t.optString(i), mono = true) } }
        Gap(16)
        if (d.optBoolean("lost")) {
            Item(d.optString("waiting"), sub = d.optString("waitingSub"), lead = Sym.error, wrap = true, trailing = {
                SmallKey(w("GoodsResend"), checking, enabled = d.optBoolean("checkable")) { host.step("queue-direct-resend", "tx" to d.optString("tx"), face = "queue:direct") }
            })
            if (d.text("explorer") != null) Item(w("OrdersExplorer"), lead = Sym.openInNew, onClick = { host.step("url-open", "k" to "direct-explorer", "a" to d.optString("tx")) })
        } else {
            Item(d.optString("waiting"), sub = d.optString("waitingSub"), lead = Sym.hourglassTop, wrap = true, trailing = {
                SmallKey(w("QueueDirectCheck"), checking, enabled = d.optBoolean("checkable")) { host.step("queue-direct-check", "tx" to d.optString("tx"), face = "queue:direct") }
            })
        }
        d.obj("said")?.let { x -> Banner(x.optString("text"), if (x.optString("tone") == "bad") Sym.error else if (x.optString("tone") == "wait") Sym.hourglassTop else Sym.checkCircle, when (x.optString("tone")) { "bad" -> "bad"; "wait" -> "note"; else -> "ok" }) }
        Trouble(ui.troubleOn("queue:direct"))
        Gap(16)
        Item(w("OrdersVoidKey"), lead = Sym.block, enabled = d.optBoolean("checkable") && !checking, onClick = { host.step("queue-direct-give-up", "tx" to d.optString("tx"), face = "queue:direct") })
        Gap(32)
    }
}

fun swapOpen(ui: Ui): Boolean = ui.wallet?.obj("shown")?.obj("swap") != null

fun swapBusy(ui: Ui): Boolean = ui.wallet?.obj("shown")?.obj("swap")?.optBoolean("busy") == true

@Composable
private fun FlowGroup(host: Host, f: JSONObject, lit: String) {
    Head(f.optString("title"))
    for (r in f.arr("rows").objects()) {
        val keys = r.arr("keys").objects()
        val lead = when (r.optString("mark")) {
            "busy" -> Sym.hourglassTop
            "ok" -> Sym.checkCircle
            else -> Sym.warning
        }
        val key = @Composable { k: JSONObject ->
            val go = { flowKey(host, k) }
            if (k.optBoolean("primary")) Button(onClick = go, enabled = k.optBoolean("lit")) { Text(k.optString("word")) }
            else TextButton(onClick = go, enabled = k.optBoolean("lit")) { Text(k.optString("word")) }
        }
        Item(r.optString("head"), sub = r.optString("sub"), lead = lead, wrap = true, subTint = if (r.optString("id") == lit) MaterialTheme.colorScheme.primary else null, trailing = if (keys.size == 1) ({ key(keys[0]) }) else null)
        if (keys.size > 1) Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 8.dp)) {
            for (k in keys) key(k)
        }
        r.text("whyLine")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 8.dp), textAlign = androidx.compose.ui.text.style.TextAlign.End) }
    }
}

@Composable
private fun FindDialog(host: Host, v: JSONObject, close: () -> Unit) {
    val chains = v.arr("chains").objects()
    var from by remember { mutableStateOf(v.optLong("from")) }
    var tx by remember { mutableStateOf("") }
    var asked by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    val busy = host.ui.flying("flows")
    val typed = tx.trim().lowercase()
    val found = v.obj("found")?.takeIf { it.optLong("chainId") == from && it.optString("tx") == typed }
    val shaped = typed.length == 66 && typed.startsWith("0x") && typed.drop(2).all { it.isDigit() || it in 'a'..'f' }
    LaunchedEffect(found, busy, asked) { if (asked && !busy && found?.text("flow") != null) close() }
    BottomSheet({ if (!busy) close() }, v.optString("title"), v.optString("sub"), lock = busy) {
        Box {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().height(56.dp).clickable(enabled = !busy) { menu = true }) {
                Text(v.optString("source"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                Text(chains.firstOrNull { it.optLong("chainId") == from }?.optString("name") ?: "", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            androidx.compose.material3.DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                for (c in chains) androidx.compose.material3.DropdownMenuItem(
                    text = { Column { Text(c.optString("name")); if (c.optString("sub").isNotEmpty()) Text(c.optString("sub"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) } },
                    trailingIcon = if (c.optLong("chainId") == from) ({ Icon(Sym.check, contentDescription = null) }) else null,
                    onClick = { menu = false; from = c.optLong("chainId"); asked = false },
                )
            }
        }
        val refused = if (asked) found?.text("refused") else null
        OutlinedTextField(value = tx, onValueChange = { tx = it; asked = false }, label = { Text(v.optString("txLabel")) }, placeholder = { Text("0x…") }, isError = refused != null, supportingText = refused?.let { { Text(it) } }, enabled = !busy, singleLine = true, textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace), modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
        SheetKeys(v.optString("go"), { asked = true; host.step("flow-list", "tx" to typed, "from-chain" to "$from", face = "wallet") }, enabled = shaped && !busy, busy = busy)
    }
}

private fun flowKey(host: Host, k: JSONObject) {
    val args = k.obj("args") ?: JSONObject()
    val pairs = args.keys().asSequence().map { it to args.optString(it) }.toList().toTypedArray()
    when (k.optString("act")) {
        "to-net" -> { host.go("settings"); host.section("network") }
        "swap-go-on" -> { host.ui.swapAmount = ""; host.ui.swapTake = true; host.step(k.optString("step"), *pairs, face = "wallet") }
        else -> host.step(k.optString("step"), *pairs, face = "wallet")
    }
}

fun crossOpen(ui: Ui): Boolean = ui.wallet?.obj("shown")?.obj("cross") != null

fun crossBusy(ui: Ui): Boolean = ui.wallet?.obj("shown")?.obj("cross")?.optBoolean("busy") == true

@Composable
fun CrossKey(host: Host) {
    val k = host.ui.wallet?.obj("shown")?.obj("crossKey") ?: return
    val lit = k.optBoolean("lit")
    IconButton(onClick = { if (lit) host.step("flow-deposit", "sheet" to "open", "entry" to "wallet", face = "wallet") else host.ui.say(k.optString("why")) }) {
        Icon(Sym.swapHoriz, contentDescription = k.optString("word"), tint = if (lit) LocalContentColor.current else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.38f))
    }
}

@Composable
private fun CrossPage(host: Host, v: JSONObject) {
    val busy = v.optBoolean("busy")
    val live = !busy
    val edit = { args: Array<Pair<String, String>> -> host.step("flow-deposit", "sheet" to "edit", *args, face = "wallet") }
    var amount by remember(v.optLong("from"), v.optLong("to"), v.obj("coin")?.optString("key")) { mutableStateOf(v.optString("amount")) }
    LaunchedEffect(v.optString("amount")) { if (v.optString("amount") != amount && v.optString("amount").isNotEmpty()) amount = v.optString("amount") }
    var pick by remember { mutableStateOf("") }
    val chains = v.arr("chains").objects()
    val coins = v.arr("coins").objects()
    val coin = v.obj("coin") ?: JSONObject()
    val main = v.obj("main") ?: JSONObject()
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Head(w("XSecCoin"))
            Row(verticalAlignment = Alignment.Top, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                OutlinedTextField(
                    value = amount,
                    onValueChange = { t -> amount = t.trim(); edit(arrayOf("amount" to amount)) },
                    label = { Text(w("OrdersAmount")) },
                    singleLine = true,
                    enabled = live,
                    supportingText = v.text("have")?.let { h -> { Text(h) } },
                    textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
                    keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal),
                    modifier = Modifier.weight(1f),
                )
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp).height(56.dp)) {
                    TextButton(onClick = { pick = "coin" }, enabled = live && coins.size > 1, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 8.dp)) {
                        TokenIcon(symOf(coin.optString("name")), 24)
                        Spacer(Modifier.width(6.dp))
                        Text(symOf(coin.optString("name")), fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Icon(Sym.expandMore, contentDescription = null)
                    }
                    TextButton(onClick = { v.text("all")?.let { amount = it }; edit(arrayOf("all" to "true")) }, enabled = live && v.text("all") != null) { Text(w("WlMax")) }
                }
            }
            Head(w("XSecRoute"))
            Box {
                Column {
                    Kv(w("FlowFrom"), v.optString("fromName"), chevron = true, onClick = { if (live) pick = "from" })
                    Kv(w("FlowTo"), v.optString("toName"), chevron = true, onClick = { if (live) pick = "to" })
                }
                androidx.compose.material3.FilledTonalIconButton(onClick = { edit(arrayOf("flip" to "true")) }, enabled = live, modifier = Modifier.align(Alignment.Center).size(40.dp)) { Icon(Sym.swapVert, contentDescription = w("WlFlip")) }
            }
            val boxed = v.text("boxed")
            if (boxed != null) Banner(boxed, Sym.info, "note", modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp))
            else {
                Head(w("XSecThis"))
                Column(Modifier.padding(horizontal = 16.dp)) { SheetKvList(v.arr("rows")) }
            }
            v.text("strip")?.let { st ->
                Banner(st, Sym.warning, "warn", modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp))
                if (v.has("ethIn") && !v.isNull("ethIn")) TextButton(onClick = {
                    host.step("flow-deposit", "sheet" to "close", face = "wallet")
                    host.go("settings"); host.section("network")
                    host.step("flow-deposit", "from-chain" to "${v.optLong("ethIn")}", "to-chain" to "${v.optLong("to")}", "send" to "false", "sheet" to "open")
                }, modifier = Modifier.padding(horizontal = 8.dp)) { Text(w("XBringEth")) }
            }
            Box(Modifier.padding(horizontal = 16.dp)) { EthWayKey(host, v.obj("ethWay")) }
            val routeNote = v.optString("routeNote").takeIf { v.has("routeNote") && !v.isNull("routeNote") && it.isNotEmpty() }
            if (routeNote != null) Text(routeNote, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 16.dp))
            if (v.optBoolean("ethLine")) TextButton(onClick = { host.step("flow-deposit", "sheet" to "close", face = "wallet"); host.go("settings"); host.section("network") }, modifier = Modifier.padding(horizontal = 8.dp)) { Text(w("XEthLine"), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            Trouble(host.ui.troubleOn("wallet"))
            Gap(16)
        }
        Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp)) {
            v.obj("foot")?.let { x -> Banner("", if (x.optBoolean("bad")) Sym.error else Sym.check, if (x.optBoolean("bad")) "bad" else "note", head = x.optString("text"), modifier = Modifier.padding(bottom = 8.dp)) }
            if (v.obj("foot") == null) v.text("note")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 8.dp)) }
            BusyButton(busy, { host.step("flow-deposit", "from-chain" to "${v.optLong("from")}", "to-chain" to "${v.optLong("to")}", "token" to coin.optString("key"), "amount" to amount.trim(), "send" to "true", face = "wallet") }, enabled = main.optBoolean("lit"), modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(main.optString("word"), fontSize = 16.sp) }
        }
    }
    when (pick) {
        "from", "to" -> {
            val on = v.optLong(pick)
            BottomSheet({ pick = "" }, w(if (pick == "from") "FlowFrom" else "FlowTo")) {
                for (c in chains) Item(c.optString("name"), sub = c.optString("sub"), onClick = {
                    val side = pick
                    pick = ""
                    if (c.optLong("chainId") != on) edit(arrayOf("$side-chain" to "${c.optLong("chainId")}"))
                }, trailing = { androidx.compose.material3.RadioButton(selected = c.optLong("chainId") == on, onClick = null) })
            }
        }
        "coin" -> BottomSheet({ pick = "" }, w("SetSecTokens")) {
            for (c in coins) Item(c.optString("name"), sub = c.text("have") ?: "", leading = { TokenIcon(symOf(c.optString("name")), 24) }, onClick = {
                pick = ""
                if (c.optString("key") != coin.optString("key")) edit(arrayOf("token" to c.optString("key")))
            }, trailing = { androidx.compose.material3.RadioButton(selected = c.optString("key") == coin.optString("key"), onClick = null) })
        }
    }
}

@Composable
private fun CoinKey(host: Host, coin: JSONObject, coins: List<JSONObject>, enabled: Boolean, pick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.width(120.dp).height(40.dp).clip(androidx.compose.foundation.shape.RoundedCornerShape(20.dp)).background(MaterialTheme.colorScheme.surface).clickable(enabled = enabled) { open = true }.padding(start = 6.dp, end = 8.dp),
        ) {
            TokenIcon(symOf(coin.optString("name")), 26)
            Spacer(Modifier.width(8.dp))
            Text(symOf(coin.optString("name")), fontSize = 15.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Icon(Sym.expandMore, contentDescription = null, modifier = Modifier.size(20.dp))
        }
        androidx.compose.material3.DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for (c in coins) androidx.compose.material3.DropdownMenuItem(
                text = { Text(c.optString("name")) },
                leadingIcon = { TokenIcon(symOf(c.optString("name")), 24) },
                trailingIcon = { Text(c.optString("have"), fontFamily = FontFamily.Monospace, fontSize = 13.sp) },
                onClick = { open = false; if (c.optString("key") != coin.optString("key")) pick(c.optString("key")) },
            )
        }
    }
}

@Composable
private fun Leg(label: String, said: String, main: @Composable () -> Unit, right: @Composable () -> Unit, under: (@Composable () -> Unit)? = null) {
    Column(Modifier.fillMaxWidth().clip(androidx.compose.foundation.shape.RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh).padding(16.dp)) {
        Row(Modifier.fillMaxWidth()) {
            Text(label, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
            Text(said, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) {
            Box(Modifier.weight(1f)) { main() }
            Spacer(Modifier.width(8.dp))
            right()
        }
        under?.let { Box(Modifier.fillMaxWidth().padding(top = 4.dp), contentAlignment = Alignment.CenterEnd) { it() } }
    }
}

@Composable
private fun SwapPage(host: Host, v: JSONObject) {
    val ui = host.ui
    val busy = v.optBoolean("busy")
    val chain = "${v.optLong("chainId")}"
    val pay = v.obj("pay") ?: JSONObject()
    val get = v.obj("get") ?: JSONObject()
    val coins = v.arr("coins").objects()
    val wrap = v.optBoolean("wrap")
    val form = { args: Array<Pair<String, String>> -> host.step("wl-swap-form", *args, face = "wallet") }
    LaunchedEffect(v.optString("amount")) {
        if (ui.swapTake) {
            ui.swapAmount = v.optString("amount")
            ui.swapTake = false
        }
    }
    val amountStyle = MaterialTheme.typography.headlineSmall.copy(fontFamily = FontFamily.Monospace)
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            v.text("sub")?.let { Text(it, fontSize = 13.sp, lineHeight = 18.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp)) }
            var chainOpen by remember { mutableStateOf(false) }
            Box {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().height(56.dp).clickable(enabled = !busy) { chainOpen = true }) {
                    Text(w("SetChain"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                    Text(v.optString("chainName"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                androidx.compose.material3.DropdownMenu(expanded = chainOpen, onDismissRequest = { chainOpen = false }) {
                    for (c in v.arr("chains").objects()) androidx.compose.material3.DropdownMenuItem(text = { Column { Text(c.optString("name")); if (c.optString("sub").isNotEmpty()) Text(c.optString("sub"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) } }, onClick = {
                        chainOpen = false
                        if ("${c.optLong("chainId")}" != chain) { ui.swapTake = true; form(arrayOf("chain" to "${c.optLong("chainId")}")) }
                    })
                }
            }
            Box {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Leg(w("WlKindPay"), pay.text("said") ?: "", {
                        androidx.compose.foundation.text.BasicTextField(
                            value = ui.swapAmount,
                            onValueChange = { Touch.hit(); ui.swapAmount = it.trim(); form(arrayOf("amount" to it.trim())) },
                            singleLine = true,
                            enabled = !busy,
                            textStyle = amountStyle.copy(color = MaterialTheme.colorScheme.onSurface),
                            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal),
                            cursorBrush = androidx.compose.ui.graphics.SolidColor(MaterialTheme.colorScheme.primary),
                            decorationBox = { inner -> Box { if (ui.swapAmount.isEmpty()) Text("0", style = amountStyle, color = MaterialTheme.colorScheme.onSurfaceVariant); inner() } },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }, { CoinKey(host, pay, v.arr("pays").objects(), !busy) { ui.swapTake = true; form(arrayOf("from-token" to it)) } }, {
                        TextButton(onClick = { ui.swapTake = true; form(arrayOf("all" to "true")) }, enabled = !busy && !v.optBoolean("all") && pay.text("have") != null, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 8.dp)) {
                            if (v.optBoolean("all")) { Spin(14); Spacer(Modifier.width(4.dp)) }
                            Text(w("WlMax"), fontSize = 13.sp)
                        }
                    })
                    Leg(w("WlGet"), get.text("said") ?: "", {
                        val out = v.optString("out")
                        Text(if (v.optBoolean("quoting") && out.isEmpty()) "…" else out.ifEmpty { "0" }, style = amountStyle, color = if (out.isEmpty()) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }, { CoinKey(host, get, coins, !busy) { form(arrayOf("to-token" to it)) } })
                }
                androidx.compose.material3.FilledTonalIconButton(
                    onClick = { ui.swapTake = true; form(arrayOf("flip" to "true")) },
                    enabled = !busy,
                    modifier = Modifier.align(Alignment.Center).size(44.dp),
                ) { Icon(Sym.swapVert, contentDescription = w("WlFlip")) }
            }
            v.obj("noMev")?.let { Banner(it.optString("text"), Sym.warning, "warn", modifier = Modifier.padding(top = 12.dp)) }
            if (!wrap) {
                val tiers = v.arr("slippages").let { a -> (0 until a.length()).map { a.optInt(it) } }
                val at = tiers.indexOf(v.optInt("slippage")).coerceAtLeast(0)
                var drag by remember(at, tiers.size) { mutableStateOf(at.toFloat()) }
                val pct = { i: Int -> tiers.getOrNull(i)?.let { "${it / 100.0}%" } ?: "" }
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(top = 16.dp)) {
                    Text(w("WlSlip"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                    Text(pct(drag.toInt()), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (tiers.size > 1) {
                    androidx.compose.material3.Slider(
                        value = drag,
                        onValueChange = { drag = it },
                        onValueChangeFinished = { val i = drag.toInt(); if (i != at) form(arrayOf("slippage-bps" to "${tiers[i]}")) },
                        valueRange = 0f..(tiers.size - 1).toFloat(),
                        steps = (tiers.size - 2).coerceAtLeast(0),
                        enabled = !busy,
                    )
                    Row(Modifier.fillMaxWidth()) {
                        Text(pct(0), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                        Text(pct(tiers.size - 1), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                var minsOpen by remember { mutableStateOf(false) }
                val mins = v.arr("deadlines").objects()
                Box {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().height(56.dp).clickable(enabled = !busy) { minsOpen = true }) {
                        Text(w("WlDeadline"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                        Text(mins.firstOrNull { it.optInt("mins") == v.optInt("deadline") }?.optString("word") ?: "", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    androidx.compose.material3.DropdownMenu(expanded = minsOpen, onDismissRequest = { minsOpen = false }) {
                        for (m in mins) androidx.compose.material3.DropdownMenuItem(text = { Text(m.optString("word")) }, onClick = { minsOpen = false; form(arrayOf("deadline-mins" to "${m.optInt("mins")}")) })
                    }
                }
            }
            v.obj("gasless")?.let { g ->
                Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(g.optString("word"), fontSize = 16.sp)
                        Text(g.optString("sub"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    androidx.compose.material3.Switch(checked = g.optBoolean("on"), onCheckedChange = { on -> form(arrayOf("gasless" to "$on")) }, enabled = !busy)
                }
                if (g.optBoolean("on")) {
                    Text(g.optString("say"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 4.dp))
                    for (r in g.arr("rows").objects()) SheetKv(r.optString("label"), r.optString("value"))
                    Text(g.optString("foot"), fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
                }
            }
            for (r in v.arr("rows").objects()) {
                if (r.optBoolean("warn")) Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(r.optString("label"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                    Text(r.optString("value"), fontSize = 14.sp, lineHeight = 20.sp, color = LocalTones.current.warn)
                } else SheetKv(r.optString("label"), r.optString("value"))
            }
            v.text("note")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp)) }
            v.obj("main")?.text("why")?.let { Banner(it, Sym.error, "bad", modifier = Modifier.padding(top = 12.dp)) }
            EthWayKey(host, v.obj("ethWay"), enabled = !busy)
            Trouble(ui.troubleOn("wallet"), inset = false)
            if (busy) Busy(true, if (wrap) "DoingWrap" else "DoingSwap")
            Gap(16)
        }
        val goArgs = { via: String? ->
            val a = mutableListOf("chain" to chain, "from-token" to pay.optString("key"), "to-token" to get.optString("key"), "amount" to v.optString("amount").trim())
            if (!wrap) {
                a += "slippage-bps" to "${v.optInt("slippage")}"
                a += "deadline-mins" to "${v.optInt("deadline")}"
                v.text("min")?.let { a += "min" to it }
                if (v.has("legs") && !v.isNull("legs")) a += "legs" to "${v.optInt("legs")}"
            }
            via?.let { a += "via" to it }
            if (v.obj("gasless")?.optBoolean("on") == true) {
                a.removeAll { it.first == "min" || it.first == "legs" || it.first == "deadline-mins" }
                a += "gasless" to "true"
            }
            a.toTypedArray()
        }
        val step = if (!wrap) "wl-swap" else if (pay.optString("key") == "native") "wl-wrap" else "wl-unwrap"
        val main = v.obj("main") ?: JSONObject()
        Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp)) {
            (v.text("half") ?: v.obj("said")?.takeIf { it.optBoolean("bad") }?.optString("head"))?.let { Banner("", Sym.error, "bad", head = it, modifier = Modifier.padding(bottom = 8.dp)) }
            val no = v.obj("noMev")
            if (no != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                androidx.compose.material3.OutlinedButton(onClick = {
                    no.text("url")?.let { ui.nodePrefill = v.optLong("chainId") to it }
                    form(arrayOf("open" to "false"))
                    host.go("settings")
                    host.section("network")
                }, modifier = Modifier.weight(1f).height(56.dp)) { Text(no.optString("addBack"), fontSize = 16.sp) }
                BusyButton(busy, { host.step(step, *goArgs("table"), face = "wallet") }, modifier = Modifier.weight(1f).height(56.dp)) { Text(no.optString("byTable"), fontSize = 16.sp) }
            }
            else BusyButton(busy, { host.step(step, *goArgs(null), face = "wallet") }, enabled = main.optBoolean("lit"), modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(main.optString("word"), fontSize = 16.sp) }
        }
    }
}

@Composable
private fun TxItem(host: Host, t: JSONObject) {
    Item(t.optString("title"), sub = t.optString("sub"), lead = Sym.northEast, maxLines = 1, onClick = { host.step("wl-tx", "hash" to t.optString("hash")) }, trailing = { Text(t.optString("amount"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurface) })
}

@Composable
private fun TxsSheet(host: Host, a: JSONObject) {
    val (from, to) = a.optString("from") to a.optString("to")
    BottomSheet({ host.step("wl-txs", "open" to "false") }, a.optString("title")) {
        var q by remember(a.optString("q")) { mutableStateOf(a.optString("q")) }
        SearchPill(q, {
            q = it
            host.step("wl-txs", "q" to it, "from" to from, "to" to to)
        }, a.optString("hint")) { RangeKey(from, to) { f, t -> host.step("wl-txs", "q" to q, "from" to f, "to" to t) } }
        Box(Modifier.padding(horizontal = 16.dp)) { RangeChip(from, to, a.optString("range")) { host.step("wl-txs", "q" to q, "from" to "", "to" to "") } }
        SaidNote(a.obj("said"))
        val rows = a.optJSONArray("rows")?.objects() ?: emptyList()
        if (rows.isEmpty()) Empty(w("HomeNone")) else for (r in rows) TxItem(host, r)
        Gap(16)
    }
}
