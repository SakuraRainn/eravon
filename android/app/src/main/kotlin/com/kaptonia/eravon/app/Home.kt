package com.kaptonia.eravon.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

val NOTE_ICON = mapOf(
    "confirm" to Sym.taskAlt, "disputed" to Sym.gavel, "offer" to Sym.handshake, "redraw" to Sym.autorenew, "pay" to Sym.payments,
    "deploy" to Sym.hourglassTop, "expire" to Sym.undo, "owed" to Sym.download, "unread" to Sym.cloudOff,
)

@Composable
fun PageState(host: Host, shown: JSONObject?): Boolean {
    val ui = host.ui
    when (shown?.optString("state")) {
        "ready" -> return false
        "noKey", "noHome" -> {
            val say = shown.obj("stateSay") ?: JSONObject()
            Column(Modifier.fillMaxWidth().padding(top = 88.dp, start = 32.dp, end = 32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(say.optString("head"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
                Spacer(Modifier.height(20.dp))
                FilledTonalButton(onClick = {
                    if (shown.optString("state") == "noKey") {
                        ui.wiz.open = true
                        host.wizardUp("key")
                    } else {
                        host.go("settings")
                        host.step("set-section", "s" to "data")
                    }
                }) { Text(say.optString("go")) }
            }
        }
        "locked" -> {
            Gap(8)
            Banner(shown.obj("stateSay")?.optString("head") ?: "", Sym.lock)
        }
        else -> Loading()
    }
    return true
}

@Composable
fun NoteRow(host: Host, n: JSONObject, full: Boolean) {
    val kind = n.optString("kind")
    val go = n.obj("go")
    Row(
        verticalAlignment = Alignment.Top,
        modifier = Modifier.fillMaxWidth().let { m -> if (go != null) m.clickable { noteGo(host, go) } else m }.padding(start = 16.dp, end = 24.dp, top = 12.dp, bottom = 20.dp),
    ) {
        Icon(NOTE_ICON[kind] ?: Sym.info, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp).width(24.dp))
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(n.optString("line"), fontSize = 14.sp, lineHeight = 20.sp)
            if (n.optString("sub").isNotEmpty()) Text(n.optString("sub"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (full && !n.optBoolean("keeps")) TextButton(onClick = { host.step("note-handle", "key" to n.optString("key")) }, modifier = Modifier.padding(start = 8.dp)) { Text(w("HomeHandle")) }
    }
}

fun noteGo(host: Host, g: JSONObject) {
    when (g.optString("to")) {
        "order" -> host.step("home-order", "i" to g.optString("instance"))
        "wallet" -> host.step("page", "to" to "wallet", "flow" to g.optString("flow"))
        "identity" -> { host.family(JSONObject().put("do", "SwitchIdentity").put("id", g.optString("identity")), "home"); host.go("home") }
    }
}

@Composable
fun ActivitySection(host: Host, a: JSONObject?) {
    val ui = host.ui
    Head(w("HomeActivity"))
    Section(a?.obj("section")) {
        val rows = a?.arr("rows")?.objects() ?: emptyList()
        if (rows.isEmpty()) {
            Empty(w("HomeNone"))
        } else {
            for (r in rows) ActItem(ui, r)
            if (a?.optBoolean("more") == true) Item(w("HomeActsMore"), lead = Sym.schedule, onClick = {
                ui.actsPage = true
                host.step("home-acts", "open" to "true")
            }, trailing = { Chev() })
        }
    }
    ActSheet(host)
}

@Composable
fun ActItem(ui: Ui, r: JSONObject) {
    val bad = r.optBoolean("bad")
    Item(
        r.optString("line"),
        lead = if (bad) Sym.error else Sym.check,
        onClick = if (!bad && r.optString("tx").isNotEmpty()) ({ ui.actSel = r }) else null,
        tv = r.optString("at"),
        wrap = bad,
    )
}

@Composable
fun ActsPage(host: Host) {
    val ui = host.ui
    val a = ui.home?.obj("shown")?.obj("acts") ?: JSONObject()
    val (from, to) = a.optString("from") to a.optString("to")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        var q by remember(a.optString("q")) { mutableStateOf(a.optString("q")) }
        SearchPill(q, {
            q = it
            host.step("home-acts", "q" to it, "from" to from, "to" to to)
        }, w("HomeActsHint")) { RangeKey(from, to) { f, t -> host.step("home-acts", "q" to q, "from" to f, "to" to t) } }
        Box(Modifier.padding(horizontal = 16.dp)) { RangeChip(from, to, a.optString("range")) { host.step("home-acts", "q" to q, "from" to "", "to" to "") } }
        SaidNote(a.obj("said"))
        Gap(8)
        val rows = a.optJSONArray("rows")?.objects() ?: emptyList()
        if (rows.isEmpty()) Empty(w("HomeActsNone")) else for (r in rows) ActItem(ui, r)
        Gap(32)
    }
    ActSheet(host)
}

@Composable
fun ActSheet(host: Host) {
    val ui = host.ui
    ui.actSel?.let { sel ->
        AlertDialog(
            onDismissRequest = { ui.actSel = null },
            modifier = Modifier.touches(),
            title = { Text(w("HomeActivity")) },
            text = {
                Column {
                    if (sel.optString("order").isNotEmpty()) SheetKv(w("OrdersColNo"), sel.optString("order"))
                    SheetKv(w("BoEvent"), sel.optString("line"))
                    if (sel.optString("minute").isNotEmpty()) SheetKv(w("WlColTime"), sel.optString("minute"))
                    SheetKv(w("WlHash"), sel.optString("tx"), mono = true)
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    host.activity?.copy(sel.optString("tx"))
                    ui.actSel = null
                }) { Text(w("WlCopyHash")) }
            },
            dismissButton = { TextButton(onClick = { ui.actSel = null }) { Text(w("ToastClose")) } },
        )
    }
}

@Composable
fun HomePage(host: Host) {
    val ui = host.ui
    val s = ui.home?.obj("shown")
    FaceOwns(ui, "home")
    Pull(ui.reading("bhome") || ui.reading("sync"), { host.step("refresh") }) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            if (PageState(host, s)) return@Column
            s!!
            Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 20.dp)) {
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable { host.go("wallet") }.padding(vertical = 4.dp)) {
                    Text(s.optString("balanceTitle"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    for (p in 0 until s.arr("balance").length()) {
                        val pair = s.arr("balance").optJSONArray(p) ?: continue
                        Row(verticalAlignment = Alignment.Bottom, modifier = Modifier.padding(top = 4.dp)) {
                            Text(pair.optString(0), fontSize = 36.sp, lineHeight = 44.sp)
                            Spacer(Modifier.width(8.dp))
                            Text(pair.optString(1), fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 4.dp))
                        }
                    }
                    s.text("balanceSub")?.takeIf { it.isNotEmpty() }?.let { Text(it, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                }
                Row(Modifier.fillMaxWidth().padding(top = 16.dp)) {
                    for ((key, title, tab) in listOf(Triple("active", "OrdersActive", "active"), Triple("done", "Done", "done"))) {
                        val c = s.obj(key) ?: JSONObject()
                        Column(Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).clickable { host.step("page", "to" to "orders", "tab" to tab) }.padding(vertical = 8.dp, horizontal = 4.dp)) {
                            Row(verticalAlignment = Alignment.Bottom) {
                                Text(c.optString("figure"), fontSize = 22.sp, lineHeight = 28.sp)
                                Spacer(Modifier.width(8.dp))
                                Text(w(title), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            Text(c.optString("sub"), fontSize = 12.sp, lineHeight = 16.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, color = if (c.optBoolean("short")) LocalTones.current.warn else MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
            val notes = s.obj("notes")
            val rows = listedNotes(s)
            Head(w("PhoneTodo")) {
                if (rows.isNotEmpty()) Text(Words.fill("PhoneAllN", "${rows.size}"), fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.clickable { host.go("alerts") })
            }
            Section(notes?.obj("section")) {
                if (rows.isEmpty()) Empty(w("AlertsNone")) else for (r in rows.take(3)) NoteRow(host, r, false)
            }
            val orders = s.arr("orders").objects()
            Head(w("NavOrders"))
            if (orders.isEmpty()) Empty(w("HomeNone")) else for (o in orders) OrderLine(host, o, home = true)
            ActivitySection(host, s.obj("activity"))
            Spacer(Modifier.height(88.dp))
        }
    }
}

@Composable
fun OrderLine(host: Host, o: JSONObject, home: Boolean) {
    val sub = if (home) listOf(o.optString("deadline"), o.optString("turn")).filter { it.isNotEmpty() }.joinToString(" · ")
    else listOf(o.optString("number"), listOf(o.optString("seller"), o.optString("deadline")).filter { it.isNotEmpty() }.joinToString(" · ")).filter { it.isNotEmpty() }.joinToString("\n")
    val name = o.optString("name") + if (home && o.optBoolean("readOnly")) " · ${w("BoReadOnly")}" else ""
    Item(
        name,
        sub = sub,
        maxLines = 1,
        onClick = { if (home) host.step("home-order", "i" to o.optString("instance")) else host.step("bo-open", "instance" to o.optString("instance")) },
        trailing = {
            Column(Modifier.widthIn(max = 160.dp), horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(o.obj("amount")?.optString("shown") ?: "", fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.End)
                Tag(o.optString("say"), o.optString("shade"))
            }
        },
    )
}

fun listedNotes(shown: JSONObject?): List<JSONObject> = shown?.obj("notes")?.arr("rows")?.objects() ?: emptyList()

@Composable
fun AlertsPage(host: Host) {
    val ui = host.ui
    val s = ui.home?.obj("shown")
    FaceOwns(ui, "alerts")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        if (PageState(host, s)) return@Column
        val notes = s!!.obj("notes")
        val rows = listedNotes(s)
        Gap(8)
        Section(notes?.obj("section")) {
            if (rows.isEmpty()) Empty(w("AlertsNone")) else for (r in rows) NoteRow(host, r, true)
        }
        Gap(32)
    }
}
