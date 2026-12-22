package com.kaptonia.eravon.app

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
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
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

private val SECTION_ICON = mapOf("security" to Sym.fingerprint, "network" to Sym.dns, "tokens" to Sym.toll, "addrbook" to Sym.contacts, "notify" to Sym.notifications, "data" to Sym.database, "general" to Sym.translate, "look" to Sym.palette, "about" to Sym.info)

fun settingsWord(id: String): String = when (id) {
    "network" -> w("SetNetwork")
    "tokens" -> w("SetSecTokens")
    "notify" -> w("SetSecMessages")
    "data" -> w("SetSecData")
    "general" -> w("SetSecGeneral")
    "look" -> w("SetAppearance")
    "about" -> w("PageAbout")
    else -> w("SetKeys")
}

private fun rows(ui: Ui): JSONObject = ui.settings?.obj("settings") ?: JSONObject()

private fun shownSet(ui: Ui): JSONObject = ui.settings?.obj("shown") ?: JSONObject()

private fun current(ui: Ui): JSONObject? = shownSet(ui).obj("identities")?.arr("rows")?.objects()?.firstOrNull { it.optBoolean("current") }

fun avatarFile(host: Host, id: String): File = File(host.dirs.avatars, id.replace(Regex("[^A-Za-z0-9_-]"), "_"))

@Composable
fun Avatar(host: Host, id: String, size: Int) {
    val f = avatarFile(host, id)
    val bmp = remember(id, f.lastModified(), host.ui.avatarGen) { if (f.isFile) BitmapFactory.decodeFile(f.path) else null }
    Box(Modifier.size(size.dp).clip(CircleShape).background(MaterialTheme.colorScheme.primaryContainer), contentAlignment = Alignment.Center) {
        if (bmp != null) Image(bmp.asImageBitmap(), contentDescription = null, contentScale = ContentScale.Crop, modifier = Modifier.size(size.dp))
        else Icon(Sym.key, contentDescription = null, modifier = Modifier.size((size * 0.47f).dp), tint = MaterialTheme.colorScheme.onPrimaryContainer)
    }
}

@Composable
fun SettingsPage(host: Host, act: MainActivity) {
    val ui = host.ui
    FaceOwns(ui, "settings")
    if (ui.licences) {
        Licences()
        return
    }
    if (ui.proxyPage) {
        ProxyPage(host)
        return
    }
    if (ui.wordsPage.isNotEmpty()) {
        WordsPage(host)
        return
    }
    val at = settingsAt(ui)
    val page = @Composable {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            Trouble(ui.troubleOn("settings"))
            StripNote(ui)
            when (at) {
                "identity" -> IdentityPage(host, act)
                "network" -> NetworkPage(host)
                "tokens" -> TokensPage(host)
                "notify" -> NotifyPage(host, act)
                "data" -> DataPage(host, act)
                "general" -> GeneralPage(host)
                "look" -> LookPage(host)
                "about" -> AboutPage(host)
                else -> SettingsHome(host)
            }
            if (at != "home") Gap(32)
        }
    }
    if (at == "network") Pull(ui.reading("settings") || ui.reading("sync"), { host.step("refresh") }) { page() } else page()
    Dialogs(host, act)
}

@Composable
private fun SettingsHome(host: Host) {
    val ui = host.ui
    val me = current(ui)
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clickable { host.section("identity") }.padding(start = 16.dp, end = 24.dp, top = 8.dp, bottom = 8.dp)) {
        Avatar(host, me?.optString("id") ?: "", 56)
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(me?.optString("name") ?: "", fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(listOfNotNull(ui.vault?.text("anchor")?.let { short(it) }, me?.optString("sub")).joinToString(" · "), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Chev()
    }
    for (g in shownSet(ui).arr("sections").let { a -> (0 until a.length()).mapNotNull { a.optJSONArray(it) } }) {
        Gap(16)
        for (i in 0 until g.length()) {
            val s = g.optJSONObject(i)
            val id = s.optString("id")
            Item(s.optString("label"), lead = SECTION_ICON[id], onClick = { when (id) { "security" -> ui.security = true; "addrbook" -> host.go("addrbook"); else -> host.section(id) } }, trailing = { Chev() }, maxLines = 1, dense = true)
        }
    }
    Item(w("NavLock"), lead = Sym.lock, onClick = { host.family(JSONObject().put("do", "Lock"), "settings") }, dense = true)
}

@Composable
private fun IdentityPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val me = current(ui) ?: run { Loading(); return }
    val ids = shownSet(ui).obj("identities") ?: JSONObject()
    val anchor = ui.vault?.text("anchor")
    Column(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.clip(CircleShape).clickable { ui.avatarSheet = true }) { Avatar(host, me.optString("id"), 72) }
        Text(me.optString("name"), fontSize = 22.sp, lineHeight = 28.sp, modifier = Modifier.padding(top = 12.dp))
        Text(me.optString("sub"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 16.dp, bottom = 8.dp)) {
            if (anchor != null) FilledTonalButton(onClick = { act.copy(anchor) }) { Text(w("IdDoCopy")) }
            OutlinedButton(onClick = { ui.dialog = "rename" }) { Text(w("IdDoRenameGo")) }
        }
    }
    Gap(16)
    anchor?.let { Kv(w("IdAddress"), short(it), mono = true, copy = it, act = act) }
    Kv(w("IdBackupState"), me.optString("backed"), quiet = !me.optBoolean("backedOk"))
    Head(w("IdExportGroup"))
    Item(w("IdWordsTitle"), sub = if (me.optBoolean("words")) "" else w("IdNoWordsHint"), lead = Sym.visibility, enabled = me.optBoolean("words"), onClick = { ui.dialog = "reveal" })
    Item(w("IdDoBackupGo"), lead = Sym.download, onClick = { ui.key.clear(); ui.key.open = true })
    Head(w("IdGroup"))
    Item(w("IdPrimaryTag"), lead = Sym.star, tv = if (me.optBoolean("primary")) w("IdPrimaryThis") else ids.optString("primaryName"))
    if (!me.optBoolean("primary")) Item(w("PrimaryTitle"), lead = Sym.star, onClick = { ui.dialog = "primary" })
    Item(w("IdSwitchTitle"), sub = ids.optString("countWord"), lead = Sym.swapHoriz, enabled = ids.optLong("count") > 1, onClick = { ui.dialog = "switch" })
    Item(w("IdNewTitle"), lead = Sym.personAdd, onClick = { openNew(host) })
    Item(w("IdImportTitle"), lead = Sym.uploadFile, onClick = { ui.wiz.importWords = List(12) { "" }; ui.newLabel = ""; ui.newTest = testHome(ui); ui.wordsPage = "import" })
    Item(w("IdRotate"), lead = Sym.autorenew, enabled = !ui.flying("settings-rotate"), onClick = { host.step("set-rotate", face = "settings") }, trailing = { if (ui.flying("settings-rotate")) Spin() })
    Gap(16)
    Fold(w("ToastDetail")) { KvList(ids.optJSONArray("details"), mono = true) }
    Gap(16)
    Item(w("IdDoDeleteGo"), lead = Sym.delete, danger = true, onClick = { ui.dialog = if (me.optBoolean("primary")) "primaryDelete" else "delete" })
    if (shownSet(ui).obj("rotate")?.optBoolean("open") == true) RotateSheet(host)
    if (ui.key.open) KeySheet(host)
    if (ui.avatarSheet) AvatarSheet(host, act, me.optString("id"))
}

