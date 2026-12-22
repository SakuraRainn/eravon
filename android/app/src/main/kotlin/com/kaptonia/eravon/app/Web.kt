package com.kaptonia.eravon.app

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

@Composable
private fun Warned(word: String, top: Int = 0) = Text(w(word), fontSize = 14.sp, lineHeight = 20.sp, color = LocalTones.current.warn, modifier = Modifier.padding(top = top.dp))

@Composable
fun WebCard(host: Host, act: MainActivity) {
    val c = host.ui.shell?.obj("shown")?.obj("web") ?: return
    val answer = { v: String -> host.step("web-answer", "v" to v) }
    val login = c.optString("kind") == "login"
    val done = c.obj("done")
    if (done != null) {
        BottomSheet({ answer("cancel") }, w(if (login) "WlMined" else "PvDone"), c.optString("site")) {
            if (!done.optBoolean("opened")) Warned(if (login) "LgNoOpen" else "PvNoOpen")
            if (login) Warned("LgKeep", top = 8)
            FilledTonalButton(onClick = {
                act.copy(done.optString("url"))
                answer("copy")
            }, modifier = Modifier.fillMaxWidth().padding(top = 20.dp).height(56.dp)) { Text(w("WebCopy"), fontSize = 16.sp) }
            SheetKeys(w("WebReturn"), { answer("again") }, back = w("ToastClose"), onBack = { answer("cancel") })
        }
        return
    }
    val who = c.arr("who").objects()
    val at = c.optInt("at")
    BottomSheet({ answer("cancel") }, w(if (login) "LgTitle" else "PvTitle")) {
        SheetKv(w("WebSite"), c.optString("site"))
        if (login) Warned("LgWarn") else {
            SheetKv(w("WebAccount"), c.optString("account"))
            Warned("PvWarn")
        }
        if (login) Identities(host, who, at) else who.getOrNull(at)?.let { SheetKv(w("Address"), it.optString("name"), sub = it.optString("address")) }
        SheetKeys(w(if (login) "LgOk" else "GoodsTabConfirm"), { answer("go") }, back = w("CfBack"), onBack = { answer("cancel") })
    }
}

@Composable
private fun Identities(host: Host, who: List<JSONObject>, at: Int) {
    var open by remember { mutableStateOf(false) }
    Text(w("IdGroup"), fontSize = 14.sp, lineHeight = 20.sp, color = androidx.compose.material3.MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 16.dp))
    val chosen = who.getOrNull(at) ?: return
    if (!open) {
        Item(chosen.optString("name"), sub = chosen.optString("address"), wrap = true, onClick = if (who.size > 1) ({ open = true }) else null, trailing = if (who.size > 1) ({ Icon(Sym.expandMore, contentDescription = null) }) else null)
        return
    }
    who.forEachIndexed { i, x ->
        Choice(x.optString("name"), i == at, sub = x.optString("address")) {
            open = false
            host.step("web-pick", "n" to "$i")
        }
    }
}
