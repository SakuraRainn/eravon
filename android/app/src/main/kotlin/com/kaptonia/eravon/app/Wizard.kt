package com.kaptonia.eravon.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

private val PHONE_STEPS = listOf("pin", "key", "network", "backup")

fun wizFace(ui: Ui, step: String): String = "wiz:$step:" + when (step) {
    "key" -> when {
        ui.wiz.importing -> "import"
        ui.wiz.restoring -> "restore"
        ui.wiz.confirming -> "confirm"
        else -> "main"
    }
    "network" -> if (ui.wiz.custom) "custom" else "pick"
    "backup" -> if (ui.wiz.exporting) "export" else "main"
    else -> "main"
}

fun wizardStep(ui: Ui): String? {
    if ((ui.export.waiting || ui.export.storing != null) && !ui.export.settings) return "backup"
    val wz = ui.wizard ?: return if (ui.vault?.optString("vault") == "absent") "pin" else null
    val at = wz.text("at")
    if (at != null && at != "backup") return at
    return if (ui.wiz.open && at == "backup") "backup" else null
}

private class Frame(val head: @Composable ColumnScope.() -> Unit, val face: String, val ui: Ui)

@Composable
private fun Frame.Page(left: (@Composable RowScope.() -> Unit)? = null, right: (@Composable RowScope.() -> Unit)? = null, body: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, top = 16.dp)) {
            head()
            body()
            Trouble(ui.troubleOn(face), inset = false)
            Gap(16)
        }
        if (left != null || right != null) Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
            left?.invoke(this)
            Spacer(Modifier.weight(1f))
            right?.invoke(this)
        }
    }
}

@Composable
fun WizardScreen(host: Host, act: MainActivity, step: String) {
    val ui = host.ui
    val wz = ui.wizard ?: JSONObject()
    val n = PHONE_STEPS.indexOf(step).coerceAtLeast(0)
    val face = wizFace(ui, step)
    val exitable = ui.vault?.text("anchor") != null && step != "pin"
    var asking by remember { mutableStateOf(false) }
    FaceOwns(ui, face)
    val z = ui.wiz
    val fresh = ui.vault?.optJSONObject("fresh") != null
    val back: (() -> Unit)? = when {
        step != "key" -> if (exitable) ({ host.step("wizard-exit") }) else null
        z.importing -> ({ z.importing = false })
        z.restoring -> ({ z.restoring = false })
        fresh && z.confirming -> ({ z.confirming = false; z.answers = List(3) { "" } })
        fresh && exitable -> ({ asking = true })
        fresh -> ({ dropFresh(host, face) })
        exitable -> ({ host.step("wizard-exit") })
        else -> null
    }
    BackHandler(enabled = back != null && !ui.flying("vault")) { back?.invoke() }
    val frame = Frame({
        if (exitable) Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), horizontalArrangement = Arrangement.End) {
            TextButton(onClick = { if (step == "key" && ui.vault?.obj("fresh") != null) asking = true else host.step("wizard-exit") }) { Text(w("WizExit")) }
        }
        Text(Words.fill("WizCount", "${n + 1}", "${PHONE_STEPS.size}"), fontSize = 14.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(bottom = 8.dp))
    }, face, ui)
    Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
        if (wz.optInt("pendingUrls") > 0) Banner(w("ToastLinkQueued"), Sym.addLink, "info", modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp))
        LinearProgressIndicator(progress = { (n + 1f) / PHONE_STEPS.size }, modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp))
        Column(Modifier.weight(1f)) {
            when (step) {
                "pin" -> frame.PinStep(host)
                "key" -> frame.KeyStep(host, act)
                "network" -> frame.NetworkStep(host)
                "backup" -> frame.BackupStep(host, act)
            }
        }
    }
    if (asking) AlertDialog(onDismissRequest = { asking = false }, modifier = Modifier.touches(), title = { Text(w("WizExitTitle")) },
        confirmButton = { TextButton(onClick = { asking = false }) { Text(w("WizExitKeep")) } },
        dismissButton = { TextButton(onClick = { asking = false; host.step("wizard-exit") }) { Text(w("WizExitGo")) } })
}

