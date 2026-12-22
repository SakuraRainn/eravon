package com.kaptonia.eravon.app

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Badge
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.animateScrollBy
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.File
import java.time.Instant
import java.time.ZoneId

data class Letter(val id: String, val mine: Boolean, val at: Long, val unread: Boolean, val system: Boolean)

sealed class ChatRow {
    data class Day(val text: String) : ChatRow()
    object NewLine : ChatRow()
    data class Item(val index: Int) : ChatRow()
}

enum class Ticks { NONE, SENDING, ONE, TWO }

object ChatLayout {
    fun arrange(letters: List<Letter>, dayOf: (Long) -> String): List<ChatRow> {
        val out = ArrayList<ChatRow>()
        var day: String? = null
        var marked = false
        letters.forEachIndexed { i, l ->
            val d = dayOf(l.at)
            if (d != day) {
                out.add(ChatRow.Day(d))
                day = d
            }
            if (!marked && l.unread && !l.mine) {
                out.add(ChatRow.NewLine)
                marked = true
            }
            out.add(ChatRow.Item(i))
        }
        return out
    }

    fun ticks(states: List<String>): Ticks = when {
        states.any { it == "sending" } -> Ticks.SENDING
        states.isNotEmpty() && states.all { it == "received" } -> Ticks.TWO
        states.any { it == "delivered" || it == "received" } -> Ticks.ONE
        else -> Ticks.NONE
    }

    fun failed(states: List<String>): Boolean = states.any { it !in listOf("delivered", "received", "sending") }

    fun order(seats: List<Pair<String, Boolean>>): List<Int> {
        val rank = mapOf("buyer" to 1, "seller" to 2, "judge" to 3)
        return seats.indices.sortedWith(compareBy({ !seats[it].second }, { rank[seats[it].first] ?: 4 }))
    }

    fun keys(rows: List<ChatRow>, idOf: (Int) -> String): List<String> {
        val seen = HashSet<String>()
        return rows.mapIndexed { i, r ->
            val k = when (r) {
                is ChatRow.Day -> "day:" + r.text
                is ChatRow.NewLine -> "new"
                is ChatRow.Item -> idOf(r.index).ifEmpty { "row:$i" }
            }
            if (seen.add(k)) k else "$k#$i".also { seen.add(it) }
        }
    }

    fun stop(rows: List<ChatRow>): Int {
        val n = rows.indexOfFirst { it is ChatRow.NewLine }
        return if (n >= 0) n else (rows.size - 1).coerceAtLeast(0)
    }
}

private fun seatWord(seat: String): String = when (seat) {
    "buyer" -> w("IdSeatGrantee")
    "seller" -> w("IdSeatAuthor")
    "judge" -> w("PlCands")
    else -> ""
}

private fun named(o: JSONObject?): String = o?.optString("label").orEmpty().ifEmpty { short(o?.optString("address").orEmpty()) }

private fun whyWord(why: String): String = when (why) {
    "noJudge" -> w("PhoneErrEJUDGENONE")
    "noReceiveKey" -> Words.fill("MsgEvOn", w("MsgWhyNoReceiveKey"))
    "judgeNoDocument" -> Words.fill("MsgEvOn", w("MsgWhyNoDocument"))
    "judgeLedgerUnread" -> Words.fill("MsgEvOn", w("MsgWhyLedgerUnread"))
    "judgeLedgerHoles" -> Words.fill("MsgEvOn", w("MsgWhyLedgerHoles"))
    "judgeKeyUnusable" -> Words.fill("MsgEvOn", w("MsgWhyKeyUnusable"))
    "caseEnded" -> w("MsgEvEnded")
    "reselect" -> w("MsgWhyReselect")
    "notMember" -> w("MsgWhyNotMember")
    "judgeClosed" -> w("MsgWhyJudgeClosed")
    "judgeNotSetUp" -> w("MsgWhyJudgeNone")
    "conflict" -> w("MsgWhyConflict")
    "filesMedia" -> w("MsgStationMedia")
    "tooLarge" -> w("MsgWhyTooLarge")
    "filesTooLarge" -> w("MsgDBig")
    "filesDown" -> w("ErrEMSGFILESDOWN")
    else -> w("MsgStationDown")
}

private fun stateWord(d: JSONObject, evidence: Boolean): String {
    d.optString("line").takeIf { it.isNotEmpty() }?.let { return it }
    d.optString("said").takeIf { it.isNotEmpty() }?.let { return it }
    val role = seatWord(d.optString("seat"))
    val why = d.optString("why")
    return when (d.optString("state")) {
        "delivered" -> w("MsgDelivered")
        "received" -> w("MsgEvReceived")
        "sending" -> w("MsgSending")
        "none" -> if (evidence) Words.fill("MsgDNone", role) else role + w("MsgDNoneResend")
        "off", "closed" -> role + w("MsgStateClosed")
        "stopped" -> w("MsgJudgeSwap")
        "notCurrent" -> w("MsgDNotCurrent")
        "held" -> w("MsgEvHeld")
        "ended" -> w("MsgEvEnded")
        "conflict" -> w("MsgWhyConflict")
        else -> Words.fill("MsgFailed", when (why) {
            "filesMedia" -> w("ErrEMSGFILESMEDIA")
            "tooLarge" -> w("MsgDBig")
            "filesRefused" -> w("MsgDFilesRefused")
            "relayRefused", "authRefused" -> Words.fill("MsgDRelayRefused", role)
            else -> Words.fill("MsgDRelay", role)
        })
    }
}

private fun local(at: Long) = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault())

fun chatDay(at: Long, now: Long = System.currentTimeMillis() / 1000): String {
    val d = local(at).toLocalDate()
    return if (d == local(now).toLocalDate()) w("DateToday") else Words.fill("MsgDay", d.monthValue.toString(), d.dayOfMonth.toString())
}

fun chatClock(at: Long): String {
    val t = local(at)
    return "%02d:%02d".format(t.hour, t.minute)
}

fun chatUnread(ui: Ui): Int = ui.orders?.obj("shown")?.obj("chat")?.optInt("unread") ?: 0

