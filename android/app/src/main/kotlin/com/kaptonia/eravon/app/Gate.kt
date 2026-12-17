package com.kaptonia.eravon.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

@Composable
fun FaceOwns(ui: Ui, face: String) {
    DisposableEffect(face) {
        ui.onScreen = face
        if (ui.trouble?.first != face) ui.trouble = null
        onDispose { if (ui.onScreen == face) ui.onScreen = "" }
    }
}

fun gateFace(ui: Ui): String = "gate:${ui.card}:" + when {
    ui.gate.fromBackup -> "backup"
    ui.gate.byFile -> "file"
    else -> "main"
}

@Composable
fun GateScreen(host: Host, act: MainActivity) {
    val ui = host.ui
    FaceOwns(ui, gateFace(ui))
    val recovering = ui.card in listOf("recover", "keyfile", "dead")
    Column(Modifier.fillMaxSize().safeDrawingPadding().imePadding()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp)) {
            when (ui.card) {
                "passcode", "reseal" -> Passcode(host, act)
                "recover", "keyfile", "dead" -> Recover(host, act, locked = ui.card == "dead")
                "reset" -> Reset(host)
                "damaged" -> Damaged(host)
            }
        }
        if (recovering) RecoverKeys(host, locked = ui.card == "dead")
    }
}

@Composable
private fun Passcode(host: Host, act: MainActivity) {
    val ui = host.ui
    val g = ui.gate
    val busy = ui.flying("vault")
    val reseal = ui.card == "reseal"
    val bio = ui.bioOn && !reseal
    val focus = remember { FocusRequester() }
    val face = gateFace(ui)
    val trouble = ui.troubleOn(face)
    fun send(pin: String) {
        g.pin = ""
        host.family(JSONObject().put("do", if (reseal) "Reseal" else "Unlock").put("pin", pin), face)
    }
    fun byFinger() {
        host.bio.open(act) { got ->
            when (got) {
                is Bio.Opened.Pin -> {
                    g.bioSent = true
                    host.family(JSONObject().put("do", "Unlock").put("pin", got.pin), face)
                }
                is Bio.Opened.Voided -> {
                    ui.bioOn = false
                    ui.sayOn(face, w("BioVoided"))
                }
                is Bio.Opened.Failed -> ui.sayOn(face, got.why)
                is Bio.Opened.Cancelled -> focus.requestFocus()
            }
        }
    }
    LaunchedEffect(bio) {
        if (bio && !g.bioAsked) {
            g.bioAsked = true
            byFinger()
        } else if (!bio) {
            runCatching { focus.requestFocus() }
        }
    }
    Spacer(Modifier.height(40.dp))
    Text(w("PinGateTitle"), fontSize = 24.sp, lineHeight = 32.sp, modifier = Modifier.fillMaxWidth())
    Spacer(Modifier.height(24.dp))
    Secret(
        label = w("IdPin"),
        value = g.pin,
        onChange = { typed ->
            if (busy) return@Secret
            g.pin = typed
            if (!reseal) ui.sayOn(face, null)
            if (typed.length == PIN_LEN) send(typed)
        },
        enabled = !busy,
        isError = trouble != null && !busy,
        max = PIN_LEN,
        focus = focus,
        supporting = if (busy) null else trouble,
    )
    Busy(busy)
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
        if (bio && !busy) {
            TextButton(onClick = { byFinger() }) {
                Icon(Sym.fingerprint, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.size(8.dp))
                Text(w("BioUse"))
            }
        }
        Spacer(Modifier.weight(1f))
        TextButton(onClick = {
            g.recover = true
            host.turn()
        }) { Text(w("PinForgot")) }
    }
}

@Composable
fun NewPin(first: String, pin: String, enabled: Boolean, onPin: (String) -> Unit, onFirst: (String) -> Unit, onBoth: (String, String) -> Unit, said: (String?) -> Unit, label: String = "WizPinTitle") {
    Secret(
        label = w(if (first.isEmpty()) label else "PinAgain"),
        value = pin,
        onChange = { typed ->
            onPin(typed)
            said(null)
            if (typed.length == PIN_LEN) {
                if (first.isEmpty()) {
                    val why = uniffi.eravon_mobile.pinTrouble(typed)
                    onPin("")
                    if (why != null) said(w(why)) else onFirst(typed)
                } else {
                    onPin("")
                    onBoth(first, typed)
                }
            }
        },
        enabled = enabled,
        max = PIN_LEN,
        supporting = if (first.isEmpty()) w("PinRules") else null,
    )
}

