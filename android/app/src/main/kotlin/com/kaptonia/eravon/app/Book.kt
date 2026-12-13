package com.kaptonia.eravon.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

class BookUi {
    var mode by mutableStateOf("")
    var to by mutableStateOf("")
    var label by mutableStateOf("")
    var was by mutableStateOf("")
    var sheet by mutableStateOf<JSONObject?>(null)
    var deleting by mutableStateOf(false)
    var tried by mutableStateOf(false)
    var q by mutableStateOf("")

    fun open(m: String, address: String = "") {
        mode = m
        to = ""
        label = ""
        was = address
        tried = false
        sheet = null
    }

    fun close() {
        mode = ""
        tried = false
    }
}

private fun bookOf(ui: Ui): JSONObject? = ui.addrbook?.obj("shown")?.obj("book")

private fun badOn(ui: Ui, field: String): String? = bookOf(ui)?.obj("bad")?.takeIf { ui.book.tried && it.optString("field") == field }?.optString("said")

@Composable
fun AddrbookPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val b = ui.book
    val s = ui.addrbook?.obj("shown")
    FaceOwns(ui, "addrbook")
    if (b.mode == "add" || b.mode == "readdress") {
        BookForm(host, act)
        return
    }
    if (s == null || s.optString("state") != "ready") {
        Loading()
        return
    }
    val book = s.obj("book") ?: JSONObject()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        SearchPill(b.q, { b.q = it; host.step("book-list", "q" to it) }, w("BookSearchHint"))
        Gap(8)
        AddRow(w("BookAdd")) { b.open("add") }
        val entries = book.optJSONArray("entries")
        when {
            entries == null -> book.obj("entries")?.let { Note(it.optString("detail"), Sym.error, bad = true) } ?: Loading()
            entries.length() == 0 -> Empty(w(if (b.q.isBlank()) "HomeNone" else "OrdersNoHit"))
            else -> for (e in entries.objects()) {
                val orders = e.arr("orders").objects()
                val sub = (listOf(short(e.optString("address"))) + if (b.q.isBlank()) emptyList() else orders.map { it.optString("number") }).joinToString("\n")
                Item(e.optString("label").ifEmpty { w("OrdersNoLabel") }, sub = sub, wrap = true, onClick = { b.sheet = e; b.label = e.optString("label"); b.tried = false }, trailing = { Chev() })
            }
        }
    }
    b.sheet?.let { BookSheet(host, act, it) }
}

@Composable
private fun BookSheet(host: Host, act: MainActivity, e: JSONObject) {
    val ui = host.ui
    val b = ui.book
    val address = e.optString("address")
    val busy = ui.flying("addrbook")
    val close = { b.sheet = null; b.deleting = false }
    BottomSheet(close, title = e.optString("label").ifEmpty { w("OrdersNoLabel") }) {
        SheetKv(w("Address"), address, mono = true)
        Item(w("IdDoCopy"), lead = Sym.contentCopy, onClick = { act.copy(address) })
        Line(w("BookColName"), b.label, { b.label = it }, hint = if (b.label.isBlank()) w("ErrECANDSLABEL") else badOn(ui, "label"))
        Row(Modifier.fillMaxWidth().padding(top = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = close) { Text(w("CfBack")) }
            androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
            TextButton(onClick = { b.deleting = true }, enabled = !busy) { Text(w("SetRemove")) }
            TextButton(onClick = { b.open("readdress", address) }, enabled = !busy) { Text(w("SetCoChange")) }
            androidx.compose.material3.Button(onClick = {
                b.tried = true
                host.step("book-rename", "to" to address, "label" to b.label.trim(), face = "addrbook") { if (it.optBoolean("ok")) close() }
            }, enabled = !busy && b.label.isNotBlank() && b.label.trim() != e.optString("label")) { Text(w("ReadNetSave")) }
        }
    }
    if (b.deleting) AlertDialog(
        onDismissRequest = { b.deleting = false },
        title = { Text(w("BookDeleteTitle")) },
        text = { Text(w("GoodsDeleteSub")) },
        confirmButton = { TextButton(onClick = { host.step("book-remove", "to" to address, face = "addrbook") { if (it.optBoolean("ok")) close() } }) { Text(w("SetRemove")) } },
        dismissButton = { TextButton(onClick = { b.deleting = false }) { Text(w("CfBack")) } },
    )
}