fun chatMuted(ui: Ui): Boolean = ui.orders?.obj("shown")?.obj("chat")?.optBoolean("muted") ?: false

fun chatCase(ui: Ui): Boolean = ui.orders?.obj("shown")?.obj("chat")?.optBoolean("case") ?: false

@Composable
fun UnreadBadge(n: Int, muted: Boolean, motion: JSONObject? = null) {
    val c = MaterialTheme.colorScheme
    Badge(modifier = Modifier.bumped(motion, n), containerColor = if (muted) c.outlineVariant else c.primaryContainer, contentColor = if (muted) c.onSurfaceVariant else c.onPrimaryContainer) { Text("$n") }
}

@Composable
fun BellOff(tint: Color, side: Int = 24) {
    Box(Modifier.size(side.dp).drawWithContent {
        drawContent()
        drawLine(tint, Offset(size.width * 0.16f, size.height * 0.12f), Offset(size.width * 0.86f, size.height * 0.88f), 2.dp.toPx())
    }) { Icon(Sym.notifications, contentDescription = null, tint = tint, modifier = Modifier.size(side.dp)) }
}

private fun picking(ui: Ui) = ui.post?.obj("shown")?.optBoolean("picking") == true

private fun picked(ui: Ui): List<String> = ui.post?.obj("shown")?.arr("picked")?.let { a -> (0 until a.length()).map { a.optString(it) } } ?: emptyList()

private fun chatInstance(ui: Ui): String {
    val shown = ui.post?.obj("shown") ?: JSONObject()
    return shown.optString("open").ifEmpty { shown.optString("instance") }
}

private fun chatLine(ui: Ui): String = ui.post?.obj("shown")?.optString("line").orEmpty().ifEmpty { "all" }

fun chatPicking(ui: Ui): Boolean = ui.page == "chat" && picking(ui)

@Composable
fun ChatBarActions(host: Host) {
    val ui = host.ui
    val lines = ui.post?.obj("shown")?.obj("lines") ?: return
    if (!lines.optBoolean("setUp") || lines.optBoolean("company") || !lines.optBoolean("on", true)) return
    val instance = chatInstance(ui)
    val muted = lines.optBoolean("muted")
    val receiving = lines.optBoolean("receiving")
    IconButton(onClick = { host.step("msg-mute", "instance" to instance, "on" to (!muted).toString(), face = "chat") }) {
        if (muted) BellOff(MaterialTheme.colorScheme.onSurfaceVariant) else Icon(Sym.notifications, contentDescription = w("MsgMute"))
    }
    Box {
        var open by remember { mutableStateOf(false) }
        IconButton(onClick = { open = true }) { Icon(Sym.moreVert, contentDescription = w("PhoneMore")) }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(text = { Text(w("MsgMoreEvidence")) }, onClick = { open = false; host.step("msg-pick", "instance" to instance, "line" to chatLine(ui), "on" to "true", face = "chat") })
            DropdownMenuItem(text = { Text(w("MsgMoreClose")) }, enabled = receiving, onClick = { open = false; ui.dialog = "msg-close" })
        }
    }
}

@Composable
fun ChatPickBar(host: Host) {
    val ui = host.ui
    val n = picked(ui).size
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().background(c.surfaceContainer).statusBarsPadding().height(64.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { host.step("msg-pick", "instance" to chatInstance(ui), "line" to chatLine(ui), "on" to "false", face = "chat") }) { Icon(Sym.close, contentDescription = w("CfBack")) }
        Text(if (n > 0) Words.fill("MsgSelN", n.toString()) else w("MsgSelHint"), fontSize = 22.sp, lineHeight = 28.sp, modifier = Modifier.weight(1f).padding(start = 8.dp))
        TextButton(enabled = n > 0, onClick = { ui.dialog = "msg-evidence"; host.step("msg-evidence", "instance" to chatInstance(ui), "messages" to picked(ui).joinToString(","), face = "chat") }) { Text(w("MsgEvShort")) }
    }
}

@Composable
private fun MemberChip(m: JSONObject, onClick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val me = m.optBoolean("me")
    val seat = m.optString("seat")
    val icon = when (seat) {
        "seller" -> Sym.handshake
        "judge" -> Sym.gavel
        else -> Sym.contacts
    }
    val st = when (m.optString("state")) {
        "none" -> w("MsgStateNone")
        "closed", "off" -> w("MsgStateClosed")
        else -> ""
    }
    val label = if (me) w("MsgMe") + " · " + seatWord(seat) else named(m) + " · " + seatWord(seat)
    if (me) {
        Surface(shape = RoundedCornerShape(8.dp), border = androidx.compose.foundation.BorderStroke(1.dp, c.outlineVariant), modifier = Modifier.height(32.dp)) {
            Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
                Text(label, maxLines = 1, fontSize = 14.sp, modifier = Modifier.padding(start = 8.dp))
            }
        }
        return
    }
    AssistChip(
        onClick = onClick,
        enabled = true,
        label = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(label, maxLines = 1, fontFamily = if (!me && m.optString("label").isEmpty()) FontFamily.Monospace else FontFamily.Default)
                if (!me && st.isNotEmpty()) Text(" · $st", color = c.onSurfaceVariant)
            }
        },
        leadingIcon = { Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp)) },
        shape = RoundedCornerShape(8.dp),
        border = AssistChipDefaults.assistChipBorder(enabled = true, borderColor = c.outlineVariant),
        modifier = Modifier.height(32.dp).let { if (me) it else it },
    )
}

@Composable
private fun DaySep(text: String) {
    Text(text, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 4.dp))
}

@Composable
private fun NewSep(motion: JSONObject?, key: String) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().fadingIn(motion, key).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        HorizontalDivider(Modifier.weight(1f), color = c.primary.copy(alpha = 0.4f))
        Text(w("MsgRemind"), fontSize = 12.sp, lineHeight = 16.sp, color = c.primary, fontWeight = FontWeight.Medium, modifier = Modifier.padding(horizontal = 12.dp))
        HorizontalDivider(Modifier.weight(1f), color = c.primary.copy(alpha = 0.4f))
    }
}