@Composable
private fun Recover(host: Host, act: MainActivity, locked: Boolean) {
    val ui = host.ui
    val g = ui.gate
    val v = ui.vault ?: return
    val busy = ui.flying("vault")
    val face = gateFace(ui)
    val say = { t: String? -> ui.sayOn(face, t) }
    val kind = v.text("primaryKind")
    val byWords = kind == "words"
    val byFile = kind == "key-file" || (byWords && g.byFile)
    Spacer(Modifier.height(24.dp))
    Title(w(if (locked) "PinLockedTitle" else "PinRecoverTitle"), when {
        kind == null || g.fromBackup -> if (locked) w("GateLockedFive") else null
        else -> (if (locked) w("GateLockedFive") else "") + w(if (byWords && !g.byFile) "GateByWords" else "GateByFile")
    })
    val newPin = @Composable { onBoth: (String, String) -> Unit ->
        NewPin(g.first, g.pin, !busy, { g.pin = it }, { g.first = it }, onBoth, say)
    }
    when {
        g.fromBackup -> {
            PickRow(w("DataBackupFile"), g.file) { act.pick { g.file = it } }
            Secret(w("BackupPasswordPlain"), g.backupPassword, { g.backupPassword = it })
            if (g.file != null && g.backupPassword.isNotEmpty()) {
                newPin { pin, again ->
                    g.first = ""
                    host.family(JSONObject().put("do", "RestoreBackup").put("path", g.file!!.file.path).put("password", g.backupPassword).put("how", "locked").put("pin", pin).put("again", again), face)
                }
            }
        }
        byWords && !g.byFile -> {
            Secure()
            ImportBoard(g.words, !busy) { g.words = it }
            Spacer(Modifier.height(16.dp))
            if (wordsReady(g.words)) {
                newPin { pin, again ->
                    g.first = ""
                    host.family(JSONObject().put("do", "RecoverWords").put("words", g.words.joinToString(" ")).put("pin", pin).put("again", again), face)
                }
            }
            Spacer(Modifier.height(8.dp))
            Item(w("PinByFile"), onClick = { g.byFile = true; g.first = ""; g.pin = "" }, trailing = { Chev() })
        }
        byFile -> {
            PickRow(w("PhoneGateKeyFile"), g.file) { act.pick { g.file = it } }
            Secret(w("GateFilePassword"), g.filePassword, { g.filePassword = it })
            if (g.file != null && g.filePassword.isNotEmpty()) {
                newPin { pin, again ->
                    g.first = ""
                    host.family(JSONObject().put("do", "RecoverKeystore").put("path", g.file!!.file.path).put("password", g.filePassword).put("pin", pin).put("again", again), face)
                }
            }
        }
    }
    Busy(busy)
    Trouble(ui.troubleOn(face))
}

@Composable
private fun RecoverKeys(host: Host, locked: Boolean) {
    val ui = host.ui
    val g = ui.gate
    val busy = ui.flying("vault")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        if (!g.fromBackup) {
            OutlinedButton(onClick = { g.fromBackup = true; g.first = ""; g.pin = "" }, enabled = !busy) { Text(w("BackupRestoreTitle")) }
        }
        Spacer(Modifier.weight(1f))
        if (!locked || g.fromBackup || g.byFile) {
            TextButton(onClick = {
                if (g.fromBackup || g.byFile) {
                    g.fromBackup = false
                    g.byFile = false
                    g.first = ""
                    g.pin = ""
                } else {
                    g.back()
                    host.turn()
                }
            }, enabled = !busy) { Text(w("CfBack")) }
        }
    }
}

@Composable
fun PickRow(label: String, picked: Picked?, onPick: () -> Unit) {
    Group { Row2(label, picked?.name ?: w("PickFile"), onClick = onPick) }
    Spacer(Modifier.height(8.dp))
}

@Composable
private fun Reset(host: Host) {
    val ui = host.ui
    Spacer(Modifier.height(24.dp))
    Title(w("PinLockedTitle"), w("PinEmptySay"))
    Trouble(ui.troubleOn(gateFace(ui)))
    Button(onClick = { host.family(JSONObject().put("do", "ResetEmptyKeybox"), gateFace(ui)) }, modifier = Modifier.fillMaxWidth()) { Text(w("PinDoReset")) }
}

@Composable
private fun Damaged(host: Host) {
    val ui = host.ui
    val g = ui.gate
    val f = ui.vault?.optJSONObject("damaged") ?: JSONObject()
    Spacer(Modifier.height(24.dp))
    Title(w("VaultDamagedTitle"), f.optString("human"))
    Text(f.optString("detail"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Spacer(Modifier.height(24.dp))
    OutlinedButton(onClick = { host.asidePlan() }, modifier = Modifier.fillMaxWidth()) { Text(w("GateAside")) }
    val plan = g.aside
    if (plan != null && !plan.optBoolean("ok")) {
        val pf = plan.optJSONObject("fault") ?: JSONObject()
        Trouble(pf.optString("human"))
    }
    Trouble(ui.troubleOn(gateFace(ui)))
    if (plan != null && plan.optBoolean("ok")) {
        AlertDialog(
            onDismissRequest = { g.aside = null },
            modifier = Modifier.touches(),
            title = { Text(w("GateAside")) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Labelled(w("GateAsideMoves"), plan.optString("moves"))
                    Labelled(w("GateAsideKeeps"), plan.text("keeps") ?: w("GateAsideKeepsNone"))
                    Labelled(w("GateAsideBack"), w("PhoneGateAsideBackSay"))
                }
            },
            confirmButton = {
                Button(onClick = {
                    g.aside = null
                    host.family(JSONObject().put("do", "SetMachineAside"), gateFace(ui))
                }, colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error)) { Text(w("GateAsideGo")) }
            },
            dismissButton = { TextButton(onClick = { g.aside = null }) { Text(w("CfBack")) } },
        )
    }
}

@Composable
fun Labelled(label: String, value: String) {
    Column {
        Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(value, style = MaterialTheme.typography.bodyMedium)
    }
}