@Composable
private fun RotateSheet(host: Host) {
    val ui = host.ui
    val r = shownSet(ui).obj("rotate") ?: return
    val busy = r.optBoolean("busy") || ui.flying("settings-rotate-go")
    val keep = r.optBoolean("keep")
    var letExpire by remember { mutableStateOf(emptySet<String>()) }
    var revoke by remember { mutableStateOf(emptySet<String>()) }
    val close = { host.closeCard(); ui.wiz.wordsOpen = false }
    BottomSheet({ if (!busy) close() }, w("IdRotate"), lock = busy) {
        r.text("fault")?.let { Banner(it, Sym.error, "bad", modifier = Modifier.padding(vertical = 8.dp)) }
        val newKey = r.text("new")
        if (r.optBoolean("busy") && !r.has("chains") && newKey == null) Loading()
        if (newKey == null && r.has("txs")) SheetKv(w("IdRotateTxs"), "${r.optLong("txs")}")
        SheetKvList(r.optJSONArray("chains"))
        r.text("local")?.let { Banner(it, Sym.info, "info", modifier = Modifier.padding(top = 12.dp)) }
        for (x in r.arr("refused").let { a -> (0 until a.length()).map { a.optString(it) } }) Banner(x, Sym.warning, modifier = Modifier.padding(top = 12.dp))
        r.text("fresh")?.let { Banner(it, Sym.info, "info", modifier = Modifier.padding(top = 12.dp)) }
        if (newKey == null) {
            if (keep && r.optBoolean("awaiting")) Banner(w("IdRotateUnfinished"), Sym.info, "info", modifier = Modifier.padding(top = 12.dp))
            val flip = { on: Boolean -> host.step("set-rotate", "keep" to if (on) "on" else "off", face = "settings") }
            Item(w("IdRotateKeep"), enabled = !busy, onClick = { flip(!keep) }, trailing = { Switch(checked = keep, onCheckedChange = { flip(it) }, enabled = !busy) })
            if (keep) {
                val orders = r.arr("orderIds").let { a -> (0 until a.length()).map { a.optString(it) } }
                if (orders.isNotEmpty()) Text(w("IdRotateLetExpire"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
                for (o in orders) Item(short(o), enabled = !busy, trailing = { Switch(checked = o in letExpire, enabled = !busy, onCheckedChange = { on -> letExpire = if (on) letExpire + o else letExpire - o }) })
                val items = r.arr("productIds").let { a -> (0 until a.length()).map { a.optString(it) } }
                if (items.isNotEmpty()) Text(w("IdRotateRevoke"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
                for (o in items) Item(o, enabled = !busy, trailing = { Switch(checked = o in revoke, enabled = !busy, onCheckedChange = { on -> revoke = if (on) revoke + o else revoke - o }) })
            }
            Trouble(ui.troubleOn("settings"), inset = false)
            val go = { leave: Boolean ->
                val args = mutableListOf("v" to if (keep) "on" else "off", "letExpire" to letExpire.joinToString(","), "revoke" to revoke.joinToString(","))
                if (leave) args += "leave" to "on"
                host.step("set-rotate-go", *args.toTypedArray(), face = "settings")
            }
            SheetKeys(w(if (keep && r.optBoolean("awaiting")) "IdRotateResume" else "IdRotate"), { go(false) }, enabled = !(keep && r.optBoolean("blocked")), busy = busy)
            if (keep && r.optBoolean("held")) OutlinedButton(onClick = { go(true) }, enabled = !busy, modifier = Modifier.fillMaxWidth().padding(top = 8.dp).height(56.dp)) { Text(w("IdRotateAnyway"), fontSize = 16.sp) }
        } else {
            SheetKv(w("IdAddress"), short(newKey), mono = true)
            for (x in r.arr("left").let { a -> (0 until a.length()).map { a.optString(it) } }) Banner(x, Sym.warning, modifier = Modifier.padding(top = 12.dp))
            r.text("backupAgain")?.let {
                Banner(it, Sym.warning, modifier = Modifier.padding(top = 12.dp))
                TextButton(onClick = { close(); ui.key.clear(); ui.key.open = true }) { Text(w("IdDoBackupGo")) }
            }
            if (r.optBoolean("phrase")) Item(w("IdRotateWords"), lead = Sym.key, onClick = {
                ui.wiz.wordsOpen = true
                host.shownWords()
                ui.wordsPage = "rotate"
            }, trailing = { Chev() })
            SheetKeys(w("WizFinish"), close)
        }
    }
}

@Composable
private fun AvatarSheet(host: Host, act: MainActivity, id: String) {
    val ui = host.ui
    val f = avatarFile(host, id)
    BottomSheet({ ui.avatarSheet = false }, w("PhoneAvatar")) {
        Item(w("PhoneScanAlbum"), lead = Sym.photoLibrary, onClick = {
            ui.avatarSheet = false
            act.pickPhoto { uri ->
                if (uri != null) {
                    val ok = runCatching { act.contentResolver.openInputStream(uri)?.use { input -> f.outputStream().use { input.copyTo(it) } } != null }.getOrDefault(false)
                    if (ok) ui.avatarGen++ else ui.say(w("LandIoSay"), bad = true)
                }
            }
        })
        if (f.isFile) Item(w("PhoneAvatarRemove"), lead = Sym.delete, danger = true, onClick = { f.delete(); ui.avatarGen++; ui.avatarSheet = false })
    }
}

@Composable
private fun PinField(pin: String, enabled: Boolean = true, set: (String) -> Unit) = Secret(w("IdPin"), pin, set, max = PIN_LEN, enabled = enabled)

@Composable
private fun Dialogs(host: Host, act: MainActivity) {
    val ui = host.ui
    val me = current(ui) ?: return
    val close = { ui.dialog = "" }
    val busy = ui.flying("vault")
    var pin by remember(ui.dialog) { mutableStateOf("") }
    var text by remember(ui.dialog) { mutableStateOf(if (ui.dialog == "rename") me.optString("name") else "") }
    val ids = shownSet(ui).obj("identities") ?: JSONObject()
    when (ui.dialog) {
        "rename" -> AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("IdDoRenameGo")) }, text = { Line(w("IdLabel"), text, { text = it }) },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "NameIdentity").put("id", me.optString("id")).put("label", text.trim()), "settings"); close() }, enabled = text.trim().isNotEmpty() && text.trim() != me.optString("name")) { Text(w("ReadNetSave")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        "reveal" -> {
            val shown = ui.vault?.optBoolean("wordsShown") == true
            LaunchedEffect(shown) {
                if (shown) {
                    ui.wiz.wordsOpen = true
                    host.shownWords()
                    ui.wordsPage = "reveal"
                    close()
                }
            }
            val hide = { host.family(JSONObject().put("do", "HideWords"), "settings"); ui.wiz.wordsOpen = false; close() }
            AlertDialog(onDismissRequest = hide, modifier = Modifier.touches(), title = { Text(w("IdWordsTitle")) },
                text = {
                    Column {
                        PinField(pin, !busy) { pin = it }
                        Busy(busy)
                        Trouble(ui.troubleOn("settings"), inset = false)
                    }
                },
                confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "RevealWords").put("pin", pin), "settings"); pin = "" }, enabled = pin.length == PIN_LEN && !busy) { Text(w("IdWordsTitle")) } },
                dismissButton = { TextButton(onClick = hide) { Text(w("CfBack")) } })
        }
        "primary" -> {
            if (!me.optBoolean("words") && !me.optBoolean("backedFile")) {
                AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("PrimaryTitle")) }, text = { Text(w("PrimaryExportFirst")) },
                    confirmButton = { TextButton(onClick = { close(); ui.key.clear(); ui.key.open = true }) { Text(w("IdDoBackupGo")) } },
                    dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
            } else {
                AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("PrimaryTitle")) },
                    text = { Column { PinField(pin, !busy) { pin = it }; Busy(busy); Trouble(ui.troubleOn("settings"), inset = false) } },
                    confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "SetPrimary").put("id", me.optString("id")).put("pin", pin), "settings") { r -> if (r.optBoolean("ok")) close() } }, enabled = pin.length == PIN_LEN && !busy) { Text(w("PrimaryTitle")) } },
                    dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
            }
        }
        "delete" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("IdDeleteTitle")) },
            text = {
                Column {
                    SheetKv(w("IdDeleteEffect"), w("IdDeleteGranteeEffect"))
                    SheetKv(w("IdDeleteLedgers"), ids.text("ledgerSay") ?: if (ids.isNull("ledgers")) w("IdDeleteLedgerNone") else ids.optString("ledgers"))
                    Gap(8)
                    PinField(pin, !busy) { pin = it }
                    Busy(busy)
                    Trouble(ui.troubleOn("settings"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "DeleteIdentity").put("id", me.optString("id")).put("pin", pin), "settings") { r -> if (r.optBoolean("ok")) close() } }, enabled = pin.length == PIN_LEN && !busy) { Text(w("IdDoDeleteGo"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "primaryDelete" -> AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("PrimaryNoDeleteTitle")) },
            confirmButton = { TextButton(onClick = { ui.dialog = "switch" }, enabled = ids.optLong("count") > 1) { Text(w("IdSwitchTitle")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        "switch" -> BottomSheet(close, w("IdSwitchTitle")) {
            for (r in ids.arr("rows").objects()) Item(r.optString("name"), sub = r.optString("sub"), onClick = { host.family(JSONObject().put("do", "SwitchIdentity").put("id", r.optString("id")), "settings"); close() }, trailing = { RadioButton(selected = r.optBoolean("current"), onClick = null) })
        }
    }
}

@Composable
private fun KeySheet(host: Host) {
    val ui = host.ui
    val k = ui.key
    BottomSheet({ if (!k.waiting) k.clear() }, w("IdDoBackupGo"), lock = k.waiting) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Secret(w("IdFilePassword"), k.password, { k.password = it }, enabled = !k.waiting)
            Secret(w("BackupPasswordAgain"), k.again, { k.again = it }, enabled = !k.waiting)
            Secret(w("IdPin"), k.pin, { k.pin = it }, max = PIN_LEN, enabled = !k.waiting)
        }
        Trouble(ui.troubleOn("settings"), inset = false)
        SheetKeys(w("IdDoBackupGo"), {
            val dir = host.dirs.fresh(host.dirs.outbox)
            k.waiting = true
            host.family(JSONObject().put("do", "BackupKey").put("pin", k.pin).put("password", k.password).put("again", k.again).put("dir", dir.path), "settings") { r -> if (!r.optBoolean("ok")) k.waiting = false }
        }, enabled = k.password.isNotEmpty() && k.again.isNotEmpty() && k.pin.length == PIN_LEN, busy = k.waiting)
    }
}