@Composable
private fun BookForm(host: Host, act: MainActivity) {
    val ui = host.ui
    val b = ui.book
    val busy = ui.flying("addrbook")
    val adding = b.mode == "add"
    val addressBad = badOn(ui, "address")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
        PageHead(w(if (adding) "BookAdd" else "SetCoChange"), sub = if (adding) "" else short(b.was))
        if (!adding) Note(w("BookReaddressNote"))
        OutlinedTextField(
            value = b.to,
            onValueChange = { Touch.hit(); b.to = it.trim() },
            label = { Text(w("Address")) },
            singleLine = true,
            isError = addressBad != null,
            supportingText = if (addressBad != null) ({ Text(addressBad) }) else null,
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            trailingIcon = { TextButton(onClick = { act.pasted()?.let { b.to = it } }) { Text(w("OrdersPaste")) } },
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
        )
        if (adding) Line(w("BookColName"), b.label, { b.label = it }, hint = badOn(ui, "label"), modifier = Modifier.padding(top = 12.dp))
        val ready = !busy && b.to.isNotBlank() && (!adding || b.label.isNotBlank())
        SheetKeys(w("ReadNetSave"), {
            b.tried = true
            val done = { r: JSONObject -> if (r.optBoolean("ok")) b.close() }
            if (adding) host.step("book-add", "to" to b.to, "label" to b.label.trim(), face = "addrbook", done = done)
            else host.step("book-readdress", "was" to b.was, "to" to b.to, face = "addrbook", done = done)
        }, enabled = ready, busy = busy, back = w("CfBack"), onBack = { b.close() })
    }
}

@Composable
fun PickSheet(picks: JSONObject, onPick: (String, String) -> Unit, onClose: () -> Unit) {
    BottomSheet(onClose, title = w("WlPickTo")) {
        for ((seg, word, from) in listOf(Triple("seats", "seatsWord", "WlFromSeat"), Triple("book", "bookWord", "WlFromBook"))) {
            val rows = picks.arr(seg).objects()
            if (rows.isEmpty()) continue
            Text(picks.optString(word), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp, bottom = 4.dp))
            for (r in rows) {
                val label = r.optString("label")
                Item(label, sub = short(r.optString("address")), onClick = { onPick(r.optString("address"), Words.fill(from, label)) })
            }
        }
    }
}

@Composable
fun PartyRow(host: Host, act: MainActivity, title: String, address: String, label: String, instance: String) {
    val ui = host.ui
    var open by remember { mutableStateOf(false) }
    var typed by remember(label) { mutableStateOf(label) }
    Row(Modifier.fillMaxWidth().clickable(enabled = address.isNotEmpty()) { typed = label; open = true }.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
        Column(horizontalAlignment = Alignment.End, modifier = Modifier.padding(start = 16.dp)) {
            Text(label.ifEmpty { w("OrdersNoLabel") }, fontSize = 14.sp, lineHeight = 20.sp, color = if (label.isEmpty()) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface)
            Text(if (address.isEmpty()) "·" else short(address), fontSize = 12.sp, lineHeight = 16.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.clickable(enabled = address.isNotEmpty()) { act.copy(address) })
        }
        if (address.isNotEmpty()) Chev()
    }
    if (open) {
        val busy = ui.flying("order")
        BottomSheet({ open = false }, title = title) {
            SheetKv(w("Address"), address, mono = true)
            Item(w("IdDoCopy"), lead = Sym.contentCopy, onClick = { act.copy(address) })
            Line(w("BookColName"), typed, { typed = it }, hint = w(if (typed.isBlank() && label.isNotEmpty()) "BookWillRemove" else if (label.isEmpty()) "BookWillSave" else "BookInBook"))
            SheetKeys(w("ReadNetSave"), { host.step("order-label", "instance" to instance, "label" to typed.trim(), face = "order") { if (it.optBoolean("ok")) open = false } }, enabled = !busy && typed.trim() != label, busy = busy)
        }
    }
}

@Composable
fun NumberSheet(host: Host, act: MainActivity, b: JSONObject, onClose: () -> Unit) {
    BottomSheet(onClose, title = w("OrdersColNo"), sub = b.optString("number")) {
        SheetKv(w("SetChain"), b.optString("chain"))
        SheetKv(w("Address"), b.optString("instance"), mono = true)
        Item(w("OrdersCopyWhole"), lead = Sym.contentCopy, onClick = { act.copy(b.optString("instance")) })
        if (b.text("explorer") != null) Item(w("OrdersExplorer"), lead = Sym.openInNew, onClick = { host.step("url-open", "k" to "order-explorer") })
    }
}