@Composable
private fun SysRow(text: String, warn: Boolean) {
    val c = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth().padding(vertical = 6.dp), contentAlignment = Alignment.Center) {
        Text(text, fontSize = 12.sp, lineHeight = 16.sp, color = if (warn) c.onErrorContainer else c.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.background(if (warn) c.errorContainer else c.surfaceContainerHigh, RoundedCornerShape(12.dp)).padding(horizontal = 12.dp, vertical = 4.dp))
    }
}

private fun systemWord(m: JSONObject): Pair<String, Boolean> {
    val s = m.obj("system") ?: JSONObject()
    val who = seatWord(m.obj("from")?.optString("seat").orEmpty())
    return when (s.optString("event")) {
        "judgeAdded" -> (if (s.optString("class") == "verifier") w("MsgVerifierAdded") else w("MsgJudgeAdded")) to false
        "selfClosed" -> w("MsgSelfClosed") to false
        "selfReopened" -> w("MsgSelfReopened") to false
        "memberClosed" -> Words.fill("MsgMemberClosed", who) to false
        "judgeOn" -> w("MsgJudgeOn") to false
        "judgeSwap" -> w("MsgJudgeSwap") to false
        "evidenceIn" -> Words.fill("MsgEvSentSys", who) to false
        "setUpDone" -> w("MsgSetUpDone") to false
        "lockCatch" -> Words.fill("MsgLockCatch", s.optLong("n").toString()) to false
        else -> Words.fill("MsgMemberReopened", who) to false
    }
}

@Composable
private fun TickMark(t: Ticks, tint: Color, pop: Modifier = Modifier) {
    when (t) {
        Ticks.SENDING -> Spin(12, 1)
        Ticks.ONE -> Text("✓", fontSize = 12.sp, lineHeight = 16.sp, color = tint, modifier = pop)
        Ticks.TWO -> Text("✓✓", fontSize = 12.sp, lineHeight = 16.sp, color = tint, modifier = pop)
        Ticks.NONE -> {}
    }
}

@Composable
private fun FileCard(m: JSONObject, mine: Boolean, moving: String, moved: JSONObject?, onFetch: () -> Unit, onOpen: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val f = m.obj("file") ?: JSONObject()
    val state = f.optString("state")
    val kept = f.optString("path").isNotEmpty()
    val bad = when (state) {
        "bad" -> w("MsgFileBad")
        "gone" -> w("MsgFileGone")
        else -> ""
    }
    val fetched = kept && (state == "fetched" || mine)
    val share = moved?.takeIf { moving.isNotEmpty() && !it.isNull("percent") }?.optInt("percent")
    val said = if (share != null) Words.fill("MsgMovedShare", share.toString(), uniffi.eravon_mobile.sizeSaid(Words.lang, (moved?.optLong("total") ?: 0L).toULong())) else moving
    Column(Modifier.widthIn(max = 280.dp)) {
    Row(Modifier.clickable(enabled = fetched, onClick = onOpen).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(40.dp).background(if (mine) c.primary.copy(alpha = 0.12f) else c.surfaceContainerHighest, RoundedCornerShape(12.dp)), contentAlignment = Alignment.Center) {
            when {
                share != null -> {
                    androidx.compose.material3.CircularProgressIndicator(progress = { share / 100f }, modifier = Modifier.size(26.dp), color = c.primary, strokeWidth = 2.dp, trackColor = c.primary.copy(alpha = 0.18f))
                    WayArrow(mine && m.obj("delivery")?.optBoolean("sending") == true, c.primary)
                }
                moving.isNotEmpty() -> androidx.compose.material3.CircularProgressIndicator(Modifier.size(26.dp), color = c.primary, strokeWidth = 2.dp)
                else -> Icon(Sym.description, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(20.dp))
            }
        }
        Column(Modifier.weight(1f, fill = false).padding(start = 12.dp)) {
            Text(f.optString("name"), fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (!mine && fetched) Icon(Sym.checkCircle, contentDescription = null, tint = c.primary, modifier = Modifier.size(14.dp).padding(end = 2.dp))
                Text(said.ifEmpty { bad.ifEmpty { uniffi.eravon_mobile.sizeSaid(Words.lang, f.optLong("bytes").toULong()) } }, fontSize = 13.sp, lineHeight = 18.sp, color = if (bad.isEmpty() || moving.isNotEmpty()) c.onSurfaceVariant else c.error)
            }
        }
        if (!mine && !fetched && bad.isEmpty() && moving.isEmpty()) IconButton(onClick = onFetch) { Icon(Sym.download, contentDescription = w("MsgDownload")) }
    }
    }
}

@Composable
private fun WayArrow(up: Boolean, colour: androidx.compose.ui.graphics.Color) {
    androidx.compose.foundation.Canvas(Modifier.size(12.dp)) {
        val s = if (up) -1f else 1f
        val cx = size.width / 2f
        val cy = size.height / 2f
        val u = size.height / 12f
        val w = 1.75f * u
        val tip = androidx.compose.ui.geometry.Offset(cx, cy + 5.5f * u * s)
        drawLine(colour, androidx.compose.ui.geometry.Offset(cx, cy - 5.5f * u * s), tip, w, androidx.compose.ui.graphics.StrokeCap.Round)
        drawLine(colour, androidx.compose.ui.geometry.Offset(cx - 4f * u, cy + 1.5f * u * s), tip, w, androidx.compose.ui.graphics.StrokeCap.Round)
        drawLine(colour, androidx.compose.ui.geometry.Offset(cx + 4f * u, cy + 1.5f * u * s), tip, w, androidx.compose.ui.graphics.StrokeCap.Round)
    }
}