@Composable
private fun BridgeKey(host: Host, b: JSONObject) {
    val ok = b.optBoolean("ok")
    TextButton(onClick = {
        if (ok) host.step("flow-deposit", "from-chain" to "${b.optLong("from")}", "to-chain" to "${b.optLong("to")}", "send" to "false", "sheet" to "open")
        else host.ui.say(b.optString("whySay"))
    }) { Text(b.optString("word"), color = if (ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.38f)) }
}

@Composable
private fun BridgeSheet(host: Host, s: JSONObject) {
    val busy = s.optBoolean("busy")
    var amount by remember(s.optLong("from")) { mutableStateOf(s.optString("amount")) }
    val typed = { t: String -> amount = t.trim(); host.step("flow-deposit", "sheet" to "edit", "amount" to amount) }
    val close = { if (!busy) host.step("flow-deposit", "sheet" to "close") }
    BottomSheet(close, s.optString("title"), lock = busy) {
        val targets = s.arr("targets").objects()
        if (targets.size > 1) {
            var toOpen by remember { mutableStateOf(false) }
            Box {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().height(56.dp).clickable(enabled = !busy) { toOpen = true }) {
                    Text(w("FlowTo"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                    Text(targets.firstOrNull { it.optBoolean("on") }?.optString("name") ?: "", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                androidx.compose.material3.DropdownMenu(expanded = toOpen, onDismissRequest = { toOpen = false }) {
                    for (c in targets) androidx.compose.material3.DropdownMenuItem(
                        text = { Column { Text(c.optString("name")); Text(c.optString("sub"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) } },
                        trailingIcon = if (c.optBoolean("on")) ({ Icon(Sym.check, contentDescription = null) }) else null,
                        onClick = {
                            toOpen = false
                            if (!c.optBoolean("on")) host.step("flow-deposit", "sheet" to "edit", "to-chain" to "${c.optLong("chainId")}")
                        },
                    )
                }
            }
        }
        OutlinedTextField(
            value = amount,
            onValueChange = { typed(it) },
            label = { Text(w("OrdersAmount")) },
            singleLine = true,
            supportingText = s.text("have")?.let { h -> { Text(h) } },
            textStyle = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Monospace),
            trailingIcon = { TextButton(onClick = { s.text("all")?.let { typed(it) } }, enabled = !busy && s.text("all") != null) { Text(w("WlMax")) } },
            modifier = Modifier.fillMaxWidth(),
        )
        SheetKvList(s.arr("rows"))
        s.text("dryBad")?.let { Banner(it, Sym.error, "bad", modifier = Modifier.padding(top = 12.dp)) }
        s.optJSONObject("said")?.takeIf { it.optBoolean("bad") }?.let { Banner("", Sym.error, "bad", head = it.optString("head"), modifier = Modifier.padding(top = 12.dp)) }
        EthWayKey(host, s.obj("ethWay"), enabled = !busy)
        s.text("foot")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp)) }
        SheetKeys(s.text("key") ?: w("FlowDepositKey"), { host.step("flow-deposit", "from-chain" to "${s.optLong("from")}", "to-chain" to "${s.optLong("to")}", "amount" to amount, "send" to "true") }, enabled = !busy && s.text("all") != null && amount.isNotBlank(), busy = busy, back = w("CfBack"), onBack = close)
        if (busy) Busy(true, "DoingDeposit")
    }
}

@Composable
private fun AddWalletDialog(host: Host, v: JSONObject) {
    val ui = host.ui
    val presets = v.arr("presets").objects()
    val blank = v.arr("blank").texts()
    val coinsAt = v.optInt("coinsAt")
    var preset by remember { mutableStateOf(if (presets.isNotEmpty()) 0 else -1) }
    var cells by remember { mutableStateOf(blank) }
    var asked by remember { mutableStateOf(false) }
    val face = "add-wallet"
    val checking = ui.flying("chain-check")
    val busy = checking || ui.flying("vault")
    val send = if (preset >= 0 && preset < presets.size) presets[preset].arr("cells").texts() else cells
    val check = v.obj("check")?.takeIf { it.arr("cells").texts() == send }
    val passed = check?.optBoolean("passed") == true
    val chainCell = send.getOrNull(1)?.trim()?.toLongOrNull()
    val listed = chainCell != null && ui.settings?.arr("homeChains")?.objects().orEmpty().any { it.optLong("chainId") == chainCell }
    LaunchedEffect(listed, passed, asked) { if (asked && passed && listed) { asked = false; ui.addWallet = false } }
    AlertDialog(
        onDismissRequest = { if (!busy) ui.addWallet = false },
        modifier = Modifier.touches(),
        title = { Text(w("ChainAddWallet")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(v.optString("says"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 12.dp))
                if (presets.isNotEmpty()) {
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
                        val n = presets.size + 1
                        presets.forEachIndexed { i, pr -> SegmentedButton(selected = preset == i, onClick = { preset = i }, shape = SegmentedButtonDefaults.itemShape(i, n)) { Text(pr.optString("label"), maxLines = 1) } }
                        SegmentedButton(selected = preset < 0, onClick = { preset = -1 }, shape = SegmentedButtonDefaults.itemShape(n - 1, n)) { Text(w("SetTokensCustom")) }
                    }
                }
                val banner = if (listed && !passed) v.optString("listed") else check?.text("banner")
                banner?.let { Trouble(it, inset = false) }
                if (preset >= 0 && preset < presets.size) {
                    val pr = presets[preset]
                    SheetKv(w("GoodsName"), pr.optString("label"))
                    SheetKv(w("SetChainId"), "${pr.optLong("chainId")}")
                    SheetKv(w("NetRpcTitle"), pr.arr("nodes").texts().joinToString("\n"), mono = true)
                    SheetKv(w("WcPresetCoins"), pr.optString("coins"))
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        for ((label, at, hint) in listOf(Triple("GoodsName", 0, null), Triple("SetChainId", 1, null), Triple("NetRpcTitle", 3, w("WcNodesHint")), Triple("WcCoinAddrs", coinsAt, w("OnePerLine")))) {
                            Line(w(label), cells[at], { x -> cells = cells.toMutableList().also { it[at] = x } }, hint = hint, enabled = !busy, singleLine = at == 0 || at == 1)
                        }
                    }
                }
                check?.let { c ->
                    Column(Modifier.padding(top = 12.dp)) {
                        for (r in c.arr("rows").objects()) {
                            val judged = r.optString("judged")
                            Item(r.optString("word"), lead = if (checking) Sym.hourglassTop else when (judged) { "ok" -> Sym.checkCircle; "warn" -> Sym.warning; "bad" -> Sym.error; else -> Sym.schedule }, enabled = checking || judged != "todo", trailing = r.text("tail")?.takeIf { it.isNotEmpty() }?.let { t -> { Text(t, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) } })
                        }
                    }
                }
                Trouble(ui.troubleOn(face), inset = false)
            }
        },
        confirmButton = {
            TextButton(onClick = {
                asked = passed
                host.family(JSONObject().put("do", if (passed) "AddChain" else "CheckChain").put("cells", JSONArray(send)), face)
            }, enabled = !busy && !(listed && !passed) && check?.text("banner") == null) { Text(w(if (passed) "ReadNetAdd" else "WizardNext")) }
        },
        dismissButton = { TextButton(onClick = { ui.addWallet = false }, enabled = !busy) { Text(w("CfBack")) } },
    )
    FaceOwns(ui, face)
}