private fun dropFresh(host: Host, face: String) {
    val z = host.ui.wiz
    z.wordsOpen = false
    z.wordsSeen = false
    z.shown = emptyList()
    host.family(JSONObject().put("do", "DropFresh"), face)
}

@Composable
fun Next(label: String, enabled: Boolean, onClick: () -> Unit) = Button(onClick = onClick, enabled = enabled, modifier = Modifier.height(48.dp)) { Text(label, fontSize = 16.sp) }

@Composable
fun Back(label: String, enabled: Boolean = true, onClick: () -> Unit) = TextButton(onClick = onClick, enabled = enabled, modifier = Modifier.height(48.dp)) { Text(label, fontSize = 16.sp) }

@Composable
private fun Frame.PinStep(host: Host) {
    val z = ui.wiz
    val busy = ui.flying("vault")
    Page {
        Title(w("WizPinTitle"))
        NewPin(z.first, z.pin, !busy, { z.pin = it }, { z.first = it }, { pin, again ->
            z.first = ""
            host.family(JSONObject().put("do", "SetPin").put("pin", pin).put("again", again), wizFace(ui, "pin"))
        }, { ui.sayOn(wizFace(ui, "pin"), it) }, label = "IdPin")
        Busy(busy)
    }
}

@Composable
private fun Frame.KeyStep(host: Host, act: MainActivity) {
    val z = ui.wiz
    val v = ui.vault ?: return
    val busy = ui.flying("vault")
    val fresh = v.optJSONObject("fresh")
    when {
        z.importing -> Import(host)
        z.restoring -> FirstRestore(host, act)
        fresh != null -> Secure()
        else -> {}
    }
    when {
        z.importing -> {}
        z.restoring -> {}
        fresh != null && !z.confirming -> Page(
            left = if (ui.vault?.text("anchor") == null) ({ Back(w("WizPrev"), !busy) { dropFresh(host, wizFace(ui, "key")) } }) else null,
            right = {
                Next(w("IdDoCopied"), z.wordsSeen) {
                    z.confirming = true
                    z.wordsOpen = false
                    z.shown = emptyList()
                }
            },
        ) {
            Title(w("WizKeyTitle"))
            StepCount(1, 2)
            WordsWarn()
            WordBoard(z.shown, z.wordsOpen, {
                z.wordsOpen = true
                z.wordsSeen = true
                host.shownWords()
            }, { z.wordsOpen = false; z.shown = emptyList() })
        }
        fresh != null -> {
            val picks = fresh.optJSONArray("picks") ?: JSONArray()
            Page(
                left = { Back(w("WizPrev"), !busy) { z.confirming = false; z.answers = List(3) { "" } } },
                right = {
                    Next(w("IdDoConfirm"), !busy && z.answers.take(picks.length()).all { it.isNotBlank() }) {
                        val answers = JSONArray()
                        for (k in 0 until picks.length()) answers.put(JSONArray().put(picks.optInt(k)).put(z.answers[k]))
                        host.family(JSONObject().put("do", "ConfirmIdentity").put("answers", answers).put("label", z.label), wizFace(ui, "key"))
                    }
                },
            ) {
                Title(w("WizKeyTitle"))
                StepCount(2, 2)
                CheckBoard((0 until picks.length()).map { picks.optInt(it) }, z.answers, !busy) { k, typed -> z.answers = z.answers.toMutableList().also { it[k] = typed } }
                Busy(busy)
            }
        }
        else -> Page(right = {
            Next(w("WizardNext"), !busy) {
                when (z.pick) {
                    0 -> host.family(JSONObject().put("do", "NewIdentity"), wizFace(ui, "key"))
                    1 -> z.importing = true
                    else -> z.restoring = true
                }
            }
        }) {
            Title(w("WizKeyTitle"))
            Line(w("IdLabel") + " · " + w("ProxyCellOptional"), z.label, { z.label = it }, hint = w("IdLabelExample"))
            Gap(16)
            Column(Modifier.padding(start = 0.dp)) {
                Choice(w("WizDoGenerate"), z.pick == 0) { z.pick = 0 }
                Choice(w("IdDoImportExisting"), z.pick == 1) { z.pick = 1 }
                Choice(w("BackupRestoreTitle"), z.pick == 2, enabled = !busy) { z.pick = 2 }
            }
            Busy(busy)
        }
    }
}

