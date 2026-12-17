package com.kaptonia.eravon.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

private val ROW_PAD = Modifier.padding(start = 16.dp, end = 24.dp, top = 12.dp, bottom = 12.dp)

@Composable
fun Selectable(modifier: Modifier = Modifier, content: @Composable () -> Unit) = SelectionContainer(modifier = modifier, content = content)

@Composable
fun shadeTint(shade: String): Color = if (shade == "bad") MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant

@Composable
fun Tag(say: String, shade: String) {
    if (say.isEmpty()) return
    Text(say, color = shadeTint(shade), fontSize = 14.sp, lineHeight = 20.sp, maxLines = 1)
}

@Composable
fun TagLine(tags: List<Pair<String, String>>, modifier: Modifier = Modifier) {
    val shown = tags.filter { it.first.isNotEmpty() }
    if (shown.isEmpty()) return
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        shown.forEachIndexed { i, (say, shade) ->
            if (i > 0) Text(" · ", fontSize = 13.sp, lineHeight = 18.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (shade == "bad") {
                Icon(Sym.warning, contentDescription = null, tint = MaterialTheme.colorScheme.error, modifier = Modifier.size(14.dp))
                Spacer(Modifier.width(4.dp))
            }
            Text(say, fontSize = 13.sp, lineHeight = 18.sp, color = shadeTint(shade), maxLines = 1)
        }
    }
}

@Composable
fun Head(text: String, tags: List<Pair<String, String>> = emptyList(), trailing: (@Composable () -> Unit)? = null) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 24.dp, top = 24.dp, bottom = 8.dp)) {
        Column(Modifier.weight(1f)) {
            Text(text, fontSize = 14.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium, color = MaterialTheme.colorScheme.primary)
            TagLine(tags, Modifier.padding(top = 2.dp))
        }
        trailing?.invoke()
    }
}

fun longValue(v: String): Boolean = v.length > 14 || v.contains('\n')

@Composable
fun Kv(k: String, v: String, mono: Boolean = false, quiet: Boolean = false, copy: String? = null, onClick: (() -> Unit)? = null, act: MainActivity? = null, chevron: Boolean = false, sub: String = "", stacked: Boolean? = null) {
    val stack = stacked ?: (sub.isNotEmpty() || longValue(v))
    val valueColor = if (quiet) MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.72f) else MaterialTheme.colorScheme.onSurfaceVariant
    val value = @Composable { align: TextAlign ->
        if (v.isNotEmpty()) Selectable { Text(v, fontSize = 14.sp, lineHeight = 20.sp, fontFamily = if (mono) FontFamily.Monospace else null, color = valueColor, textAlign = align) }
        if (sub.isNotEmpty()) Selectable(Modifier.padding(top = 2.dp)) { Text(sub, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = align) }
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp).let { m -> if (onClick != null) m.clickable(onClick = onClick) else m }.then(ROW_PAD),
    ) {
        if (stack) {
            Column(Modifier.weight(1f)) {
                Text(k, fontSize = 16.sp, lineHeight = 24.sp, color = MaterialTheme.colorScheme.onSurface)
                value(TextAlign.Start)
            }
        } else {
            Text(k, fontSize = 16.sp, lineHeight = 24.sp, color = MaterialTheme.colorScheme.onSurface)
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.End) { value(TextAlign.End) }
        }
        if (copy != null && act != null) {
            IconButton(onClick = { act.copy(copy) }, modifier = Modifier.padding(start = 8.dp).size(40.dp)) { Icon(Sym.contentCopy, contentDescription = w("OrdersCopy"), modifier = Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant) }
        }
        if (chevron) Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 8.dp))
    }
}

@Composable
fun KvList(rows: JSONArray?, mono: Boolean = false) {
    if (rows == null) return
    for (i in 0 until rows.length()) {
        val p = rows.optJSONArray(i) ?: continue
        Kv(p.optString(0), p.optString(1), mono = mono, sub = p.optString(2))
    }
}