@Composable
private fun NetworkPage(host: Host) {
    val ui = host.ui
    val st = rows(ui)
    val sh = shownSet(ui)
    val homes = ui.settings?.arr("homeChains")?.objects().orEmpty()
    val net = sh.arr("net").objects()
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    var kept by remember { mutableStateOf(mapOf<Long, String>()) }
    var restFor by remember { mutableStateOf<JSONObject?>(null) }
    val busy = ui.flying("vault")
    Gap(8)
    Item(w("LeftRefresh"), lead = Sym.refresh, enabled = !ui.flying("chain-gas"), onClick = { host.family(JSONObject().put("do", "ReadChainGas"), "settings"); host.step("flow-list", "scan" to "true") })
    for (c in homes) {
        val id = c.optLong("chainId")
        val live = net.firstOrNull { it.optLong("chainId") == id }
        Head(c.optString("name"), c.arr("tags").objects().filter { it.optString("tone") != "warn" }.map { it.optString("word") to "" } + listOf((live?.optString("say") ?: "") to (live?.optString("shade") ?: "")), trailing = if (c.optBoolean("homeable")) ({ HomeMenu(host, id, !busy) }) else null)
        val br = c.optJSONObject("bridge")
        val gasSay = c.optString("gasSay")
        if (gasSay.isNotEmpty() || br != null) Item(w("IdGas"), sub = gasSay, trailing = br?.let { b -> { BridgeKey(host, b) } })
        for (f in c.arr("flows").objects()) {
            val warn = f.optString("mark") == "warn"
            val keys = f.arr("keys").objects()
            Item(f.optString("head"), sub = f.text("whyLine")?.let { f.optString("sub") + " · " + it } ?: f.optString("sub"), lead = if (warn) Sym.error else Sym.schedule, wrap = true, trailing = if (keys.isNotEmpty()) ({
                Row {
                    for (k in keys) TextButton(enabled = k.optBoolean("lit") && !busy, onClick = {
                        val a = k.obj("args") ?: JSONObject()
                        host.step(k.optString("step"), *a.keys().asSequence().map { it to a.optString(it) }.toList().toTypedArray(), face = "settings")
                    }) { Text(k.optString("word")) }
                }
            }) else null)
        }
        c.optJSONObject("bridgeSheet")?.let { BridgeSheet(host, it) }
        val nodes = c.arr("nodes").texts()
        for (n in nodes) Item(n, maxLines = 1, trailing = { IconButton(onClick = { host.family(JSONObject().put("do", "SetEndpoints").put("specs", (nodes - n).joinToString(" ") { "$id=$it" }), "settings") }, enabled = !busy) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp)) } })
        var adding by remember(id) { mutableStateOf("") }
        LaunchedEffect(ui.nodePrefill) { ui.nodePrefill?.takeIf { it.first == id }?.let { adding = it.second; ui.nodePrefill = null } }
        Box(Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)) { Line(w("NetRpcTitle"), adding, { adding = it.trim() }, hint = "https://…") }
        AddRow(w("NetRpcAdd"), enabled = adding.isNotEmpty() && !busy) { host.family(JSONObject().put("do", "SetEndpoints").put("specs", (nodes + adding).joinToString(" ") { "$id=$it" }), "settings"); adding = "" }
        Head(w("NetLogIndexTitle"))
        val idle = c.arr("logIndexesIdle").texts()
        for (u in c.arr("logIndexes").texts()) Item(u, maxLines = 1, sub = if (u in idle) w("NetLogIndexIdle") else "", trailing = { IconButton(onClick = { host.family(JSONObject().put("do", "RemoveLogIndex").put("chain", "$id").put("url", u), "settings") }, enabled = !busy) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp)) } })
        var indexAdding by remember(id) { mutableStateOf("") }
        Box(Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)) { Line(w("NetLogIndexAdd"), indexAdding, { indexAdding = it.trim() }, hint = "https://…") }
        AddRow(w("ReadNetAdd"), enabled = indexAdding.isNotEmpty() && !busy) { host.family(JSONObject().put("do", "AddLogIndex").put("chain", "$id").put("url", indexAdding), "settings"); indexAdding = "" }
        val keptSay = c.optString("keptSay").ifEmpty { null } ?: kept[id]
        keptSay?.let { Item(it, wrap = true, subTint = null) }
        if (c.opt("removable") == true && keptSay == null) Item(w("CandsRemoveDots"), danger = true, enabled = !busy, onClick = { removing = c })
        if (st.optBoolean("restOn")) {
            Head(w("NetRestTitle"))
            for (r in c.arr("rest").objects()) Item(r.optString("base"), maxLines = 1, sub = if (r.optBoolean("keyHere")) "•••• " else "", trailing = { IconButton(onClick = { host.family(JSONObject().put("do", "RemoveRest").put("chain", "$id").put("base", r.optString("base")), "settings") }, enabled = !busy) { Icon(Sym.close, contentDescription = w("KitRemove"), tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp)) } })
            AddRow(w("ReadNetAdd"), enabled = !busy) { restFor = c }
        }
    }
    Gap(16)
    AddRow(w("ChainAddNetwork"), enabled = !busy) { ui.addChain = 0L }
    AddRow(w("ChainAddWallet"), enabled = !busy) { ui.addWallet = true }
    Item(w("SetProxy"), sub = when (sh.obj("proxy")?.optString("choice")) { "none" -> w("ProxyOff"); "custom" -> sh.obj("proxy")!!.optString("host"); else -> w("ProxySystem") }, onClick = { ui.proxyPage = true }, trailing = { Chev() })
    Item(w("NetRestMode"), enabled = !busy, onClick = { host.family(JSONObject().put("do", "SetRestMode").put("on", !st.optBoolean("restOn")), "settings") }, trailing = { Switch(checked = st.optBoolean("restOn"), enabled = !busy, onCheckedChange = { on -> host.family(JSONObject().put("do", "SetRestMode").put("on", on), "settings") }) })
    if (sh.optBoolean("pastShown")) Item(w("SetPastCases"), onClick = { host.setting("set-past-cases", "v" to if (st.optBoolean("pastCases")) "off" else "on") }, trailing = { Switch(checked = st.optBoolean("pastCases"), onCheckedChange = { on -> host.setting("set-past-cases", "v" to if (on) "on" else "off") }) })
    var asks by remember(sh.optLong("logAsks")) { mutableStateOf("${sh.optLong("logAsks")}") }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        Line(w("SetLogAsks"), asks, { asks = it.filter(Char::isDigit) })
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { host.family(JSONObject().put("do", "SetLogAsks").put("n", asks.toLongOrNull() ?: 0), "settings") }, enabled = asks.isNotEmpty() && asks != "${sh.optLong("logAsks")}" && !busy) { Text(w("ReadNetSave")) }
        }
    }
    ui.addChain?.let { AddChainDialog(host, it) }
    if (ui.addWallet) sh.obj("chainAdd")?.obj("wallet")?.let { AddWalletDialog(host, it) }
    removing?.let { c ->
        val id = c.optLong("chainId")
        AlertDialog(onDismissRequest = { if (!busy) removing = null }, modifier = Modifier.touches(), title = { Text(Words.fill("PhoneChainRemoveQ", c.optString("name"))) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    c.optString("removeSay").ifEmpty { null }?.let { Text(it) }
                    Trouble(ui.troubleOn("settings:rm"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = {
                host.family(JSONObject().put("do", "RemoveChain").put("chain", "$id"), "settings:rm") { r ->
                    removing = null
                    val said = r.optString("said")
                    if (r.optString("applied").isEmpty() && said.isNotEmpty()) kept = kept + (id to said)
                }
            }, enabled = !busy) { Text(w("CandsRemoveDots"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = { removing = null }, enabled = !busy) { Text(w("CfBack")) } })
    }
    restFor?.let { c ->
        var base by remember { mutableStateOf("") }
        var key by remember { mutableStateOf("") }
        AlertDialog(onDismissRequest = { if (!busy) restFor = null }, modifier = Modifier.touches(), title = { Text(w("NetRestTitle")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(c.optString("name"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Line(w("NetRestBase"), base, { base = it.trim() }, hint = "https://…")
                    Secret(w("NetRestKey"), key, { key = it })
                    Trouble(ui.troubleOn("settings:rest"), inset = false)
                }
            },
            confirmButton = { TextButton(onClick = { host.family(JSONObject().put("do", "AddRest").put("chain", "${c.optLong("chainId")}").put("base", base).put("key", key), "settings:rest") { r -> if (r.optString("applied").isNotEmpty()) restFor = null } }, enabled = base.isNotEmpty() && !busy) { Text(w("ReadNetAdd")) } },
            dismissButton = { TextButton(onClick = { restFor = null }, enabled = !busy) { Text(w("CfBack")) } })
        FaceOwns(ui, "settings:rest")
    }
}

@Composable
private fun ProxyPage(host: Host) {
    val ui = host.ui
    val p = shownSet(ui).obj("proxy") ?: JSONObject()
    var choice by remember(p.toString()) { mutableStateOf(p.optString("choice", "system")) }
    var kind by remember(p.toString()) { mutableStateOf(p.optString("kind", "HTTP")) }
    var hostName by remember(p.toString()) { mutableStateOf(p.optString("host")) }
    var port by remember(p.toString()) { mutableStateOf(p.optString("port")) }
    var user by remember(p.toString()) { mutableStateOf(p.optString("user")) }
    var pass by remember(p.toString()) { mutableStateOf("") }
    val busy = ui.flying("vault")
    FaceOwns(ui, "settings:proxy")
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Gap(8)
            for ((v, k) in listOf("system" to "ProxySystem", "none" to "ProxyOff", "custom" to "ProxyManual")) Item(w(k), onClick = { choice = v }, trailing = { RadioButton(selected = choice == v, onClick = null) })
            if (choice == "custom") {
                Gap(16)
                for (k in listOf("HTTP", "HTTPS", "SOCKS5", "SOCKS4")) Item(k, onClick = { kind = k }, trailing = { RadioButton(selected = kind == k, onClick = null) })
                Pad(top = 8) {
                    Line(w("ProxyCellHost"), hostName, { hostName = it.trim() })
                    Line(w("ProxyCellPort"), port, { port = it.filter(Char::isDigit) })
                    if (kind != "SOCKS4") {
                        Line(w("ProxyCellUser"), user, { user = it })
                        Secret(w("IdPassword"), pass, { pass = it })
                    }
                }
            }
            Trouble(ui.troubleOn("settings:proxy"))
        }
        BotBar {
            MainKey(w("ReadNetSave"), {
                val spelled = when (choice) {
                    "custom" -> {
                        val auth = if (user.isNotEmpty()) user + (if (pass.isNotEmpty()) ":$pass" else "") + "@" else ""
                        "${kind.lowercase()}://$auth$hostName:$port"
                    }
                    else -> choice
                }
                host.family(JSONObject().put("do", "SetProxy").put("choice", spelled), "settings:proxy") { r -> if (r.optBoolean("ok")) ui.proxyPage = false }
            }, enabled = choice != "custom" || (hostName.isNotEmpty() && port.isNotEmpty()), busy = busy)
        }
    }
}

@Composable
private fun TokensPage(host: Host) {
    val ui = host.ui
    val t = rows(ui).obj("tokens") ?: JSONObject()
    val chains = ui.settings?.arr("homeChains")?.objects().orEmpty()
    val all = t.arr("rows").objects()
    var adding by remember { mutableStateOf<Long?>(null) }
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    for (c in chains) {
        val id = c.optLong("chainId")
        Head(c.optString("name"))
        for (r in all.filter { it.optLong("chainId") == id }) Item(r.optString("label"), sub = if (r.optBoolean("builtin")) w("SetTokensBuiltin") else w("SetTokensCustom"), onClick = { host.step("set-token", "c" to "$id", "a" to r.optString("address")) }, trailing = { Chev() })
        AddRow(w("SetTokensAdd")) { adding = id }
    }
    t.obj("sheet")?.let { s ->
        val row = all.firstOrNull { it.optString("address").equals(s.optString("address"), ignoreCase = true) }
        val chain = row?.optLong("chainId") ?: 0L
        var dec by remember(s.optString("address")) { mutableStateOf("") }
        BottomSheet({ host.step("set-token-close") }, row?.optString("label")?.takeIf { it.isNotEmpty() } ?: short(s.optString("address"))) {
            SheetKv(w("ContractToken"), s.optString("address"), mono = true)
            s.text("read")?.takeIf { it.isNotEmpty() }?.let { SheetKv(w("SetTokensRead"), it) }
            val used = s.optJSONArray("used")
            SheetKv(w("SetTokensUsed"), when {
                used == null -> s.obj("used")?.optString("detail") ?: w("SetNotRead")
                used.length() == 0 -> w("SetTokensUnused")
                else -> used.objects().joinToString("\n") { "${it.optString("identity")} · ${it.optString("product")}" }
            })
            Line(w("SetTokensDecimals"), dec, { dec = it.filter(Char::isDigit) }, modifier = Modifier.padding(top = 12.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { host.setting("set-token-decimals", "c" to "$chain", "a" to s.optString("address"), "d" to dec) }, enabled = dec.isNotEmpty() && chain != 0L) { Text(w("ReadNetSave")) }
            }
            StripNote(ui, inset = false)
            Trouble(ui.troubleOn("settings"), inset = false)
            Item(w("KitRemove"), lead = Sym.delete, danger = true, enabled = chain != 0L, onClick = { removing = JSONObject().put("c", chain).put("a", s.optString("address")).put("label", row?.optString("label") ?: "") })
        }
    }
    removing?.let { r ->
        AlertDialog(onDismissRequest = { removing = null }, modifier = Modifier.touches(), title = { Text(Words.fill("SetTokensRemoveTitle", r.optString("label"))) },
            text = { SheetKv(w("IdDeleteEffect"), w("SetTokensEffectSays")) },
            confirmButton = { TextButton(onClick = { host.setting("set-token-remove", "c" to "${r.optLong("c")}", "a" to r.optString("a")); removing = null }) { Text(w("KitRemove"), color = MaterialTheme.colorScheme.error) } },
            dismissButton = { TextButton(onClick = { removing = null }) { Text(w("CfBack")) } })
    }
    adding?.let { chain ->
        var addr by remember { mutableStateOf("") }
        var label by remember { mutableStateOf("") }
        var dec by remember { mutableStateOf("") }
        val busy = ui.flying("settings-token-add")
        AlertDialog(onDismissRequest = { if (!busy) adding = null }, modifier = Modifier.touches(), title = { Text(w("SetTokensAdd")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Line(w("ContractToken"), addr, { addr = it.trim() }, hint = "0x…", enabled = !busy)
                    Line(w("GoodsName"), label, { label = it }, enabled = !busy)
                    if (t.obj("form")?.optBoolean("manual") == true) Line(w("SetTokensDecimals"), dec, { dec = it.filter(Char::isDigit) }, enabled = !busy)
                    StripNote(ui)
                }
            },
            confirmButton = { BusyText(w("SetTokensAdd"), busy, addr.isNotEmpty() && label.isNotBlank()) { host.setting("set-token-add", "c" to "$chain", "a" to addr, "label" to label, "d" to dec) } },
            dismissButton = { TextButton(onClick = { adding = null }, enabled = !busy) { Text(w("CfBack")) } })
    }
}

@Composable
private fun StripNote(ui: Ui, inset: Boolean = true) {
    val shown = Strips.visible(ui.strip, System.currentTimeMillis())
    val at = if (inset) Modifier.padding(horizontal = 16.dp, vertical = 8.dp) else Modifier.padding(vertical = 8.dp)
    LaunchedEffect(ui.strip.shown?.id) {
        val s = ui.strip.shown ?: return@LaunchedEffect
        val ttl = Strips.ttl(s.tone) ?: return@LaunchedEffect
        delay((s.at + ttl - System.currentTimeMillis()).coerceAtLeast(0))
        ui.strip = Strips.expired(ui.strip, s.id)
    }
    when (shown?.tone) {
        StripTone.OK -> Banner(shown.text, Sym.checkCircle, "ok", modifier = at)
        StripTone.BAD -> Banner(shown.text, Sym.error, "bad", modifier = at)
        StripTone.NOTE -> Banner(shown.text, Sym.info, "info", modifier = at)
        null -> {}
    }
}

@Composable
fun BusyText(label: String, busy: Boolean, enabled: Boolean, onClick: () -> Unit) {
    TextButton(onClick = onClick, enabled = enabled && !busy) {
        if (busy) { Spin(16); Spacer(Modifier.width(6.dp)) }
        Text(label)
    }
}

@Composable
private fun NotifyPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val st = rows(ui)
    var every by remember(st.optLong("refreshEvery")) { mutableStateOf("${st.optLong("refreshEvery")}") }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp)) {
        Line(w("SetRefresh"), every, { every = it.filter(Char::isDigit) })
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { host.family(JSONObject().put("do", "SetRefreshEvery").put("typed", every), "settings") }, enabled = every.isNotEmpty() && every != "${st.optLong("refreshEvery")}") { Text(w("ReadNetSave")) }
        }
    }
    val others = st.optBoolean("notifyOthers", true)
    Item(w("SetNotifyOthers"), onClick = { host.setting("set-notify-others", "v" to if (others) "off" else "on") }, trailing = { Switch(checked = others, onCheckedChange = { host.setting("set-notify-others", "v" to if (it) "on" else "off") }) })
    Item(w("PhoneNotifySystem"), sub = w(if (act.notifyAllowed()) "On" else "Off"), onClick = { act.notifySettings() }, trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) })
    var watching by remember { mutableStateOf(Watch.on(act)) }
    var turning by remember { mutableStateOf(false) }
    val flip = { on: Boolean ->
        turning = true
        if (on) host.watchOn { ok -> watching = ok; turning = false } else host.watchOff { watching = false; turning = false }
    }
    Item(w("PhoneWatch"), sub = w("PhoneWatchSub"), enabled = !turning, onClick = { flip(!watching) }, trailing = { Switch(checked = watching, enabled = !turning, onCheckedChange = { flip(it) }) })
    val all = st.optBoolean("notifyAll")
    Head(w("PhoneNotifyKind"))
    Item(w("PhoneNotifyAct"), leading = { RadioButton(selected = !all, onClick = null) }, onClick = { if (all) host.setting("set-notify-all", "v" to "off") })
    Item(w("PhoneNotifyAll"), leading = { RadioButton(selected = all, onClick = null) }, onClick = { if (!all) host.setting("set-notify-all", "v" to "on") })
    PostRows(host)
}