@Composable
private fun EvidenceCard(m: JSONObject, mine: Boolean, step: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val e = m.obj("evidence") ?: JSONObject()
    val state = e.optString("state")
    val chained = !mine || e.optBoolean("chained")
    val pill = if (!mine) w("MsgEvReceived") else if (chained) w("MsgEvOnChain") else w("QueueWaiting")
    val n = e.optLong("messages")
    val nf = e.optLong("files")
    val what = when {
        n > 0 && nf > 0 -> Words.fill("MsgEvNF", n.toString(), nf.toString())
        n > 0 -> Words.fill("MsgEvN", n.toString())
        else -> Words.fill("BoFilesN", nf.toString())
    }
    Row(Modifier.widthIn(max = 280.dp).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(40.dp).background(c.tertiaryContainer, RoundedCornerShape(12.dp)), contentAlignment = Alignment.Center) {
            Icon(Sym.gavel, contentDescription = null, tint = c.onTertiaryContainer, modifier = Modifier.size(20.dp))
        }
        Column(Modifier.padding(start = 12.dp)) {
            Text(if (e.optString("from") == "delivery") w("BoTabDelivery") else w("OrdersEvidence"), fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium)
            Text(what, fontSize = 13.sp, lineHeight = 18.sp, color = c.onSurfaceVariant)
            Row(step, verticalAlignment = Alignment.CenterVertically) {
                if (!chained) Spin(12, 1)
                Text(pill, fontSize = 12.sp, lineHeight = 16.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(start = if (chained) 0.dp else 4.dp))
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Bubble(host: Host, act: MainActivity, m: JSONObject, group: Boolean, pickingNow: Boolean, chosen: Boolean, onDelivery: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val ui = host.ui
    val from = m.obj("from")
    val mine = from?.optBoolean("me") == true
    val kind = m.optString("kind")
    val id = m.optString("id")
    val instance = chatInstance(ui)
    val to = m.obj("delivery")?.arr("to")?.objects() ?: emptyList()
    val states = to.map { it.optString("state") }
    val pickable = kind == "text" || kind == "file"
    var copyMenu by remember { mutableStateOf(false) }
    val toggle = { host.step("msg-pick", "instance" to instance, "line" to chatLine(ui), "message" to id, face = "chat") }
    val motion = motionOf(ui)
    Row(
        Modifier.fillMaxWidth().entering(motion, instance, id).background(if (chosen) c.primary.copy(alpha = 0.08f) else Color.Transparent).let { if (pickingNow && pickable) it.clickable { toggle() } else it }.padding(vertical = 3.dp),
        verticalAlignment = Alignment.Top,
    ) {
        if (pickingNow) Checkbox(checked = chosen, onCheckedChange = { toggle() }, enabled = pickable)
        Column(Modifier.weight(1f), horizontalAlignment = if (mine) Alignment.End else Alignment.Start) {
            if (!mine && group) Row(Modifier.padding(start = 12.dp, bottom = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                val seat = from?.optString("seat").orEmpty()
                Text(if (seat.isEmpty()) named(from) else named(from) + " · " + seatWord(seat), fontSize = 12.sp, lineHeight = 16.sp, color = c.onSurfaceVariant)
                if (seat == "judge" && from?.optBoolean("former") == true) Text(w("MsgFormerJudge"), fontSize = 11.sp, lineHeight = 14.sp, color = c.onSurfaceVariant, modifier = Modifier.padding(start = 6.dp).background(c.surfaceContainerHighest, RoundedCornerShape(6.dp)).padding(horizontal = 6.dp, vertical = 1.dp))
            }
            val shape = if (mine) RoundedCornerShape(18.dp, 18.dp, 4.dp, 18.dp) else RoundedCornerShape(18.dp, 18.dp, 18.dp, 4.dp)
            Box {
                Surface(
                    color = if (mine) c.primaryContainer else c.surfaceContainerHigh,
                    contentColor = if (mine) c.onPrimaryContainer else c.onSurface,
                    shape = shape,
                    modifier = Modifier.widthIn(max = 300.dp).combinedClickable(enabled = !pickingNow, onClick = {}, onLongClick = { if (kind == "text") copyMenu = true }),
                ) {
                    Column {
                        when (kind) {
                            "file" -> FileCard(m, mine, when {
                                mine && m.obj("delivery")?.optBoolean("sending") == true -> w("MsgUploading")
                                ui.post?.obj("shown")?.optString("fetching") == id -> w("MsgDownloading")
                                else -> ""
                            }, ui.post?.obj("shown")?.arr("moving")?.objects()?.firstOrNull { it.optString("id") == id }, onFetch = { if (pickingNow) toggle() else host.step("msg-fetch", "instance" to instance, "message" to id, face = "chat") }, onOpen = { if (pickingNow) toggle() else m.obj("file")?.optString("path")?.takeIf { it.isNotEmpty() }?.let { act.view(File(it)) } })
                            "evidence" -> EvidenceCard(m, mine, Modifier.popping(motion, "stepped", instance, id))
                            else -> Text(m.optString("text"), fontSize = 16.sp, lineHeight = 22.sp, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 8.dp))
                        }
                        if (kind == "file" && m.optString("text").isNotEmpty()) Text(m.optString("text"), fontSize = 16.sp, lineHeight = 22.sp, modifier = Modifier.widthIn(max = 280.dp).padding(start = 14.dp, end = 14.dp))
                        Row(Modifier.align(Alignment.End).let { if (mine && !pickingNow && to.isNotEmpty()) it.clickable(onClick = onDelivery) else it }.padding(start = 14.dp, end = 12.dp, bottom = 6.dp, top = if (kind == "text") 2.dp else 0.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            if (m.optLong("at") > 0) Text(chatClock(m.optLong("at")), fontSize = 11.sp, lineHeight = 14.sp, color = (if (mine) c.onPrimaryContainer else c.onSurfaceVariant).copy(alpha = 0.72f))
                            if (mine) TickMark(ChatLayout.ticks(states), c.onPrimaryContainer.copy(alpha = 0.72f), Modifier.popping(motion, "ticked", instance, id))
                        }
                    }
                }
                DropdownMenu(expanded = copyMenu, onDismissRequest = { copyMenu = false }) {
                    DropdownMenuItem(text = { Text(w("OrdersCopy")) }, leadingIcon = { Icon(Sym.contentCopy, contentDescription = null) }, onClick = { copyMenu = false; act.copy(m.optString("text")) })
                }
            }
            if (mine && to.any { it.optString("said").isNotEmpty() }) {
                Row(Modifier.clickable(onClick = onDelivery).padding(top = 2.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Sym.error, contentDescription = null, tint = c.error, modifier = Modifier.size(14.dp))
                    Text(to.firstOrNull { it.optString("said").isNotEmpty() }?.optString("said") ?: w("MsgNotDelivered"), fontSize = 12.sp, lineHeight = 16.sp, color = c.error, modifier = Modifier.padding(start = 4.dp))
                }
            }
        }
    }
}

@Composable
private fun DeliverySheet(host: Host, m: JSONObject, onClose: () -> Unit) {
    val ui = host.ui
    val fresh = ui.post?.obj("shown")?.obj("list")?.arr("messages")?.objects()?.firstOrNull { it.optString("id") == m.optString("id") } ?: m
    val to = fresh.obj("delivery")?.arr("to")?.objects() ?: emptyList()
    val resending = ui.post?.obj("shown")?.obj("resending")?.takeIf { it.optString("message") == m.optString("id") }?.optString("to")
    BottomSheet(onClose, title = w("MsgDeliveryTitle")) {
        for (d in to) {
            val st = d.optString("state")
            val mark = when (st) {
                "received" -> "✓✓"
                "delivered" -> "✓"
                else -> ""
            }
            val busy = resending != null && (resending.isEmpty() || resending.equals(d.optString("address"), ignoreCase = true))
            Item(
                named(d) + " · " + seatWord(d.optString("seat")),
                sub = if (busy) w("MsgResending") else (if (mark.isEmpty()) "" else "$mark ") + stateWord(d, fresh.optString("kind") == "evidence"),
                subTint = if (busy || st in listOf("delivered", "received", "sending")) null else MaterialTheme.colorScheme.error,
                trailing = when {
                    busy -> ({ Spin(16, 2) })
                    d.optBoolean("resend") -> ({ TextButton(onClick = { host.step("msg-resend", "instance" to chatInstance(ui), "message" to fresh.optString("id"), "to" to d.optString("address"), face = "chat") }) { Text(w("MsgResend")) } })
                    d.optBoolean("settings") -> ({ TextButton(onClick = { onClose(); host.go("settings"); host.section("notify") }) { Text(w("PhoneAllowGo")) } })
                    else -> null
                },
            )
        }
        Text(w("MsgDeliveryNote"), fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
        SheetKeys(w("ToastClose"), onClose)
    }
}

@Composable
private fun MemberSheet(host: Host, act: MainActivity, m: JSONObject, onClose: () -> Unit) {
    val address = m.optString("address")
    val label = m.optString("label")
    var typed by remember(address) { mutableStateOf(label) }
    val busy = host.ui.flying("order")
    BottomSheet(onClose, title = w("CandsRename")) {
        SheetKv(w("Address"), address, mono = true)
        Item(w("IdDoCopy"), lead = Sym.contentCopy, onClick = { act.copy(address) })
        Line(w("BookColName"), typed, { typed = it }, hint = w(if (typed.isBlank() && label.isNotEmpty()) "BookWillRemove" else if (label.isEmpty()) "BookWillSave" else "BookInBook"))
        val args = mutableListOf("instance" to chatInstance(host.ui), "label" to typed.trim())
        if (m.optString("seat") == "judge") {
            args.add("role" to "judge")
            args.add("to" to address)
        }
        SheetKeys(w("ReadNetSave"), { host.step("order-label", *args.toTypedArray(), face = "chat") { if (it.optBoolean("ok")) { host.step("msg-list", "instance" to chatInstance(host.ui), "line" to chatLine(host.ui), face = "chat"); onClose() } } }, enabled = !busy && typed.trim() != label, busy = busy)
    }
}

@Composable
private fun SetUpCard(icon: ImageVector, title: String, sub: String, key: String?, tonal: Boolean, busy: Boolean = false, onKey: () -> Unit) {
    val c = MaterialTheme.colorScheme
    OutlinedCard(Modifier.fillMaxWidth().padding(16.dp)) {
        Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.size(52.dp).background(c.primaryContainer, RoundedCornerShape(16.dp)), contentAlignment = Alignment.Center) { Icon(icon, contentDescription = null, tint = c.onPrimaryContainer) }
            Text(title, fontSize = 18.sp, lineHeight = 24.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 16.dp))
            Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 8.dp))
            if (key != null) {
                Spacer(Modifier.height(20.dp))
                if (tonal) FilledTonalButton(onClick = onKey, enabled = !busy) { Text(key) } else Button(onClick = onKey, enabled = !busy) {
                    if (busy) Spin(16, 2)
                    Text(key, modifier = Modifier.padding(start = if (busy) 8.dp else 0.dp))
                }
            }
        }
    }
}

