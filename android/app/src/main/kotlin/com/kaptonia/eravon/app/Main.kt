package com.kaptonia.eravon.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.style.TextOverflow
import org.json.JSONObject

val TABS = listOf(Triple("home", "NavHome", Sym.home), Triple("orders", "NavOrders", Sym.receiptLong), Triple("wallet", "TaskWallet", Sym.accountBalanceWallet), Triple("settings", "NavSettings", Sym.settings))

fun settingsAt(ui: Ui): String = ui.settings?.obj("settings")?.optString("section")?.takeIf { it.isNotEmpty() } ?: "home"

fun payShown(ui: Ui): JSONObject = ui.paylink?.obj("shown") ?: JSONObject()

fun payKeyOf(ui: Ui): String = payShown(ui).optString("link")

fun payOpenShown(ui: Ui): Boolean {
    val s = payShown(ui)
    return s.optString("tab", "pay") != "import" && s.obj("opened")?.has("title") == true
}

fun goBack(host: Host) {
    val ui = host.ui
    val order = ui.orders?.obj("shown")?.obj("open")
    val pay = payShown(ui)
    when {
        ui.security -> ui.security = false
        ui.page == "messages" -> host.step("home-inbox", "open" to "false")
        ui.page == "chat" && ui.chatFrom == "inbox" -> {
            host.go("home")
            host.step("home-inbox", "open" to "true", face = "messages")
        }
        ui.page == "chat" -> host.step("bo-tab", "v" to ui.chatFrom)
        ui.actsPage && ui.page == "home" -> {
            ui.actsPage = false
            host.step("home-acts", "open" to "false")
        }
        ui.page == "settings" && ui.wordsPage.isNotEmpty() -> leaveWords(host)
        ui.licences -> ui.licences = false
        ui.proxyPage -> ui.proxyPage = false
        ui.complain.open -> ui.complain.clear()
        ui.page == "wallet" && swapOpen(ui) -> if (!swapBusy(ui)) host.step("wl-swap-form", "open" to "false")
        ui.page == "wallet" && crossOpen(ui) -> if (!crossBusy(ui)) host.step("flow-deposit", "sheet" to "close", face = "wallet")
        ui.page == "addrbook" && ui.book.mode.isNotEmpty() -> ui.book.close()
        ui.page == "settings" && settingsAt(ui) != "home" -> host.section("home")
        ui.page == "queue" && ui.queue?.obj("shown")?.has("open") == true -> host.step("queue-direct-open", "open" to "false")
        ui.page == "paylink" && pay.has("inner") && pay.obj("opened") != null -> host.step("inner-back")
        ui.page == "paylink" && resultShown(ui) -> ui.resultFor = paidKey(ui) ?: ""
        ui.page == "paylink" && ui.payPage.isNotEmpty() -> ui.payPage = ""
        ui.page == "order" && order?.has("inner") == true -> host.step("inner-back")
        ui.page == "order" -> host.step("order-back")
        else -> host.go(ui.lastTab)
    }
}

