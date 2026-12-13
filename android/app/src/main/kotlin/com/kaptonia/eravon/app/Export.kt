package com.kaptonia.eravon.app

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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

@Composable
private fun KRows(rows: JSONArray) {
    for (r in rows.objects()) Kv(r.optString("k"), r.optString("v"), quiet = r.optBoolean("quiet"))
}

private fun written(done: JSONObject): List<File> = done.arr("files").let { a -> (0 until a.length()).map { File(a.optString(it)) } }

private fun handed(done: JSONObject): List<Pair<File, String>> = done.arr("hand").objects().map { File(it.optString("path")) to it.optString("mime") }

@Composable
fun ExportPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val s = ui.exports?.obj("shown")
    FaceOwns(ui, "export")
    if (s == null || s.optString("state") != "ok") {
        Loading()
        return
    }
    val picks = s.obj("picks") ?: JSONObject()
    val busy = s.optBoolean("busy") || ui.flying("export-run")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            val tabs = s.arr("tabs")
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp)) {
                for (i in 0 until tabs.length()) {
                    val p = tabs.optJSONArray(i)
                    SegmentedButton(selected = s.optString("tab") == p.optString(0), onClick = { host.step("ex-tab", "v" to p.optString(0)) }, shape = SegmentedButtonDefaults.itemShape(i, tabs.length())) { Text(p.optString(1)) }
                }
            }
            SaidNote(s.obj("said"))
            when {
                picks.has("empty") -> Empty(picks.optString("empty"))
                picks.has("box") -> Box2(picks.obj("box"))
                picks.optBoolean("loading") -> Loading()
                else -> {
                    Head(w("OrdersOrder"))
                    val sel = s.obj("sel")
                    Item(sel?.optString("head") ?: w("ExNoPick"), sub = sel?.optString("sub") ?: "", onClick = { ui.picker = true }, trailing = { Text(w(if (sel == null) "ExChoose" else "ExChange"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary) })
                    if (busy) Loading()
                    s.obj("done")?.takeIf { !busy }?.let { d ->
                        Gap(16)
                        d.obj("box")?.let { Box2(it) }
                        d.obj("body")?.let { b ->
                            Banner(b.optString("counts"), if (b.optBoolean("clean")) Sym.checkCircle else Sym.warning, if (b.optBoolean("clean")) "ok" else "bad", head = b.optString("title"))
                            Gap(8)
                            KRows(b.arr("rows"))
                            b.obj("chain")?.let { c ->
                                Kv(b.optString("chainWord"), c.optString("say"))
                                c.text("why")?.let { Item(it, wrap = true) }
                            }
                            for (x in b.arr("items").objects()) Item(x.optString("title"), sub = x.optString("detail"), wrap = true, trailing = { Tag(x.optString("say"), x.optString("shade")) })
                            b.text("selfcheck")?.let { Kv(w("TaskSelfCheck"), it) }
                            for (x in (0 until d.arr("faults").length()).map { d.arr("faults").optString(it) }) Note(x, Sym.warning, bad = true)
                            Gap(16)
                            Fold(d.optString("wroteWord")) { for (p in d.arr("pieces").objects()) Kv(p.optString("k"), p.optString("v"), mono = true) }
                        }
                    }
                }
            }
            Gap(24)
        }
        val done = s.obj("done")?.takeIf { it.has("body") && !busy }
        BotBar {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (done != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    SubKey(w("PhonePickFolder"), { storeDone(host, act, done) })
                    SubKey(w("PhoneShare"), { handed(done).ifEmpty { flat(written(done)).map { it to "application/octet-stream" } }.let { act.shareTyped(it) } }, icon = Sym.share)
                }
                Row { MainKey(w("IdExportGroup"), {
                    val dir = host.dirs.fresh(host.dirs.outbox)
                    host.step("ex-run", "dir" to dir.path, face = "export")
                }, enabled = s.optBoolean("runnable"), busy = busy) }
            }
        }
    }
    if (ui.picker) PickerSheet(host, s, picks)
}

private fun flat(files: List<File>): List<File> = files.flatMap { f -> if (f.isDirectory) f.walkTopDown().filter { it.isFile }.sortedBy { it.path }.toList() else listOf(f) }

private fun storeDone(host: Host, act: MainActivity, done: JSONObject) {
    val after = { ok: Boolean? -> if (ok == false) host.ui.say(w("LandIoSay"), bad = true) }
    val hand = handed(done)
    if (hand.isNotEmpty()) {
        act.storeTyped(hand, after)
        return
    }
    val files = written(done)
    val dir = files.singleOrNull()?.takeIf { it.isDirectory }
    if (dir != null) act.storeTree(dir, after) else act.storeFolder(files, after)
}

@Composable
private fun PickerSheet(host: Host, s: JSONObject, picks: JSONObject) {
    val ui = host.ui
    var q by remember { mutableStateOf(s.obj("filter")?.optString("q") ?: "") }
    var chosen by remember { mutableStateOf<JSONObject?>(null) }
    BottomSheet({ ui.picker = false }, w("ExChoose")) {
        val fl = s.obj("filter") ?: JSONObject()
        val (from, to) = fl.optString("from") to fl.optString("to")
        OutlinedTextField(value = q, onValueChange = { Touch.hit(); q = it; host.step("ex-search", "q" to it, "from" to from, "to" to to) }, leadingIcon = { Icon(Sym.search, contentDescription = null) }, trailingIcon = { RangeKey(from, to) { f, t -> host.step("ex-search", "q" to q, "from" to f, "to" to t) } }, placeholder = { Text(s.optString("search")) }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp))
        RangeChip(from, to, fl.optString("range")) { host.step("ex-search", "q" to q, "from" to "", "to" to "") }
        picks.text("searchSaid")?.let { Banner(it, Sym.info, "note", modifier = Modifier.padding(vertical = 8.dp)) }
        val rows = picks.arr("rows").objects()
        if (rows.isEmpty()) Empty(picks.optString("noMatch"))
        for (r in rows) {
            val ready = r.text("missing") == null
            val on = chosen?.let { it.optString("instance") == r.optString("instance") && it.optLong("chainId") == r.optLong("chainId") } ?: r.optBoolean("on")
            Item("${r.optString("no")} · ${r.optString("name")}", sub = listOfNotNull(r.optString("at"), r.text("missing")).joinToString(" · "), enabled = ready, onClick = { chosen = r }, trailing = { RadioButton(selected = on, onClick = null, enabled = ready) })
        }
        SheetKeys(w("ExPickKey"), {
            chosen?.let { c -> host.step("ex-pick", "instance" to c.optString("instance"), "chain" to "${c.optLong("chainId")}", face = "export") }
            ui.picker = false
        }, enabled = chosen != null)
    }
}