@Composable
private fun PostRows(host: Host) {
    val post = host.ui.settings?.obj("shown")?.obj("post")?.takeIf { !it.has("refused") }
    LaunchedEffect(Unit) { host.step("msg-status", "check" to "true", face = "settings") }
    if (post == null) return
    val on = post.optBoolean("setUp") && post.optBoolean("on")
    Head(w("MsgNet"))
    Item(w("MsgMaster"), sub = w("MsgMasterSub"), onClick = { host.step("set-messages", "on" to if (on) "false" else "true", face = "settings") }, trailing = { Switch(checked = on, onCheckedChange = { host.step("set-messages", "on" to if (it) "true" else "false", face = "settings") }) })
    var adding by remember { mutableStateOf<Station?>(null) }
    for (st in listOf(Station(w("MsgRelays"), "inbox", "set-inbox-add", "set-inbox-remove", "wss://"), Station(w("MsgFilesTitle"), "files", "set-files-add", "set-files-remove", "https://"))) {
        Head(st.title)
        for (r in post.arr(st.key).objects()) {
            val state = when (r.optString("live")) {
                "ok" -> "ok"
                "unreachable" -> "unreachable"
                else -> r.optString("state")
            }
            val said = when (state) {
                "unreachable" -> w("NetSaidUnreachable")
                "mediaOnly" -> w("MsgStationMedia")
                "refused" -> w("MsgDFilesRefused")
                "ok" -> ""
                else -> w("MsgUnchecked")
            }
            val at = r.optLong("checkedAt")
            val note = listOf(said, if (at > 0) Words.fill("MsgCheckedAt", chatClock(at)) else "").filter { it.isNotEmpty() }.joinToString(" · ")
            val badNote = state in listOf("unreachable", "mediaOnly", "refused")
            Item(r.optString("url"), sub = note, subTint = if (badNote) MaterialTheme.colorScheme.error else null, trailing = { IconButton(onClick = { host.step(st.remove, "url" to r.optString("url"), face = "settings") }) { Icon(Sym.close, contentDescription = w("KitRemove")) } })
        }
        AddRow(w(if (st.key == "inbox") "MsgAddRelay" else "MsgAddFiles")) { adding = st }
    }
    adding?.let { st ->
        var typed by remember(st.key) { mutableStateOf("") }
        var asked by remember(st.key) { mutableStateOf(false) }
        val listed = post.arr(st.key).objects().any { it.optString("url").trimEnd('/') == typed.trimEnd('/') }
        LaunchedEffect(asked, listed) { if (asked && listed) adding = null }
        val said = host.ui.settings?.obj("shown")?.optString("postSaid").orEmpty()
        AlertDialog(
            onDismissRequest = { adding = null },
            modifier = Modifier.touches(),
            title = { Text(w(if (st.key == "inbox") "MsgAddRelay" else "MsgAddFiles")) },
            text = {
                Column {
                    Line(w("MsgStationAt"), typed, { typed = it.trim(); asked = false }, hint = st.hint + "…")
                    if (asked && said.isNotEmpty()) Text(said, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(top = 4.dp))
                }
            },
            confirmButton = { TextButton(enabled = typed.isNotEmpty(), onClick = { asked = true; host.step(st.add, "url" to typed, face = "settings") }) { Text(w("ReadNetAdd")) } },
            dismissButton = { TextButton(onClick = { adding = null }) { Text(w("CfBack")) } },
        )
    }
    Text(w("MsgPhoneFoot"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
}

private data class Station(val title: String, val key: String, val add: String, val remove: String, val hint: String)

@Composable
private fun DataPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val st = rows(ui)
    val sh = shownSet(ui)
    LaunchedEffect(Unit) { host.family(JSONObject().put("do", "Measure"), "settings") }
    Gap(8)
    sh.obj("archive")?.let { a -> Kv(w("SetUsage"), a.optString("size")) }
    Kv(w("PhoneDataPlace"), w("PhoneDataPrivate"))
    Kv(w("DataBackupLast"), st.text("lastBackupShown")?.takeIf { it.isNotEmpty() } ?: w("DataBackupNever"))
    Gap(16)
    val exporting = ui.export.waiting || ui.export.storing != null
    Item(w("BackupExportTitle"), lead = Sym.backup, enabled = !exporting, onClick = { ui.dialog = "backup" }, trailing = { if (exporting) Spin() })
    Item(w("BackupPeekTitle"), lead = Sym.visibility, onClick = { act.pick { p -> if (p != null) { ui.picked = p; ui.dialog = "peek" } } })
    Item(w("BackupRestoreTitle"), lead = Sym.download, onClick = { act.pick { p -> if (p != null) { ui.picked = p; ui.dialog = "restore" } } })
    ui.vault?.obj("backupPeek")?.let { p -> Gap(16); Kv(w("IdGroup"), "${p.optLong("identities")}"); Kv(w("CandsTabRecords"), "${p.optLong("records")}") }
    var password by remember(ui.dialog) { mutableStateOf("") }
    var again by remember(ui.dialog) { mutableStateOf("") }
    var pin by remember(ui.dialog) { mutableStateOf("") }
    var sure by remember(ui.dialog) { mutableStateOf(false) }
    val busy = ui.flying("vault") || ui.flying("backup")
    val close = { ui.dialog = "" }
    when (ui.dialog) {
        "backup" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("BackupExportTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Secret(w("BackupPassword"), password, { password = it }, enabled = !busy); Secret(w("BackupPasswordAgain"), again, { again = it }, enabled = !busy); Secret(w("IdPin"), pin, { pin = it }, max = PIN_LEN, enabled = !busy); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupExportTitle"), busy, password.isNotEmpty() && again.isNotEmpty() && pin.length == PIN_LEN) {
                val dir = host.dirs.fresh(host.dirs.outbox)
                ui.export.settings = true
                ui.export.waiting = true
                host.family(JSONObject().put("do", "ExportBackup").put("pin", pin).put("password", password).put("again", again).put("dir", dir.path), "settings") { r -> if (r.optBoolean("ok")) close() else { ui.export.waiting = false; ui.export.settings = false } }
            } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "peek" -> AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), title = { Text(w("BackupPeekTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Text(ui.picked?.name ?: "", fontSize = 14.sp); Secret(w("BackupPassword"), password, { password = it }, enabled = !busy); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupPeekTitle"), busy, password.isNotEmpty()) { host.family(JSONObject().put("do", "PeekBackup").put("path", ui.picked?.file?.path ?: "").put("password", password), "settings") { r -> if (r.optBoolean("ok")) close() } } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
        "restore" -> if (!sure) AlertDialog(onDismissRequest = close, modifier = Modifier.touches(), title = { Text(w("BackupRestoreTitle")) },
            text = { Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Text(ui.picked?.name ?: "", fontSize = 14.sp); Banner(w("BackupReplaceNote"), Sym.warning, "bad", modifier = Modifier); Secret(w("BackupPassword"), password, { password = it }); Secret(w("IdPin"), pin, { pin = it }, max = PIN_LEN); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { TextButton(onClick = { sure = true }, enabled = password.isNotEmpty() && pin.length == PIN_LEN) { Text(w("BackupRestoreTitle")) } },
            dismissButton = { TextButton(onClick = close) { Text(w("CfBack")) } })
        else AlertDialog(onDismissRequest = { if (!busy) close() }, modifier = Modifier.touches(), icon = { Icon(Sym.download, contentDescription = null) }, title = { Text(w("BackupConfirmTitle")) },
            text = { Column { SheetKv(w("BackupConfirmFile"), ui.picked?.name ?: ""); Text(w("SetBackupReplaces"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant); Trouble(ui.troubleOn("settings"), inset = false) } },
            confirmButton = { BusyText(w("BackupRestoreTitle"), busy, true) {
                val j = JSONObject().put("do", "RestoreBackup").put("path", ui.picked?.file?.path ?: "").put("password", password).put("how", "settings").put("pin", pin)
                host.family(j, "settings") { r -> if (r.optBoolean("ok")) close() else sure = false }
            } },
            dismissButton = { TextButton(onClick = close, enabled = !busy) { Text(w("CfBack")) } })
    }
}

@Composable
private fun GeneralPage(host: Host) {
    val ui = host.ui
    val st = rows(ui)
    Head(w("Language"))
    for ((v, label) in listOf("zh" to "中文", "en" to "English")) Item(label, onClick = { host.family(JSONObject().put("do", "SetLang").put("lang", v), "settings") }, trailing = { RadioButton(selected = (ui.vault?.optString("lang") ?: "zh") == v, onClick = null) })
    Head(w("SetZoneTitle"))
    for ((v, k) in listOf("system" to "ZoneSystem", "utc" to "ZoneUtc")) Item(w(k), onClick = { host.family(JSONObject().put("do", "SetZone").put("zone", v), "settings") }, trailing = { RadioButton(selected = st.optString("zone") == v, onClick = null) })
    Text(Words.fill("ZoneExample", shownSet(ui).optString("now")), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp))
}

@Composable
private fun LookPage(host: Host) {
    val now = host.ui.vault?.optString("look")?.ifEmpty { "system" } ?: "system"
    Gap(8)
    for ((v, k) in listOf("system" to "ZoneSystem", "light" to "AppearanceLight", "dark" to "AppearanceDark")) Item(w(k), onClick = { host.family(JSONObject().put("do", "SetAppearance").put("appearance", v), "settings") }, trailing = { RadioButton(selected = now == v, onClick = null) })
}

@Composable
private fun AboutPage(host: Host) {
    val ui = host.ui
    val sh = shownSet(ui)
    val v = ui.vault ?: JSONObject()
    Gap(8)
    val ctx = androidx.compose.ui.platform.LocalContext.current
    Kv(w("Version"), remember { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName.orEmpty() })
    val code = remember { ctx.packageManager.getPackageInfo(ctx.packageName, 0).longVersionCode }
    val up = sh.obj("update") ?: JSONObject()
    LaunchedEffect(Unit) { host.family(JSONObject().put("do", "CheckPhoneUpdate").put("code", code).put("auto", true), "") }
    UpdateRow(host, up)
    Item(w("UpdateCheckGo"), enabled = up.optString("state") != "asking", onClick = { host.family(JSONObject().put("do", "CheckPhoneUpdate").put("code", code).put("auto", false), "settings") })
    Item(w("UpdateAutoCheck"), onClick = { host.family(JSONObject().put("do", "SetUpdateCheck").put("on", !up.optBoolean("autoCheck")), "settings") }, trailing = { Switch(checked = up.optBoolean("autoCheck"), onCheckedChange = { on -> host.family(JSONObject().put("do", "SetUpdateCheck").put("on", on), "settings") }) })
    Item(w("UpdateSmall"), sub = w("UpdateSmallSub"), wrap = true, onClick = { host.family(JSONObject().put("do", "SetUpdateSmall").put("on", !up.optBoolean("takesSmall")), "settings") }, trailing = { Switch(checked = up.optBoolean("takesSmall"), onCheckedChange = { on -> host.family(JSONObject().put("do", "SetUpdateSmall").put("on", on), "settings") }) })
    Kv(w("PhoneLicence"), "MIT")
    Kv(w("SetBaseLock"), sh.optString("base"), mono = true)
    Head(w("SetMissing"))
    Kv(w("IdAddress"), if (v.text("anchor") != null) w("PlPass") else w("SetNoKey"), quiet = v.text("anchor") == null)
    Kv(w("IdPin"), if (v.optString("vault") == "open") w("PlPass") else w("IdPinNone"))
    val st = rows(ui)
    Item(w("BackupExportTitle"), sub = if (st.optLong("lastBackupAt") > 0) w("PlPass") else w("GapBackupNever"), onClick = if (st.optLong("lastBackupAt") > 0) null else ({ host.section("data") }))
    Gap(16)
    Item(w("DoWizardAgain"), onClick = { host.step("set-resetup") })
    Item(w("TaskSelfCheck"), sub = sh.optString("selfCheck"), enabled = !ui.flying("selfcheck"), onClick = { host.family(JSONObject().put("do", "SelfCheck"), "settings") }, trailing = { if (ui.flying("selfcheck")) Spin() })
    Item(w("SetNotices"), onClick = { ui.licences = true }, trailing = { Chev() })
}

@Composable
private fun UpdateRow(host: Host, up: JSONObject) {
    val state = up.optString("state")
    val step = { st: String -> host.family(JSONObject().put("do", "PhoneUpdate").put("step", st), "settings") }
    val key = up.obj("key")
    when (state) {
        "none" -> {}
        "pageOnly" -> Item(up.optString("line"), sub = up.optString("sub"), trailing = { Icon(Sym.openInNew, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) }, onClick = { host.step("url-open", "k" to "update-page") })
        "asking", "unchecked", "current", "updated" -> Item(up.optString("line"), enabled = false)
        else -> {
            Item(up.optString("line"), sub = up.optString("sub"), wrap = true, trailing = key?.let { k -> { TextButton(onClick = { step(k.optString("step")) }) { Text(k.optString("word")) } } })
            up.obj("progress")?.let { p ->
                val total = p.optLong("total")
                Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                    if (total > 0) LinearProgressIndicator(progress = { (p.optLong("got").toFloat() / total).coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth()) else LinearProgressIndicator(Modifier.fillMaxWidth())
                    Text(p.optString("text"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
                }
            }
            for (r in up.arr("rows").objects()) Item(r.optString("word"), enabled = false, trailing = { if (r.optBoolean("done")) Icon(Sym.checkCircle, contentDescription = null) else Spin() })
        }
    }
    val said = up.obj("said")
    if (said?.optBoolean("allow") == true) {
        AlertDialog(
            onDismissRequest = { host.family(JSONObject().put("do", "PhoneUpdate").put("step", "installed").put("status", 3L).put("message", ""), "settings") },
            title = { Text(said.optString("title")) },
            text = { Text(said.optString("text")) },
            confirmButton = { TextButton(onClick = { host.activity?.let { Install.allow(it) } }) { Text(said.optString("go")) } },
            dismissButton = { TextButton(onClick = { host.family(JSONObject().put("do", "PhoneUpdate").put("step", "installed").put("status", 3L).put("message", ""), "settings") }) { Text(w("CfBack")) } },
        )
    } else said?.text("text")?.let { Banner(it, Sym.error, "bad", modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) }
}

@Composable
private fun Licences() {
    val text = remember { uniffi.eravon_mobile.thirdParty() }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Prose(text, mono = true)
    }
}

fun testHome(ui: Ui): Boolean = ui.settings?.obj("chainAdd")?.optBoolean("testMode") ?: false

private fun openNew(host: Host) {
    val ui = host.ui
    host.step("set-new", face = "settings")
    ui.newTest = testHome(ui)
    ui.wiz.wordsOpen = true
    ui.wiz.wordsSeen = false
    ui.newStep = 1
    ui.newAnswers = List(3) { "" }
    ui.newLabel = ""
    ui.wordsPage = "new"
}

fun leaveWords(host: Host) {
    val ui = host.ui
    when (ui.wordsPage) {
        "new" -> if (ui.newStep == 2) {
            ui.newStep = 1
            ui.newAnswers = List(3) { "" }
            return
        }
    }
    dropWords(host)
}

fun dropWords(host: Host) {
    when (host.ui.wordsPage) {
        "new" -> host.family(JSONObject().put("do", "DropFresh"), "settings")
        "reveal" -> host.family(JSONObject().put("do", "HideWords"), "settings")
    }
    closeWords(host.ui)
}

fun closeWords(ui: Ui) {
    ui.wordsPage = ""
    ui.newStep = 1
    ui.wiz.wordsOpen = false
    ui.wiz.wordsSeen = false
    ui.wiz.shown = emptyList()
}

@Composable
private fun WordsPage(host: Host) {
    val ui = host.ui
    val z = ui.wiz
    val busy = ui.flying("vault")
    Secure()
    var open by remember(ui.wordsPage, ui.newStep) { mutableStateOf(ui.wordsPage == "reveal") }
    val body = @Composable { content: @Composable () -> Unit ->
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 4.dp)) {
            content()
            Trouble(ui.troubleOn("settings"), inset = false)
            Busy(busy)
            Gap(16)
        }
    }
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f)) {
            when {
                ui.wordsPage == "reveal" || ui.wordsPage == "rotate" -> body {
                    WordsWarn()
                    WordBoard(z.shown, open, { open = true }, { open = false })
                }
                ui.wordsPage == "import" -> body {
                    ImportBoard(z.importWords, !busy) { z.importWords = it }
                    Gap(16)
                    Line(w("IdLabel"), ui.newLabel, { ui.newLabel = it }, hint = w("IdLabelExample"), enabled = !busy)
                    TestSwitch(ui, busy)
                }
                ui.newStep == 1 -> body {
                    StepCount(1, 2)
                    WordsWarn()
                    WordBoard(z.shown, open, { open = true; z.wordsSeen = true }, { open = false })
                }
                else -> body {
                    val picks = ui.vault?.obj("fresh")?.arr("picks")?.let { a -> (0 until a.length()).map { a.optInt(it) } }.orEmpty()
                    StepCount(2, 2)
                    CheckBoard(picks, ui.newAnswers, !busy) { k, typed -> ui.newAnswers = ui.newAnswers.toMutableList().also { it[k] = typed } }
                    Gap(16)
                    Line(w("IdLabel") + " · " + w("ProxyCellOptional"), ui.newLabel, { ui.newLabel = it }, hint = w("IdLabelExample"), enabled = !busy)
                    TestSwitch(ui, busy)
                }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
            if (ui.wordsPage == "new") Back(w("WizPrev"), !busy) { leaveWords(host) }
            Spacer(Modifier.weight(1f))
            when {
                ui.wordsPage == "reveal" || ui.wordsPage == "rotate" -> Next(w("WizFinish"), true) { leaveWords(host) }
                ui.wordsPage == "import" -> Next(w("IdImportTitle"), wordsReady(z.importWords) && !busy) {
                    val test = ui.newTest
                    host.step("set-import", "words" to z.importWords.joinToString(" "), "label" to ui.newLabel.trim(), "test" to onOff(test), face = "settings") { r -> born(ui, r, test) }
                }
                ui.newStep == 1 -> Next(w("IdDoCopied"), z.wordsSeen) { ui.newStep = 2 }
                else -> {
                    val picks = ui.vault?.obj("fresh")?.arr("picks")?.let { a -> (0 until a.length()).map { a.optInt(it) } }.orEmpty()
                    Next(w("IdDoConfirm"), picks.isNotEmpty() && ui.newAnswers.take(picks.size).all { it.isNotBlank() } && !busy) {
                        val test = ui.newTest
                        host.step("set-new-verify", "w" to ui.newAnswers.take(picks.size).joinToString(","), "label" to ui.newLabel.trim(), "test" to onOff(test), face = "settings") { r -> born(ui, r, test) }
                    }
                }
            }
        }
    }
}

private fun onOff(on: Boolean): String = if (on) "on" else "off"

private fun born(ui: Ui, r: JSONObject, test: Boolean) {
    if (!r.optBoolean("ok")) return
    closeWords(ui)
    if (test) ui.say(Words.fill("IdBornTest", w("ChainSepoliaFull")))
}

@Composable
private fun TestSwitch(ui: Ui, busy: Boolean) {
    Item(w("ChainTagTest"), sub = if (ui.newTest) w("ChainSepoliaFull") else "", enabled = !busy, onClick = { ui.newTest = !ui.newTest }, trailing = { Switch(checked = ui.newTest, onCheckedChange = { ui.newTest = it }, enabled = !busy) })
}

@Composable
private fun HomeMenu(host: Host, id: Long, enabled: Boolean) {
    var open by remember(id) { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }, enabled = enabled) { Icon(Sym.moreVert, contentDescription = w("ChainMakeHome")) }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(text = { Text(w("ChainMakeHome")) }, onClick = {
                open = false
                host.step("set-chain-home", "chain" to "$id", face = "settings")
            })
        }
    }
}