@Composable
fun ChatPage(host: Host, act: MainActivity) {
    val ui = host.ui
    val shown = ui.post?.obj("shown") ?: JSONObject()
    val instance = chatInstance(ui)
    val line = chatLine(ui)
    val lines = if (shown.optString("instance").equals(instance, ignoreCase = true)) shown.obj("lines") else null
    LaunchedEffect(instance) {
        if (instance.isNotEmpty()) {
            host.step("msg-list", "instance" to instance, "line" to line, face = "chat")
            host.step("msg-status", "quiet" to "true", face = "chat")
        }
    }
    if (lines == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Spin() }
        return
    }
    if (lines.has("refused")) {
        Empty(lines.optString("said"))
        return
    }
    val busyPost = shown.optBoolean("busy")
    val c = MaterialTheme.colorScheme
    val company = lines.optBoolean("company")
    val setUp = lines.optBoolean("setUp")
    val masterOn = lines.optBoolean("on", true)
    val live = setUp && masterOn && !company
    val muted = lines.optBoolean("muted")
    val receiving = lines.optBoolean("receiving")
    val pickingNow = picking(ui)
    val chosen = picked(ui)
    val members = lines.arr("members").objects().filter { line == "all" || it.optBoolean("me") || it.arr("lines").let { a -> (0 until a.length()).any { i -> a.optString(i) == line } } }.filter { !(company && it.optBoolean("me")) }
    val ordered = ChatLayout.order(members.map { it.optString("seat") to it.optBoolean("me") }).map { members[it] }
    var member by remember { mutableStateOf<JSONObject?>(null) }
    var delivery by remember { mutableStateOf<JSONObject?>(null) }
    Column(Modifier.fillMaxSize().imePadding()) {
        Column(Modifier.fillMaxWidth().padding(top = 4.dp)) {
            val ls = lines.arr("lines").objects()
            if (ls.isNotEmpty() || !live) SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                val cells = if (ls.isEmpty()) listOf(JSONObject().put("line", "all")) else ls
                cells.forEachIndexed { i, l ->
                    val word = l.optString("line")
                    val n = l.optInt("unread")
                    SegmentedButton(selected = word == line, enabled = live, onClick = { host.step("msg-line", "instance" to instance, "line" to word, face = "chat") }, shape = SegmentedButtonDefaults.itemShape(i, cells.size), icon = {}) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(if (word == "all") w("MsgLineAll") else w("PlCands"))
                            if (n > 0) Box(Modifier.padding(start = 6.dp)) { UnreadBadge(n, muted, motionOf(ui)) }
                        }
                    }
                }
            }
            LazyRow(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 8.dp), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                itemsIndexed(ordered) { _, m -> MemberChip(m) { if (!m.optBoolean("me")) member = m } }
            }
            HorizontalDivider(color = c.outlineVariant)
        }
        when {
            company -> SetUpCard(Sym.chat, w("ErrEMSGCOMPANY"), w("MsgCompanySub"), null, false) {}
            !setUp -> SetUpCard(Sym.chat, w("MsgSetUpTitle"), w("MsgSetUpSub"), if (shown.optBoolean("settingUp")) w("MsgSettingUp") else w("MsgSetUpKey"), false, busy = shown.optBoolean("settingUp")) { host.step("set-messages", "on" to "true", face = "chat") }
            !masterOn -> SetUpCard(Sym.chat, w("MsgMasterOffTitle"), w("MsgMasterOffSub"), w("PhoneAllowGo"), true) { host.go("settings"); host.section("notify") }
            else -> {
                val listed = shown.obj("list")
                if (listed?.has("refused") == true) {
                    Box(Modifier.weight(1f).fillMaxWidth()) { Empty(listed.optString("said")) }
                    return@Column
                }
                val list = withExtras(shown, listed?.arr("messages")?.objects() ?: emptyList(), line)
                val letters = list.map { Letter(it.optString("id"), it.obj("from")?.optBoolean("me") == true, it.optLong("at"), it.optBoolean("unread"), it.optString("kind") == "system") }
                val rows = ChatLayout.arrange(letters) { chatDay(it) }
                val state = rememberLazyListState()
                val calm = reduced()
                var placed by remember(instance, line) { mutableStateOf(false) }
                LaunchedEffect(instance, line, rows.size) {
                    if (rows.isEmpty()) return@LaunchedEffect
                    if (!placed) {
                        state.scrollToItem(ChatLayout.stop(rows))
                        placed = true
                    } else if (!state.canScrollForward || state.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 >= rows.size - 3) {
                        if (calm) state.scrollToItem(rows.size - 1) else state.animateScrollToItem(rows.size - 1)
                    }
                }
                val imeOn = androidx.compose.foundation.layout.WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0
                LaunchedEffect(imeOn) {
                    if (imeOn && rows.isNotEmpty()) repeat(24) {
                        state.scrollToItem(rows.size - 1, 100_000)
                        kotlinx.coroutines.delay(25)
                    }
                }
                val seenSeq = state.layoutInfo.visibleItemsInfo.mapNotNull { v -> (rows.getOrNull(v.index) as? ChatRow.Item)?.let { list[it.index] } }.filter { it.optBoolean("unread") && it.obj("from")?.optBoolean("me") != true }.maxOfOrNull { it.optLong("seq") } ?: 0L
                LaunchedEffect(instance, line, seenSeq, pickingNow) {
                    if (seenSeq > 0 && !pickingNow) {
                        delay(1400)
                        host.step("msg-read", "instance" to instance, "line" to line, "through" to seenSeq.toString(), "quiet" to "true", face = "chat")
                    }
                }
                val motion = shown.obj("motion")
                val beats = remember(motion) { motion?.let { Beats(it) }?.takeIf { it.usable } }
                val keys = remember(rows, list) { ChatLayout.keys(rows) { list[it].optString("id") } }
                val incoming = list.count { it.obj("from")?.optBoolean("me") != true && it.optString("kind") != "system" }
                val atEnd = !state.canScrollForward
                var seenIn by remember(instance, line) { mutableStateOf(incoming) }
                LaunchedEffect(atEnd, incoming) { if (atEnd || incoming < seenIn) seenIn = incoming }
                val scope = androidx.compose.runtime.rememberCoroutineScope()
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (rows.isEmpty()) Empty(w("MsgEmpty"))
                    LazyColumn(Modifier.fillMaxSize(), state = state, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)) {
                        itemsIndexed(rows, key = { i, _ -> keys[i] }) { i, r ->
                            val place = if (beats != null && !calm) Modifier.animateItem(fadeInSpec = null, placementSpec = tween(beats.mid, easing = beats.ease), fadeOutSpec = null) else Modifier
                            Box(place) { when (r) {
                                is ChatRow.Day -> DaySep(r.text)
                                is ChatRow.NewLine -> NewSep(motion, instance + ":" + line + ":" + (rows.drop(i).firstNotNullOfOrNull { (it as? ChatRow.Item)?.let { x -> list[x.index].optString("id") } } ?: ""))
                                is ChatRow.Item -> {
                                    val m = list[r.index]
                                    if (m.optString("kind") == "system") {
                                        val (t, warn) = systemWord(m)
                                        SysRow(t, warn)
                                    } else {
                                        Bubble(host, act, m, line == "all", pickingNow, chosen.contains(m.optString("id"))) { delivery = m }
                                    }
                                }
                            } }
                        }
                    }
                    val unseen = incoming - seenIn
                    if (unseen > 0 && !atEnd) {
                        Row(
                            Modifier.align(Alignment.BottomCenter).padding(bottom = 12.dp).beat(motion, unseen, 0.85f)
                                .background(c.surfaceContainerHighest, RoundedCornerShape(15.dp))
                                .clickable {
                                    scope.launch {
                                        val last = (rows.size - 1).coerceAtLeast(0)
                                        val b = beats
                                        if (calm || b == null) state.scrollToItem(last) else {
                                            val seen = state.layoutInfo.visibleItemsInfo
                                            val each = if (seen.isEmpty()) 0f else seen.sumOf { it.size }.toFloat() / seen.size
                                            val far = (last - (seen.lastOrNull()?.index ?: last)).coerceAtLeast(1) * each + state.layoutInfo.viewportEndOffset
                                            state.animateScrollBy(far, tween(b.slow, easing = b.ease))
                                            state.scrollToItem(last)
                                        }
                                    }
                                }
                                .padding(horizontal = 14.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Sym.expandMore, contentDescription = null, tint = c.primary, modifier = Modifier.size(16.dp))
                            Text(Words.fill("MsgBelow", unseen.toString()), fontSize = 13.sp, lineHeight = 18.sp, color = c.primary, modifier = Modifier.padding(start = 4.dp))
                        }
                    }
                }
                if (!pickingNow) {
                    if (!receiving) ClosedBar { host.step("msg-receiving", "instance" to instance, "on" to "true", face = "chat") }
                    else Compose(host, act, instance, line, shown.optString("unsent"), shown.optString("unsentSaid"))
                }
            }
        }
    }
    member?.let { m -> MemberSheet(host, act, m) { member = null } }
    delivery?.let { m -> DeliverySheet(host, m) { delivery = null } }
    when (ui.dialog) {
        "msg-close" -> AlertDialog(
            onDismissRequest = { ui.dialog = "" },
            modifier = Modifier.touches(),
            title = { Text(w("MsgCloseQ")) },
            text = { Text(w("MsgCloseSub")) },
            confirmButton = { TextButton(onClick = { ui.dialog = ""; host.step("msg-receiving", "instance" to instance, "on" to "false", face = "chat") }) { Text(w("MsgCloseKey")) } },
            dismissButton = { TextButton(onClick = { ui.dialog = "" }) { Text(w("CfBack")) } },
        )
        "msg-evidence" -> EvidenceSheet(host, shown, instance, chosen, busyPost)
    }
}