@Composable
private fun Frame.Import(host: Host) {
    Secure()
    val z = ui.wiz
    val busy = ui.flying("vault")
    val ways = ui.vault?.optJSONArray("importWays")?.texts() ?: emptyList()
    Page(
        left = { Back(w("WizPrev"), !busy) { z.importing = false } },
        right = {
            Next(w("IdDoImportGo"), "words" in ways && wordsReady(z.importWords) && !busy) {
                host.family(JSONObject().put("do", "ImportIdentity").put("label", z.label).put("words", z.importWords.joinToString(" ")), wizFace(ui, "key"))
            }
        },
    ) {
        Title(w("WizKeyTitle"))
        if ("words" in ways) ImportBoard(z.importWords, !busy) { z.importWords = it }
        Busy(busy)
    }
}

@Composable
private fun Frame.FirstRestore(host: Host, act: MainActivity) {
    val z = ui.wiz
    val busy = ui.flying("vault")
    Page(
        left = { Back(w("WizPrev"), !busy) { z.restoring = false } },
        right = {
            Next(w("PinRecoverTitle"), z.restoreFile != null && z.restorePassword.isNotEmpty() && !busy) {
                host.family(JSONObject().put("do", "RestoreBackup").put("path", z.restoreFile!!.file.path).put("password", z.restorePassword).put("how", "first"), wizFace(ui, "key"))
            }
        },
    ) {
        Title(w("WizKeyTitle"))
        PickRow(w("DataBackupFile"), z.restoreFile) { act.pick { z.restoreFile = it } }
        Secret(w("BackupPasswordPlain"), z.restorePassword, { z.restorePassword = it }, enabled = !busy)
        Busy(busy)
    }
}

@Composable
private fun Frame.NetworkStep(host: Host) {
    val z = ui.wiz
    val net = ui.wizard?.optJSONObject("network") ?: JSONObject()
    val busy = net.optBoolean("busy") || net.optBoolean("checking")
    val layout = remember { uniffi.eravon_mobile.chainCells() }
    if (z.cells.isEmpty()) z.cells = layout.blank
    LaunchedEffect(net.optBoolean("checking"), z.customAsked) {
        if (z.custom && z.customAsked && !net.optBoolean("checking")) {
            host.wizChainLanded(z.cells) { landed -> if (landed) { z.custom = false; z.customAsked = false } }
        }
    }
    Page(
        left = if (z.custom) ({ Back(w("WizPrev"), !busy) { z.custom = false; z.customAsked = false } }) else null,
        right = {
            Next(w("WizardNext"), !busy) {
                when {
                    z.custom -> {
                        z.customAsked = true
                        host.family(JSONObject().put("do", "ChooseChain").put("cells", JSONArray(z.cells)), wizFace(ui, "network"))
                    }
                    z.test -> host.act("network", JSONObject().put("test", "on"), wizFace(ui, "network"))
                    z.pick == 3 -> z.custom = true
                    else -> host.act("network", JSONObject(), wizFace(ui, "network"))
                }
            }
        },
    ) {
        Title(w("SetNetwork"))
        if (z.custom) {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                for ((label, at, hint) in listOf(Triple("GoodsName", layout.name, null), Triple("SetChainId", layout.chain, null), Triple("BasisFrom", layout.from, null), Triple("NetRpcTitle", layout.nodes, "https://…"), Triple("NetLogIndexTitle", layout.indexes, null), Triple("ContractToken", layout.token, "0x…"))) {
                    Line(w(label), z.cells[at.toInt()], { typed -> z.cells = uniffi.eravon_mobile.chainTyped(z.cells, at, typed) }, hint = hint, enabled = !busy)
                }
            }
            net.text("checkSaid")?.takeIf { z.customAsked && !net.optBoolean("checking") }?.let { Trouble(it, inset = false) }
            val fixed = net.arr("fixed")
            if (fixed.length() > 0) {
                Text(w("PhoneFixedContracts"), fontSize = 14.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 24.dp, bottom = 4.dp))
                for (i in 0 until fixed.length()) fixed.optJSONArray(i)?.let { SheetKv(it.optString(0), short(it.optString(1)), mono = true) }
            }
        } else {
            Choice(w("ChainFactoryPick"), !z.test && z.pick != 3, enabled = !busy) { z.pick = 0 }
            Choice(w("SetTokensCustom"), !z.test && z.pick == 3, enabled = !busy) { z.pick = 3 }
            Gap(8)
            Item(w("ChainTagTest"), sub = if (z.test) w("ChainSepoliaFull") else "", enabled = !busy, onClick = { z.test = !z.test }, trailing = { Switch(checked = z.test, onCheckedChange = { z.test = it }, enabled = !busy) })
        }
        val said = net.optString("said")
        if (said.isNotEmpty()) Trouble(said, inset = false)
        Busy(busy)
    }
}