private fun titleOf(ui: Ui, page: String, shell: JSONObject): String {
    val order = ui.orders?.obj("shown")?.obj("open")
    val pay = payShown(ui)
    return when (page) {
        "security" -> w("PhoneSecSecurity")
        "paylink" -> when {
            pay.obj("inner") != null -> when (pay.obj("inner")?.optString("kind")) {
                "lapse" -> w("CandsQLapse")
                "history" -> w("PlHistory")
                else -> pay.obj("inner")?.obj("doc")?.optString("sub")?.substringBefore(" · ")?.takeIf { it.isNotEmpty() } ?: w("PlSegGoods")
            }
            resultShown(ui) -> w("PlTabPay")
            ui.payPage == "terms" -> w("PlTerms")
            ui.payPage == "addr" -> w("PlPayout")
            payOpenShown(ui) -> w("PlTabPay")
            else -> w("TaskPaylink")
        }
        "order" -> when {
            ui.complain.open -> w("OrdersComplain")
            order?.obj("inner") != null -> when (order.obj("inner")?.optString("kind")) {
                "judge" -> w("PlCands")
                "docs" -> w("PlHistoryDocs")
                "history" -> w("PlHistory")
                else -> w("CandsQLapse")
            }
            else -> w("NavOrders")
        }
        "settings" -> when {
            ui.wordsPage == "reveal" -> w("IdWordsTitle")
            ui.wordsPage == "rotate" -> w("IdRotateWords")
            ui.wordsPage == "new" -> w("IdNewTitle")
            ui.wordsPage == "import" -> w("IdImportTitle")
            ui.licences -> w("SetNotices")
            ui.proxyPage -> w("SetProxy")
            settingsAt(ui) == "identity" -> w("SetKeys")
            settingsAt(ui) != "home" -> settingsWord(settingsAt(ui))
            else -> w("NavSettings")
        }
        "wallet" -> if (swapOpen(ui)) w("WlSwap") else if (crossOpen(ui)) w("XCross") else w("TaskWallet")
        "queue" -> w("NavQueue")
        "export" -> w("IdExportGroup")
        "addrbook" -> w("NavAddrbook")
        "orders" -> w("NavOrders")
        "alerts" -> w("NavAlerts")
        "acts" -> w("HomeActivity")
        "messages" -> w("BoTabMessages")
        "home" -> w("NavHome")
        else -> shell.optString("title")
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(host: Host, act: MainActivity) {
    val ui = host.ui
    if (ui.scan.isNotEmpty()) {
        ScanPage(host, act)
        return
    }
    val page = if (ui.security) "security" else if (ui.actsPage && ui.page == "home") "acts" else ui.page
    val shell = ui.shell?.obj("shown") ?: JSONObject()
    val sub = (page == "settings" && (settingsAt(ui) != "home" || ui.proxyPage || ui.licences || ui.wordsPage.isNotEmpty())) || (page == "wallet" && (swapOpen(ui) || crossOpen(ui)))
    val tab = TABS.any { it.first == page } && !sub
    if (tab) ui.lastTab = page
    val back = ui.security || page == "acts" || sub || (!tab && shell.optBoolean("back", true))
    var more by remember { mutableStateOf(false) }
    val snack = remember { SnackbarHostState() }
    val bar = TopAppBarDefaults.pinnedScrollBehavior()
    LaunchedEffect(Unit) { act.askNotify() }
    LaunchedEffect(page, ui.payPage, payOpenShown(ui)) { bar.state.contentOffset = 0f }
    LaunchedEffect(page) { if (page != "settings" && ui.wordsPage.isNotEmpty()) dropWords(host) }
    LaunchedEffect(ui.page) { if (ui.page != "home") ui.actsPage = false }
    BackHandler(enabled = back) { goBack(host) }
    val top = ui.said.lastOrNull()
    LaunchedEffect(top?.id) {
        val t = top ?: return@LaunchedEffect
        snack.currentSnackbarData?.dismiss()
        snack.showSnackbar(t.head, duration = if (t.bad) SnackbarDuration.Long else SnackbarDuration.Short)
        ui.said.remove(t)
    }
    Scaffold(
        modifier = Modifier.nestedScroll(bar.nestedScrollConnection),
        topBar = {
            Column {
                if (chatPicking(ui)) ChatPickBar(host) else TopAppBar(
                    title = { Text(titleOf(ui, page, shell), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    navigationIcon = { if (back) IconButton(onClick = { goBack(host) }) { Icon(Sym.arrowBack, contentDescription = w("ModeBack")) } },
                    actions = {
                        if (page == "chat") ChatBarActions(host)
                        if (page == "home") {
                            val m = shell.optInt("messages")
                            IconButton(onClick = { host.step("home-inbox", "open" to "true", face = "messages") }) {
                                BadgedBox(badge = { if (m > 0) UnreadBadge(m, false, motionOf(ui)) }) { Icon(Sym.chat, contentDescription = w("BoTabMessages")) }
                            }
                            val n = ui.home?.obj("shown")?.optInt("badge") ?: 0
                            IconButton(onClick = { host.go("alerts") }) {
                                BadgedBox(badge = { if (n > 0) Badge { Text("$n") } }) { Icon(Sym.notifications, contentDescription = w("NavAlerts")) }
                            }
                        }
                        if (page == "wallet" && !swapOpen(ui) && !crossOpen(ui)) {
                            val k = ui.wallet?.obj("shown")?.obj("swapKey")
                            if (k != null) IconButton(onClick = { ui.swapAmount = ""; ui.swapTake = true; host.step("wl-swap-form", "open" to "true", face = "wallet") }, enabled = k.optBoolean("lit")) { Icon(Sym.swapVert, contentDescription = k.optString("word")) }
                            CrossKey(host)
                            val wm = ui.wallet?.obj("shown")?.obj("more")
                            val find = wm?.obj("find")
                            if (find != null) Box {
                                var wlMore by remember { mutableStateOf(false) }
                                IconButton(onClick = { wlMore = true }) { Icon(Sym.moreVert, contentDescription = wm.optString("word")) }
                                DropdownMenu(expanded = wlMore, onDismissRequest = { wlMore = false }) {
                                    DropdownMenuItem(text = { Text(find.optString("title")) }, leadingIcon = { Icon(Sym.search, contentDescription = null) }, onClick = { wlMore = false; ui.findTx = true })
                                }
                            }
                        }
                        if (page == "orders") {
                            Box {
                                IconButton(onClick = { more = true }) { Icon(Sym.moreVert, contentDescription = w("PhoneMore")) }
                                DropdownMenu(expanded = more, onDismissRequest = { more = false }) {
                                    DropdownMenuItem(text = { Text(w("NavQueue")) }, leadingIcon = { Icon(Sym.hourglassTop, contentDescription = null) }, onClick = { more = false; host.go("queue") })
                                    DropdownMenuItem(text = { Text(w("IdExportGroup")) }, leadingIcon = { Icon(Sym.iosShare, contentDescription = null) }, onClick = { more = false; host.go("export") })
                                }
                            }
                        }
                    },
                    scrollBehavior = bar,
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background, scrolledContainerColor = MaterialTheme.colorScheme.surfaceContainer),
                )
                if (bar.state.overlappedFraction > 0.01f) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            }
        },
        bottomBar = {
            if (tab) {
                NavigationBar {
                    for ((t, label, icon) in TABS) NavigationBarItem(selected = page == t, onClick = { host.go(t) }, icon = { Icon(icon, contentDescription = null) }, label = { Text(w(label)) })
                }
            }
        },
        floatingActionButton = {
            if (page == "home" || page == "orders") {
                ExtendedFloatingActionButton(onClick = { host.go("paylink") }, icon = { Icon(Sym.addLink, contentDescription = null) }, text = { Text(w("TaskPaylink")) })
            }
            if (page == "order" && chatCase(ui)) {
                val u = chatUnread(ui)
                ExtendedFloatingActionButton(modifier = Modifier.padding(bottom = 72.dp), onClick = { ui.chatFrom = ui.orders?.obj("shown")?.obj("open")?.optString("tab").orEmpty().ifEmpty { "overview" }; host.step("bo-tab", "v" to "messages", face = "chat") }, expanded = bar.state.overlappedFraction < 0.01f, icon = { BadgedBox(badge = { if (u > 0) UnreadBadge(u, chatMuted(ui), motionOf(ui)) }) { Icon(Sym.chat, contentDescription = null) } }, text = { Text(w("BoTabMessages")) })
            }
        },
        snackbarHost = { SnackbarHost(snack) },
        containerColor = MaterialTheme.colorScheme.background,
    ) { pad ->
        Box(Modifier.padding(pad).consumeWindowInsets(pad).fillMaxSize()) {
            when (page) {
                "paylink" -> PayPage(host, act)
                "orders" -> OrdersPage(host)
                "order" -> OrderPage(host, act)
                "alerts" -> AlertsPage(host)
                "acts" -> ActsPage(host)
                "settings" -> SettingsPage(host, act)
                "security" -> Security(host, act)
                "wallet" -> WalletPage(host, act)
                "queue" -> QueuePage(host, act)
                "export" -> ExportPage(host, act)
                "addrbook" -> AddrbookPage(host, act)
                "chat" -> ChatPage(host, act)
                "messages" -> MessagesPage(host)
                else -> HomePage(host)
            }
        }
    }
}

private val IDLE = listOf(60, 300, 900, 1800, 3600)

@Composable
fun Security(host: Host, act: MainActivity) {
    val ui = host.ui
    val v = ui.vault ?: JSONObject()
    val can = remember(ui.bioOn) { host.bio.can() }
    var idleOpen by remember { mutableStateOf(false) }
    FaceOwns(ui, if (ui.enabling) "bio-enable" else if (ui.changing) "change-pin" else "security")
    val busy = ui.flying("vault")
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Trouble(ui.troubleOn("security"))
        Group(w("BioSection")) {
            Item(
                w("BioToggle"),
                sub = when (can) {
                    Bio.Can.NoneEnrolled -> w("BioNoneEnrolled")
                    Bio.Can.NoStrong -> w("BioNoStrong")
                    Bio.Can.Yes -> ""
                },
                enabled = can == Bio.Can.Yes || ui.bioOn,
                onClick = { if (ui.bioOn) { host.bio.void(); ui.bioOn = false; ui.say(w("BioTurnedOff")) } else if (can == Bio.Can.Yes) { ui.pinCheck = null; ui.enabling = true } },
                trailing = {
                    Switch(checked = ui.bioOn, enabled = can == Bio.Can.Yes || ui.bioOn, onCheckedChange = { on ->
                        if (on) {
                            ui.pinCheck = null
                            ui.enabling = true
                        } else {
                            host.bio.void()
                            ui.bioOn = false
                            ui.say(w("BioTurnedOff"))
                        }
                    })
                },
            )
            Item(w("ChangePinTitle"), onClick = { ui.changing = true })
        }
        Group(w("IdAutoLock")) {
            Item(w("IdAutoLock"), enabled = !busy, onClick = { host.family(JSONObject().put("do", "SetAutoLock").put("on", !v.optBoolean("autoLock")).put("secs", v.optInt("autoLockSecs", 900)), "security") }, trailing = {
                Switch(checked = v.optBoolean("autoLock"), enabled = !busy, onCheckedChange = { on -> host.family(JSONObject().put("do", "SetAutoLock").put("on", on).put("secs", v.optInt("autoLockSecs", 900)), "security") })
            })
            Box {
                Item(w("IdIdleFor"), sub = Words.fill("MinutesN", "${v.optInt("autoLockSecs", 900) / 60}"), enabled = v.optBoolean("autoLock") && !busy, onClick = { idleOpen = true })
                DropdownMenu(expanded = idleOpen, onDismissRequest = { idleOpen = false }) {
                    for (s in IDLE) DropdownMenuItem(text = { Text(Words.fill("MinutesN", "${s / 60}")) }, onClick = {
                        idleOpen = false
                        host.family(JSONObject().put("do", "SetAutoLock").put("on", true).put("secs", s), "security")
                    })
                }
            }
            Item(w("NavLock"), onClick = { host.family(JSONObject().put("do", "Lock"), "security") })
        }
    }
    if (ui.enabling) EnableBio(host, act)
    if (ui.changing) ChangePin(host)
}

@Composable
private fun EnableBio(host: Host, act: MainActivity) {
    val ui = host.ui
    var pin by remember { mutableStateOf("") }
    var sent by remember { mutableStateOf("") }
    val busy = ui.flying("vault") || (sent.isNotEmpty() && ui.pinCheck == null)
    LaunchedEffect(ui.pinCheck) {
        val r = ui.pinCheck ?: return@LaunchedEffect
        if (sent.isEmpty()) return@LaunchedEffect
        val typed = sent
        sent = ""
        if (r.optBoolean("ok")) {
            host.bio.seal(act, typed) { ok, why ->
                ui.enabling = false
                if (ok) {
                    ui.bioOn = true
                    ui.say(w("BioTurnedOn"))
                } else if (why != null) {
                    ui.say(why, bad = true)
                }
            }
        } else {
            val f = r.optJSONObject("fault") ?: JSONObject()
            ui.sayOn("bio-enable", if (f.optString("code") == "PIN_WRONG") Words.fill("PinWrongLeft", r.optString("left")) else f.optString("human"))
        }
    }
    AlertDialog(
        onDismissRequest = { if (!busy) ui.enabling = false },
        modifier = Modifier.touches(),
        title = { Text(w("BioEnableTitle")) },
        text = {
            Column {
                Secret(w("IdPin"), pin, { typed ->
                    pin = typed
                    ui.sayOn("bio-enable", null)
                    if (typed.length == PIN_LEN && !busy) {
                        sent = typed
                        pin = ""
                        ui.pinCheck = null
                        host.checkPin(typed)
                    }
                }, enabled = !busy, max = PIN_LEN, isError = ui.troubleOn("bio-enable") != null, supporting = ui.troubleOn("bio-enable"))
                Busy(busy)
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = { ui.enabling = false }, enabled = !busy) { Text(w("CfBack")) } },
    )
}

@Composable
private fun ChangePin(host: Host) {
    val ui = host.ui
    var old by remember { mutableStateOf("") }
    var first by remember { mutableStateOf("") }
    var pin by remember { mutableStateOf("") }
    val busy = ui.flying("vault")
    AlertDialog(
        onDismissRequest = { if (!busy) ui.changing = false },
        modifier = Modifier.touches(),
        title = { Text(w("ChangePinTitle")) },
        text = {
            Column {
                Secret(w("PinOld"), old, { old = it }, enabled = !busy, max = PIN_LEN)
                NewPin(first, pin, !busy && old.length == PIN_LEN, { pin = it }, { first = it }, { p, again ->
                    first = ""
                    host.family(JSONObject().put("do", "ChangePin").put("old", old).put("pin", p).put("again", again), "change-pin")
                    old = ""
                }, { ui.sayOn("change-pin", it) }, label = "SetNewPasscode")
                Trouble(ui.troubleOn("change-pin"), inset = false)
                Busy(busy)
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = { ui.changing = false }, enabled = !busy) { Text(w("CfBack")) } },
    )
}