@Composable
private fun EvidenceSheet(host: Host, shown: JSONObject, instance: String, chosen: List<String>, busy: Boolean) {
    val ui = host.ui
    var sending by remember { mutableStateOf(false) }
    val quote = shown.obj("quote")
    val refused = quote?.optString("said")?.takeIf { quote.has("refused") }
    LaunchedEffect(busy, sending, refused) { if (sending && !busy && refused == null) ui.dialog = "" }
    val fee = quote?.obj("fee")
    val short = fee?.optString("short")?.takeIf { it.isNotEmpty() }
    val feeSay = when {
        fee == null -> w("MsgEvFeeReading")
        fee.optString("fee").isNotEmpty() -> fee.optString("fee")
        else -> fee.optString("unread")
    }
    val files = ((quote?.optJSONArray("files")?.length() ?: 1) - 1).coerceAtLeast(0)
    BottomSheet({ if (!sending) ui.dialog = "" }, title = Words.fill("MsgEvT", chosen.size.toString()), lock = sending && busy) {
        SheetKv(w("DataContent"), if (quote == null || refused != null) w("MsgEvTaking") else w("MsgEvPaper") + if (files > 0) ";" + Words.fill("MsgEvFiles", files.toString()) else "")
        SheetKv(w("MsgEvTo"), w("MsgEvToJudge"))
        SheetKv(w("SetTokensFromChain"), w("MsgEvChainOne"))
        SheetKv(w("WlFee"), feeSay)
        if (sending && busy) Item(w("MsgEvTaking"), leading = { Spin(20, 2) })
        if (short != null) Banner(short, Sym.error, "bad")
        if (refused != null) Banner(refused, Sym.error, "bad")
        SheetKeys(w("OrdersEvidenceKey"), {
            sending = true
            host.step("msg-evidence", "instance" to instance, "messages" to chosen.joinToString(","), "send" to "true", face = "chat")
        }, enabled = quote != null && refused == null && short == null && !busy && chosen.isNotEmpty(), busy = sending && busy)
    }
}