@Composable
fun Banner(text: String, icon: ImageVector = Sym.info, tone: String = "note", head: String? = null, raw: String = "", rawTitle: String = "", modifier: Modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
    val c = MaterialTheme.colorScheme
    val t = LocalTones.current
    val (bg, fg) = when (tone) {
        "bad" -> c.errorContainer to c.onErrorContainer
        "ok" -> t.okC to t.onOkC
        "info" -> c.secondaryContainer to c.onSecondaryContainer
        else -> t.warnC to t.onWarnC
    }
    var open by remember { mutableStateOf(false) }
    Row(modifier.fillMaxWidth().background(bg, RoundedCornerShape(12.dp)).padding(16.dp), verticalAlignment = Alignment.Top) {
        Icon(icon, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            if (!head.isNullOrEmpty()) Text(head, fontSize = 14.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium, color = fg)
            if (text.isNotEmpty()) Selectable { Text(text, fontSize = 14.sp, lineHeight = 20.sp, color = fg) }
            if (raw.isNotEmpty()) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 4.dp).clickable { open = !open }) {
                    Text(rawTitle.ifEmpty { w("ToastDetail") }, fontSize = 14.sp, fontWeight = FontWeight.Medium, color = fg)
                    Icon(if (open) Sym.expandLess else Sym.expandMore, contentDescription = null, tint = c.onSurfaceVariant, modifier = Modifier.size(18.dp))
                }
                if (open) Selectable(Modifier.padding(top = 2.dp)) { Text(raw, fontSize = 12.sp, lineHeight = 16.sp, fontFamily = FontFamily.Monospace, color = fg.copy(alpha = 0.85f)) }
            }
        }
    }
}

@Composable
fun Box2(box: JSONObject?) {
    if (box == null) return
    Banner("", Sym.error, "bad", head = box.optString("head"), raw = box.optString("raw"), rawTitle = box.optString("rawTitle"))
}

@Composable
fun EthWayKey(host: Host, way: JSONObject?, enabled: Boolean = true) {
    if (way == null) return
    way.text("say")?.let { Text(it, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp)) }
    way.obj("key")?.let { k ->
        androidx.compose.material3.TextButton(onClick = {
            val a = k.obj("args") ?: JSONObject()
            host.step(k.optString("step"), *a.keys().asSequence().map { it to a.optString(it) }.toList().toTypedArray(), face = "wallet")
        }, enabled = enabled) { Text(k.optString("word")) }
    }
}

@Composable
fun Note(text: String?, icon: ImageVector = Sym.info, bad: Boolean = false, ok: Boolean = false) {
    if (text.isNullOrEmpty()) return
    Banner(text, if (bad && icon == Sym.info) Sym.error else icon, if (bad) "bad" else if (ok) "ok" else "note")
}

@Composable
fun SaidNote(said: JSONObject?) {
    if (said == null) return
    val bad = said.optBoolean("bad")
    val head = said.optString("head")
    val next = said.optString("next")
    Banner(if (bad) "" else next, if (bad) Sym.error else Sym.checkCircle, if (bad) "bad" else "ok", head = head)
}

@Composable
fun Empty(text: String) {
    Text(text, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 32.dp))
}

@Composable
fun Fold(title: String, content: @Composable () -> Unit) {
    var open by remember { mutableStateOf(false) }
    Column {
        Item(title, onClick = { open = !open }, trailing = { Icon(if (open) Sym.expandLess else Sym.expandMore, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) })
        if (open) content()
    }
}