@Composable
private fun Frame.BackupStep(host: Host, act: MainActivity) {
    val wz = ui.wizard ?: JSONObject()
    val made = wz.text("backup")
    if (made != null && !ui.wiz.exporting) {
        Page(right = { Next(w("WizFinish"), true) { finish(host) } }) {
            Title(w("WizBackupTitle"))
            Item(w("Done"))
            Item(w("DataBackupFile"), sub = made.substringAfterLast('/'))
        }
        return
    }
    if (ui.wiz.exporting) {
        ExportForm(host) { ui.wiz.exporting = false }
        return
    }
    val carries = wz.optJSONArray("carries")
    Page(left = { Back(w("WizLaterDo")) { finish(host) } }, right = { Next(w("BackupExportTitle"), true) { ui.wiz.exporting = true; ui.export.clear() } }) {
        Title(w("WizBackupTitle"))
        Item(w("DataContent"), sub = carries?.let { Words.fill("BackupContent", it.optString(0), it.optString(1), it.optString(2)) } ?: w("SetNotRead"))
    }
}

private fun finish(host: Host) {
    host.ui.wiz.open = false
    host.ui.wiz.exporting = false
    host.ui.say(w("WizFinished"))
    host.wizardUp(null)
}

@Composable
private fun Frame.ExportForm(host: Host, done: () -> Unit) {
    val x = ui.export
    val busy = ui.flying("vault") || ui.flying("backup") || x.waiting
    Page(
        left = { Back(w("CfBack"), !busy) { x.clear(); done() } },
        right = {
            Next(w("IdExportGroup"), !busy && x.password.isNotEmpty() && x.again.isNotEmpty() && x.pin.length == PIN_LEN) {
                val out = host.dirs.fresh(host.dirs.outbox)
                val pin = x.pin
                x.pin = ""
                x.settings = false
                host.family(JSONObject().put("do", "ExportBackup").put("pin", pin).put("password", x.password).put("again", x.again).put("dir", out.path), wizFace(ui, "backup")) { got ->
                    if (got.optString("applied") == "Started") x.waiting = true else out.deleteRecursively()
                }
            }
        },
    ) {
        Title(w("WizBackupTitle"))
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Secret(w("BackupPasswordPlain"), x.password, { x.password = it }, enabled = !busy)
            Secret(w("BackupPasswordAgain"), x.again, { x.again = it }, enabled = !busy)
            Secret(w("IdPin"), x.pin, { x.pin = it }, enabled = !busy, max = PIN_LEN)
        }
        Busy(busy)
    }
}