private fun withExtras(shown: JSONObject, list: List<JSONObject>, line: String): List<JSONObject> {
    val out = list.toMutableList()
    val status = shown.obj("status")
    val published = status?.optLong("setUpAt") ?: 0L
    if (line == "all" && published > 0) out.add(JSONObject().put("kind", "system").put("id", "set-up").put("at", published).put("system", JSONObject().put("event", "setUpDone")))
    val lock = shown.optJSONArray("lock")
    if (lock != null && lock.length() == 2) {
        val (locked, opened) = lock.optLong(0) to lock.optLong(1)
        val n = list.count { it.obj("from")?.optBoolean("me") != true && it.optString("kind") != "system" && it.optLong("at") >= locked && it.optLong("gotAt") >= opened - 1 }
        if (n > 0) out.add(JSONObject().put("kind", "system").put("id", "lock").put("at", opened).put("system", JSONObject().put("event", "lockCatch").put("n", n)))
    }
    return out.sortedBy { it.optLong("at").let { a -> if (a == 0L) Long.MAX_VALUE else a } }
}

@Composable
private fun ClosedBar(onOpen: () -> Unit) {
    val c = MaterialTheme.colorScheme
    HorizontalDivider(color = c.outlineVariant)
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        BellOff(c.onSurfaceVariant)
        Text(w("MsgStateClosed"), fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant, modifier = Modifier.weight(1f).padding(start = 12.dp))
        TextButton(onClick = onOpen) { Text(w("DoCliAloneOn")) }
    }
}