@Composable
fun Item(text: String, sub: String = "", lead: ImageVector? = null, trailing: (@Composable () -> Unit)? = null, onClick: (() -> Unit)? = null, enabled: Boolean = true, maxLines: Int = Int.MAX_VALUE, tv: String = "", danger: Boolean = false, wrap: Boolean = false, leading: (@Composable () -> Unit)? = null, subTint: Color? = null, dense: Boolean = false) {
    val c = MaterialTheme.colorScheme
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().heightIn(min = if (sub.isNotEmpty()) 72.dp else if (dense) 48.dp else 56.dp).let { m -> if (onClick != null && enabled) m.clickable(onClick = onClick) else m }.then(ROW_PAD),
    ) {
        val dim = if (enabled) 1f else 0.45f
        if (leading != null) {
            Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) { leading() }
            Spacer(Modifier.width(16.dp))
        } else if (lead != null) {
            Icon(lead, contentDescription = null, tint = c.onSurfaceVariant.copy(alpha = dim), modifier = Modifier.size(24.dp))
            Spacer(Modifier.width(16.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(text, fontSize = 16.sp, lineHeight = 24.sp, maxLines = if (wrap) Int.MAX_VALUE else maxLines, overflow = TextOverflow.Ellipsis, color = (if (danger) c.error else c.onSurface).copy(alpha = dim))
            if (sub.isNotEmpty()) Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = (subTint ?: c.onSurfaceVariant).copy(alpha = dim))
        }
        if (tv.isNotEmpty()) Selectable(Modifier.padding(start = 16.dp)) { Text(tv, fontSize = 14.sp, lineHeight = 20.sp, color = c.onSurfaceVariant.copy(alpha = dim)) }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            trailing()
        }
    }
}

@Composable
fun Chev() = Icon(Sym.chevronRight, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)

@Composable
fun AddRow(text: String, sub: String = "", enabled: Boolean = true, onClick: () -> Unit) = Item(text, sub = sub, lead = Sym.add, enabled = enabled, onClick = onClick)

@Composable
fun Divided(n: Int, item: @Composable (Int) -> Unit) {
    for (i in 0 until n) item(i)
}

@Composable
fun Spin(size: Int = 20, stroke: Int = 2) = CircularProgressIndicator(Modifier.size(size.dp), strokeWidth = stroke.dp)

@Composable
fun BusyButton(busy: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) {
    Button(onClick = onClick, enabled = enabled && !busy, modifier = modifier) {
        if (busy) {
            CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f))
            Spacer(Modifier.width(8.dp))
        }
        content()
    }
}

@Composable
fun BotBar(hint: String? = null, content: @Composable RowScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.background)) {
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        if (!hint.isNullOrEmpty()) Text(hint, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 20.dp, end = 16.dp, top = 8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), content = content)
    }
}