private val KIND_WORDS = listOf("dispatch", "pass", "audit-input", "other")

@Composable
fun ComplaintPage(host: Host, act: MainActivity, o: JSONObject) {
    val ui = host.ui
    val f = ui.complain
    val c = o.obj("complaint")
    FaceOwns(ui, "complaint")
    val writing = ui.flying("bo-complaint")
    val done = c?.obj("written")?.text("line")
    val written = c?.obj("written")?.text("file")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Trouble(ui.troubleOn("complaint"))
            if (c == null) {
                if (o.obj("said") == null) Loading() else { Gap(16); SaidNote(o.obj("said")) }
                return@Column
            }
            Kv(w("CpJudge"), short(c.optString("judge")), mono = true, copy = c.optString("judge"), act = act)
            c.text("toSaid")?.let { Gap(8); Note(it, Sym.warning, bad = true) }
            val guilds = c.arr("guilds").objects()
            if (guilds.size > 1 && done == null) {
                Head(w("CpTo"))
                for (g in guilds) Item(g.optString("name").ifEmpty { g.optString("short") }, sub = g.optString("short"), onClick = { f.guild = g.optString("address") }, trailing = { RadioButton(selected = f.guild == g.optString("address"), onClick = null) })
                if (f.guild.isEmpty()) { Gap(8); Note(w("CpPickGuild")) }
            }
            val g = if (guilds.size == 1) guilds[0] else guilds.firstOrNull { it.optString("address") == f.guild }
            g?.let { x ->
                Head(w("CpTo"))
                x.text("unread")?.let { Item(it, lead = Sym.warning, wrap = true) } ?: Kv(w("GoodsName"), x.optString("name"))
                x.text("home")?.let { h -> Item(w("CandsHome"), sub = h, trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) }, onClick = { host.step("url-open", "k" to "guild-home", "a" to x.optString("address")) }) }
                Kv(w("CandsPointer"), short(x.optString("pointer")), mono = true, copy = x.optString("pointer"), act = act)
                x.text("note")?.let { Prose(it) }
            }
            if (done != null) {
                Gap(8)
                Banner(done, Sym.checkCircle, "ok")
                return@Column
            }
            c.obj("written")?.text("refused")?.let { Gap(8); Note(it, Sym.error, bad = true) }
            OutlinedTextField(value = f.text, onValueChange = { Touch.hit(); f.text = it }, label = { Text(w("CpText")) }, minLines = 5, enabled = !writing, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 24.dp))
            Head(w("CpFiles"))
            if (f.files.isEmpty()) Item(w("CpFilesNone"), enabled = false)
            f.files.forEachIndexed { i, (kind, _, name) ->
                var open by remember { mutableStateOf(false) }
                val label = c.arr("kinds").objects().firstOrNull { it.optString("word") == kind }?.optString("label") ?: kind
                Box {
                    Item(name, sub = label, lead = Sym.description, onClick = { open = true }, trailing = { IconButton(onClick = { f.files = f.files.filterIndexed { j, _ -> j != i } }) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant) } })
                    DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                        for (k in c.arr("kinds").objects()) DropdownMenuItem(text = { Text(k.optString("label")) }, onClick = {
                            open = false
                            f.files = f.files.mapIndexed { j, t -> if (j == i) Triple(k.optString("word"), t.second, t.third) else t }
                        })
                    }
                }
            }
            AddRow(w("CpAddFile")) { act.pick { p -> if (p != null) f.files = f.files + Triple(KIND_WORDS.last(), p.file.path, p.name) } }
            Gap(24)
        }
        if (written != null) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(onClick = { act.store(File(written)) { ok -> if (ok == false) ui.say(w("LandIoSay"), bad = true) } }, modifier = Modifier.weight(1f).height(56.dp)) { Text(w("ExSaveTo"), fontSize = 16.sp) }
                    OutlinedButton(onClick = { act.share(listOf(File(written))) }, modifier = Modifier.weight(1f).height(56.dp)) { Text(w("PhoneShare"), fontSize = 16.sp) }
                }
                TextButton(onClick = { f.clear() }, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(w("WizFinish"), fontSize = 16.sp) }
            }
        } else if (c != null) {
            val guilds = c.arr("guilds").objects()
            val ready = guilds.isNotEmpty() && f.text.isNotBlank() && (guilds.size == 1 || f.guild.isNotEmpty())
            BotBar {
                MainKey(w("CpWrite"), {
                    val dir = host.dirs.fresh(host.dirs.outbox)
                    host.step("complaint-write", "text" to f.text, "dir" to dir.path, "files" to f.files.joinToString("\n") { "${it.first}:${it.second}" }, "guild" to f.guild, face = "complaint")
                }, enabled = ready, busy = writing)
            }
        }
    }
}