@Composable
private fun Compose(host: Host, act: MainActivity, instance: String, line: String, unsent: String, unsentSaid: String) {
    val c = MaterialTheme.colorScheme
    val fileMax = host.ui.post?.obj("shown")?.optLong("fileMax") ?: 0L
    var draft by remember(instance) { mutableStateOf("") }
    LaunchedEffect(unsent) { if (unsent.isNotEmpty() && draft.isEmpty()) draft = unsent }
    var file by remember(instance) { mutableStateOf<Picked?>(null) }
    var said by remember(unsentSaid) { mutableStateOf(unsentSaid) }
    Column(Modifier.fillMaxWidth().background(c.surfaceContainerLow).padding(horizontal = 8.dp, vertical = 8.dp)) {
        if (said.isNotEmpty() && draft.isNotEmpty()) Row(Modifier.padding(start = 48.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Sym.error, contentDescription = null, tint = c.error, modifier = Modifier.size(14.dp))
            Text(said, fontSize = 12.sp, lineHeight = 16.sp, color = c.error, modifier = Modifier.padding(start = 4.dp))
        }
        file?.let { p ->
            if (p.over) Row(Modifier.padding(start = 48.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Sym.error, contentDescription = null, tint = c.error, modifier = Modifier.size(14.dp))
                Text(w("ErrEMSGTOOLARGE"), fontSize = 12.sp, lineHeight = 16.sp, color = c.error, modifier = Modifier.padding(start = 4.dp))
            }
            InputChip(
                selected = true,
                onClick = {},
                label = { Text(p.name + " · " + uniffi.eravon_mobile.sizeSaid(Words.lang, p.bytes.coerceAtLeast(0L).toULong()), maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (p.over) c.error else Color.Unspecified) },
                leadingIcon = { Icon(Sym.description, contentDescription = null, modifier = Modifier.size(18.dp)) },
                trailingIcon = { Icon(Sym.close, contentDescription = w("KitRemove"), modifier = Modifier.size(18.dp).clickable { file = null }) },
                modifier = Modifier.padding(start = 48.dp, bottom = 4.dp),
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { val take = { p: Picked? -> if (p != null) file = p }; if (fileMax > 0) act.pickUpTo(fileMax, take) else act.pick(take) }) { Icon(Sym.attachFile, contentDescription = w("MsgAttach")) }
            TextField(
                value = draft,
                onValueChange = { draft = it; said = "" },
                modifier = Modifier.weight(1f),
                placeholder = { Text(w("MsgHint")) },
                maxLines = 4,
                shape = RoundedCornerShape(24.dp),
                colors = TextFieldDefaults.colors(focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent, disabledIndicatorColor = Color.Transparent, focusedContainerColor = c.surfaceContainerHigh, unfocusedContainerColor = c.surfaceContainerHigh),
            )
            val ready = (draft.isNotBlank() || file != null) && file?.over != true
            FilledIconButton(enabled = ready, onClick = {
                val p = file
                if (p != null) host.step("msg-send-file", "instance" to instance, "line" to line, "file" to p.file.absolutePath, "text" to draft.trim(), face = "chat")
                else host.step("msg-send", "instance" to instance, "line" to line, "text" to draft.trim(), face = "chat")
                draft = ""
                file = null
            }, modifier = Modifier.padding(start = 8.dp).size(48.dp), shape = CircleShape) { Icon(Sym.send, contentDescription = w("MsgSend")) }
        }
    }
}

@Composable
fun MessagesPage(host: Host) {
    val c = MaterialTheme.colorScheme
    val shown = host.ui.post?.obj("shown") ?: JSONObject()
    val inbox = shown.obj("inbox")
    LaunchedEffect(Unit) { host.step("msg-inbox", face = "messages") }
    if (inbox?.has("refused") == true) {
        Empty(inbox.optString("said"))
        return
    }
    val rows = (inbox?.arr("conversations")?.objects()?.filter { it.optBoolean("active") || it.optInt("unread") > 0 } ?: emptyList()).sortedByDescending { it.obj("last")?.optLong("at") ?: 0L }
    if (inbox != null && rows.isEmpty()) {
        Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Icon(Sym.chat, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(48.dp))
            Empty(w("MsgEmpty"))
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        itemsIndexed(rows) { _, conv ->
            val last = conv.obj("last")
            val words = when (last?.optString("kind")) {
                "file" -> last.optString("name")
                "evidence" -> w("OrdersEvidence")
                else -> last?.optString("text").orEmpty()
            }
            val from = last?.obj("from")
            val who = if (from?.optBoolean("me") == true) w("MsgMe") else seatWord(from?.optString("seat").orEmpty()).ifEmpty { named(from) }
            val line = conv.optString("line")
            val n = conv.optInt("unread")
            val muted = conv.optBoolean("muted")
            val bold = n > 0 && !muted
            Row(
                Modifier.fillMaxWidth().clickable {
                    host.ui.chatFrom = "inbox"
                    host.step("home-order", "i" to conv.optString("instance"), "tab" to "messages", "line" to line, face = "chat")
                }.heightIn(min = 72.dp).padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Text(conv.optString("title") + " · " + (if (line == "all") w("MsgLineAll") else w("PlCands")), fontSize = 16.sp, lineHeight = 24.sp, fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (muted) c.onSurfaceVariant else c.onSurface)
                    if (words.isNotEmpty()) Text("$who · $words", fontSize = 14.sp, lineHeight = 20.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = c.onSurfaceVariant)
                }
                Column(horizontalAlignment = Alignment.End, modifier = Modifier.padding(start = 12.dp)) {
                    Text(last?.optLong("at")?.let { if (chatDay(it) == w("DateToday")) chatClock(it) else chatDay(it) }.orEmpty(), fontSize = 12.sp, lineHeight = 16.sp, color = if (bold) c.primary else c.onSurfaceVariant)
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 4.dp)) {
                        if (muted) Box(Modifier.padding(end = 4.dp)) { BellOff(c.onSurfaceVariant, 16) }
                        if (n > 0) UnreadBadge(n, muted)
                    }
                }
            }
        }
    }
}