@Composable
fun RowScope.MainKey(label: String, onClick: () -> Unit, enabled: Boolean = true, busy: Boolean = false) {
    BusyButton(busy, onClick, enabled = enabled, modifier = Modifier.weight(1f).height(48.dp)) { Text(label, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

@Composable
fun RowScope.SubKey(label: String, onClick: () -> Unit, enabled: Boolean = true, icon: ImageVector? = null) {
    OutlinedButton(onClick = onClick, enabled = enabled, modifier = Modifier.weight(1f).height(48.dp)) {
        if (icon != null) {
            Icon(icon, contentDescription = null, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(label, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun Loading() {
    Box(Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(Modifier.size(40.dp), strokeWidth = 4.dp)
    }
}

fun JSONObject.obj(key: String): JSONObject? = optJSONObject(key)

fun JSONObject.arr(key: String): JSONArray = optJSONArray(key) ?: JSONArray()

@Composable
fun Section(state: JSONObject?, content: @Composable () -> Unit) {
    when (state?.optString("state")) {
        "ok" -> content()
        "error" -> Box2(state.obj("box"))
        "unread" -> Note(state.optString("said"))
        else -> Loading()
    }
}

@Composable
fun Pad(top: Int = 0, bottom: Int = 0, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = top.dp, bottom = bottom.dp), verticalArrangement = Arrangement.spacedBy(16.dp), content = content)
}

@Composable
fun Gap(h: Int = 16) = Spacer(Modifier.height(h.dp))

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Pull(reading: Boolean, refresh: () -> Unit, content: @Composable BoxScope.() -> Unit) {
    var pulled by remember { mutableStateOf(false) }
    var seen by remember { mutableStateOf(false) }
    LaunchedEffect(reading, pulled) {
        if (!pulled) return@LaunchedEffect
        if (reading) seen = true
        else if (seen) {
            pulled = false
            seen = false
        } else {
            delay(1500)
            if (!seen) pulled = false
        }
    }
    PullToRefreshBox(isRefreshing = pulled, onRefresh = {
        pulled = true
        seen = false
        refresh()
    }, modifier = Modifier.fillMaxSize(), content = content)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BottomSheet(onClose: () -> Unit, title: String? = null, sub: String? = null, lock: Boolean = false, content: @Composable ColumnScope.() -> Unit) {
    val held = androidx.compose.runtime.rememberUpdatedState(lock)
    val state = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true, confirmValueChange = { it != androidx.compose.material3.SheetValue.Hidden || !held.value })
    androidx.compose.material3.ModalBottomSheet(onDismissRequest = { if (!held.value) onClose() }, sheetState = state, modifier = Modifier.touches()) {
        Column(Modifier.fillMaxWidth().verticalScroll(androidx.compose.foundation.rememberScrollState()).navigationBarsPadding().padding(start = 24.dp, end = 24.dp, bottom = 24.dp)) {
            if (title != null) {
                Text(title, fontSize = 24.sp, lineHeight = 32.sp)
                if (!sub.isNullOrEmpty()) Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
                Spacer(Modifier.height(12.dp))
            }
            content()
        }
    }
}

@Composable
fun SheetKv(k: String, v: String, mono: Boolean = false, sub: String = "") {
    val stack = sub.isNotEmpty() || longValue(v)
    if (stack) {
        Column(Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
            Text(k, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Selectable(Modifier.padding(top = 2.dp)) { Text(v, fontSize = 14.sp, lineHeight = 20.sp, fontFamily = if (mono) FontFamily.Monospace else null) }
            if (sub.isNotEmpty()) Text(sub, fontSize = 12.sp, lineHeight = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    } else {
        Row(Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(k, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Spacer(Modifier.width(16.dp))
            Selectable(Modifier.weight(1f)) { Text(v, fontSize = 14.sp, lineHeight = 20.sp, fontFamily = if (mono) FontFamily.Monospace else null, textAlign = TextAlign.End, modifier = Modifier.fillMaxWidth()) }
        }
    }
}

@Composable
fun SheetKvList(rows: JSONArray?, mono: Boolean = false) {
    if (rows == null) return
    for (i in 0 until rows.length()) {
        val p = rows.optJSONArray(i) ?: continue
        SheetKv(p.optString(0), p.optString(1), mono = mono, sub = p.optString(2))
    }
}

@Composable
fun SearchPill(value: String, onChange: (String) -> Unit, hint: String, trailing: (@Composable () -> Unit)? = null) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp).height(48.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh, RoundedCornerShape(24.dp)).padding(start = 16.dp, end = 4.dp),
    ) {
        Icon(Sym.search, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.width(12.dp))
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) Text(hint, fontSize = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            androidx.compose.foundation.text.BasicTextField(
                value = value,
                onValueChange = { Touch.hit(); onChange(it) },
                singleLine = true,
                textStyle = androidx.compose.ui.text.TextStyle(fontSize = 16.sp, color = MaterialTheme.colorScheme.onSurface),
                cursorBrush = androidx.compose.ui.graphics.SolidColor(MaterialTheme.colorScheme.primary),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        trailing?.invoke()
    }
}

@Composable
fun TabStrip(names: List<String>, at: Int, go: (Int) -> Unit) {
    androidx.compose.material3.PrimaryScrollableTabRow(selectedTabIndex = at.coerceIn(0, (names.size - 1).coerceAtLeast(0)), edgePadding = 8.dp, containerColor = MaterialTheme.colorScheme.background) {
        names.forEachIndexed { i, n -> androidx.compose.material3.Tab(selected = i == at, onClick = { go(i) }, text = { Text(n, fontSize = 14.sp, fontWeight = FontWeight.Medium) }, unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant) }
    }
}

@Composable
fun PageHead(title: String, sub: String = "", pill: (@Composable () -> Unit)? = null) {
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 16.dp)) {
        Text(title, fontSize = 22.sp, lineHeight = 28.sp)
        if (sub.isNotEmpty()) Text(sub, fontSize = 14.sp, lineHeight = 20.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp))
        if (pill != null) Box(Modifier.padding(top = 10.dp)) { pill() }
    }
}

@Composable
fun Prose(text: String, mono: Boolean = false) {
    Selectable(Modifier.fillMaxWidth().padding(start = 16.dp, end = 24.dp, top = 8.dp, bottom = 8.dp)) {
        Text(
            text,
            fontSize = if (mono) 12.sp else 16.sp,
            lineHeight = if (mono) 18.sp else 24.sp,
            fontFamily = if (mono) FontFamily.Monospace else null,
            color = if (mono) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

fun splitAmount(shown: String): Pair<String, String> {
    val at = shown.lastIndexOf(' ')
    return if (at > 0) shown.substring(0, at) to shown.substring(at + 1) else shown to ""
}

@Composable
fun BigAmount(shown: String, size: Int = 32) {
    val (n, unit) = splitAmount(shown)
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    Text(buildAnnotatedString {
        append(n)
        if (unit.isNotEmpty()) {
            append("  ")
            withStyle(SpanStyle(fontSize = 16.sp, fontWeight = FontWeight.Medium, color = dim)) { append(unit) }
        }
    }, fontSize = size.sp, lineHeight = (size + 8).sp)
}

@Composable
fun SheetKeys(main: String, onMain: () -> Unit, enabled: Boolean = true, busy: Boolean = false, back: String? = null, onBack: (() -> Unit)? = null) {
    Column(Modifier.fillMaxWidth().padding(top = 20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        BusyButton(busy, onMain, enabled = enabled, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(main, fontSize = 16.sp) }
        if (back != null && onBack != null) androidx.compose.material3.TextButton(onClick = onBack, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(back, fontSize = 16.sp) }
    }
}

@Composable
fun Timeline(rows: List<Pair<String, String>>) {
    val line = MaterialTheme.colorScheme.outlineVariant
    val ring = MaterialTheme.colorScheme.outline
    val dot = MaterialTheme.colorScheme.primary
    val sub = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 24.dp, top = 16.dp, bottom = 8.dp)) {
        rows.forEachIndexed { i, (name, at) ->
            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                Box(Modifier.width(24.dp).fillMaxHeight().drawBehind {
                    val c = Offset(11.dp.toPx(), 12.dp.toPx())
                    if (i == 0) drawCircle(dot, 5.dp.toPx(), c) else drawCircle(ring, 4.dp.toPx(), c, style = Stroke(2.dp.toPx()))
                    if (i < rows.lastIndex) drawLine(line, Offset(c.x, 22.dp.toPx()), Offset(c.x, size.height + 4.dp.toPx()), 1.dp.toPx())
                })
                Spacer(Modifier.width(16.dp))
                Column(Modifier.weight(1f).padding(bottom = 20.dp)) {
                    Text(name, fontSize = 16.sp, lineHeight = 24.sp)
                    if (at.isNotEmpty()) Text(at, fontSize = 14.sp, lineHeight = 20.sp, color = sub, modifier = Modifier.padding(top = 2.dp))
                }
            }
        }
    }
}
