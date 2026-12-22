package com.kaptonia.eravon.app

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import java.io.File
import java.util.TimeZone
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject
import uniffi.eravon_mobile.Engine
import uniffi.eravon_mobile.Listener
import uniffi.eravon_mobile.MobileException

class Dirs(ctx: Context) {
    private val root: File = ctx.noBackupFilesDir
    val home = File(root, "home")
    val outbox = File(root, "outbox")
    val inbox = File(root, "inbox")
    val bio = File(root, "bio")
    val avatars = File(root, "avatars")
    private var n = 0

    init {
        outbox.deleteRecursively()
        listOf(home, outbox, inbox, bio, avatars).forEach { it.mkdirs() }
    }

    @Synchronized
    fun fresh(under: File): File {
        while (true) {
            val d = File(under, "${System.currentTimeMillis()}-${n++}")
            if (d.mkdirs()) return d
        }
    }
}

fun snapOf(face: String): String? = when (face) {
    "home", "alerts" -> "home"
    "orders", "order" -> "orders"
    "paylink", "wallet", "queue", "export", "addrbook", "settings" -> face
    "chat", "messages" -> "post"
    else -> null
}

class Host(private val app: Context) : Listener {
    val ui = Ui()
    val dirs = Dirs(app)
    val bio = Bio(app, dirs.bio)
    private val exec = Executors.newSingleThreadScheduledExecutor { r -> Thread(r, "eravon-host").apply { isDaemon = true } }
    private val main = Handler(Looper.getMainLooper())
    private var next: ScheduledFuture<*>? = null
    private var engine: Engine? = null
    var picking: ((Picked?) -> Unit)? = null
    var pickCap: Long? = null
    var activity: MainActivity? = null
    var storing: Pair<File, (Boolean?) -> Unit>? = null

    private var started = false

    fun start() {
        if (started) return
        started = true
        Touch.hit = { touch() }
        exec.execute {
            try {
                zone()
                proxy()
                val e = Engine.start(dirs.home.path, dirs.outbox.path, null, null, now(), this)
                engine = e
                runCatching { Watch.resume(app, e) }.onFailure { x -> main.post { ui.say(w("PhoneWatchFailed"), x.message ?: "", bad = true) } }
                turnHere(e)
            } catch (e: MobileException) {
                main.post { ui.fatal = said(e) }
            } catch (e: Throwable) {
                main.post { ui.fatal = e.toString() }
            }
        }
    }

    fun awake(): Boolean = engine != null && ui.vault?.optBoolean("unlocked") == true

    fun watchOn(done: (Boolean) -> Unit) = exec.execute {
        val e = engine
        val err = if (e == null) "the engine has not started" else Watch.turnOn(app, e)
        main.post {
            if (err != null) ui.say(w("PhoneWatchFailed"), err, bad = true)
            done(err == null)
        }
    }

    fun watchOff(done: () -> Unit) = exec.execute {
        Watch.turnOff(app, engine)
        main.post { done() }
    }

    private fun now(): ULong = System.currentTimeMillis().toULong()

    private fun said(e: MobileException): String = when (e) {
        is MobileException.Refused -> e.said
    }

    private fun zone() {
        val id = TimeZone.getDefault().id
        val tzif = Zone.tzif(id)
        if (tzif != null) {
            uniffi.eravon_mobile.setZoneFile(tzif)
        }
    }

    private fun proxy() {
        val cm = app.getSystemService(ConnectivityManager::class.java)
        val p = cm.defaultProxy
        if (p == null) {
            uniffi.eravon_mobile.setProxy("", 0u, emptyList(), null)
        } else {
            val pac = p.pacFileUrl?.toString()?.takeIf { it.isNotEmpty() && it != "about:blank" }
            uniffi.eravon_mobile.setProxy(p.host ?: "", p.port.coerceIn(0, 65535).toUShort(), p.exclusionList?.toList() ?: emptyList(), pac)
        }
    }

    fun run(block: (Engine) -> Unit) {
        exec.execute {
            val e = engine ?: return@execute
            try {
                block(e)
            } catch (x: MobileException) {
                main.post { ui.say(said(x), bad = true) }
            }
            turnHere(e)
        }
    }

    fun turn() = run { }

    fun family(fields: JSONObject, face: String, done: (JSONObject) -> Unit = {}) {
        ui.asking = face
        ui.sayOn(face, null)
        if (face.startsWith("settings")) ui.strip = Strips.dropped(ui.strip)
        run { e ->
            val got = JSONObject(e.family(fields.toString()))
            main.post {
                val refused = got.optString("said")
                if (got.optString("applied").isEmpty() && refused.isNotEmpty()) {
                    if (face.isNotEmpty() && face == ui.onScreen) ui.sayOn(face, refused) else ui.say(refused, bad = true)
                }
                applied(JSONArray().put(got))
                done(got)
            }
        }
    }

    fun act(step: String, args: JSONObject = JSONObject(), face: String = "", done: (JSONObject) -> Unit = {}) {
        if (face.isNotEmpty()) {
            ui.asking = face
            ui.sayOn(face, null)
        }
        run { e ->
            val got = JSONObject(e.act(step, args.toString()))
            main.post { done(got) }
        }
    }

    fun touch() = exec.execute {
        val e = engine ?: return@execute
        try {
            if (e.touch(now())) turnHere(e)
        } catch (_: MobileException) {
        }
    }

    fun pushUrl(url: String) {
        if (uniffi.eravon_mobile.isPayLink(url)) ui.payPage = ""
        ui.orderLinkTab = uniffi.eravon_mobile.orderLinkTab(url)
        run { e -> e.pushUrl(url) }
    }

    fun openLink(link: String) {
        ui.payPage = ""
        step("pl-open", "link" to link, face = "paylink")
    }

    fun foreground() {
        exec.execute {
            proxy()
            val e = engine
            if (e != null) turnHere(e)
        }
    }

    private fun turnHere(e: Engine) {
        try {
            e.running()
            val wake = e.turn(now())
            next?.cancel(false)
            next = wake?.let { ms -> exec.schedule({ turnHere(e) }, ms.toLong().coerceAtLeast(1), TimeUnit.MILLISECONDS) }
            refresh(e)
        } catch (x: MobileException) {
            main.post { ui.fatal = said(x) }
        }
    }

    private fun refresh(e: Engine) {
        val vault = JSONObject(e.snapshot("vault"))
        val shell = JSONObject(e.snapshot("shell"))
        val unlocked = vault.optBoolean("unlocked")
        val wizard = if (unlocked || vault.optString("vault") == "absent") JSONObject(e.snapshot("wizard")) else null
        val face = shell.optJSONObject("shown")?.optString("face") ?: "home"
        val snap = if (unlocked) snapOf(face) else null
        val page = snap?.let { JSONObject(e.snapshot(it)) }
        val card = e.gateCard(ui.gate.recover, ui.gate.reseal)
        val waiting = if (ui.export.waiting) e.backupWaiting() else null
        val keyWaiting = if (ui.key.waiting) e.keyWaiting() else null
        val shown = if (ui.wiz.wordsOpen) e.shownWords() else emptyList()
        main.post {
            Words.lang = vault.optString("lang", "zh")
            ui.vault = vault
            ui.shell = shell
            ui.wizard = wizard
            ui.card = card
            ui.page = face
            if (!unlocked) {
                ui.swapAmount = ""
                ui.swapTake = false
            }
            when (snap) {
                "home" -> ui.home = page
                "orders" -> ui.orders = page
                "paylink" -> ui.paylink = page
                "wallet" -> ui.wallet = page
                "queue" -> ui.queue = page
                "export" -> ui.exports = page
                "addrbook" -> ui.addrbook = page
                "post" -> ui.post = page
                "settings" -> ui.settings = page
            }
            if (face == "orders" && ui.orderLinkTab != null && ui.orders?.optJSONObject("shown")?.optJSONObject("open") != null) {
                if (ui.orderLinkTab == "messages") {
                    ui.chatFrom = "overview"
                    ui.page = "chat"
                }
                ui.orderLinkTab = null
            }
            val said = ui.settings?.optJSONObject("shown")?.optJSONObject("said")
            ui.strip = Strips.seen(ui.strip, unlocked, snap == "settings" && ui.stripLanded == ui.stripAsked && !ui.reading("settings"), said?.optString("text"), said?.optString("tone"), System.currentTimeMillis())
            if (keyWaiting != null && ui.key.waiting) {
                ui.key.waiting = false
                ui.key.storing = File(keyWaiting)
            }
            ui.bioOn = bio.on()
            if (shown.isNotEmpty() || !ui.wiz.wordsOpen) ui.wiz.shown = shown
            if (waiting != null && ui.export.waiting) {
                ui.export.waiting = false
                ui.export.storing = File(waiting)
            }
        }
    }

    fun shownWords() = run { e ->
        val words = e.shownWords()
        main.post { ui.wiz.shown = words }
    }

    fun go(page: String) {
        if (page == "paylink" && ui.page != "paylink") ui.payPage = ""
        act("page", JSONObject().put("to", page))
    }

    fun step(step: String, vararg args: Pair<String, String>, face: String = "", done: (JSONObject) -> Unit = {}) {
        val j = JSONObject()
        for ((k, v) in args) j.put(k, v)
        act(step, j, face, done)
    }

    fun boHit(tag: String, input: String = "", note: String = "", kit: String? = null, first: String = "", face: String = "") {
        if (face.isNotEmpty()) {
            ui.asking = face
            ui.sayOn(face, null)
        }
        run { e ->
            val got = JSONObject(e.boHit(tag, input, note, kit, first))
            if (!got.optBoolean("ok")) main.post {
                val said = got.optString("said")
                if (face.isNotEmpty() && face == ui.onScreen) ui.sayOn(face, said) else ui.say(said, bad = true)
            }
        }
    }

    fun payoutTyped(typed: String) = run { e -> e.payoutTyped(typed) }

    fun openWallet(uri: String) = run { e -> e.openWallet(uri) }

    fun asidePlan() = run { e ->
        val plan = JSONObject(e.asidePlan())
        main.post { ui.gate.aside = plan }
    }

    fun wizardUp(at: String?) = run { e -> e.wizard(at) }

    fun wizChainLanded(cells: List<String>, done: (Boolean) -> Unit) = run { e ->
        val landed = e.wizChainLanded(cells)
        main.post { done(landed) }
    }

    fun checkPin(pin: String) {
        ui.asking = "bio-enable"
        run { e -> e.checkPin(pin) }
    }

    fun backupStored(stored: Boolean) = run { e -> e.backupStored(stored) }

    fun keyStored(stored: Boolean) = run { e -> e.keyStored(stored) }

    fun closeCard() = run { e -> e.closeCard() }

    fun section(s: String) = act("set-section", JSONObject().put("s", s))

    fun setting(step: String, vararg args: Pair<String, String>) {
        val asked = ++ui.stripAsked
        ui.strip = Strips.asked(ui.strip)
        step(step, *args, face = "settings") { ui.stripLanded = asked }
    }

    fun applied(list: JSONArray) {
        for (a in list.objects()) {
            val name = a.optString("applied")
            when (name) {
                "Unlocked" -> ui.gate.clear()
                "IdentityDeleted" -> {
                    val left = ui.settings?.obj("shown")?.obj("identities")?.arr("rows")?.objects()?.map { it.optString("id") }?.toSet()
                    dirs.avatars.listFiles()?.filter { left == null || it.name !in left }?.forEach { it.delete() }
                    ui.avatarGen++
                }
                "IdentityMade" -> ui.wiz.importing = false
                "Recovered", "KeyboxReset", "MachineAside", "BackupRestored", "PinChanged" -> {
                    if (name == "BackupRestored") {
                        ui.wiz.restoring = false
                        dirs.avatars.listFiles()?.forEach { it.delete() }
                        ui.avatarGen++
                    }
                    if (bio.on()) {
                        bio.void()
                        ui.bioOn = false
                        ui.say(w(if (name == "PinChanged") "BioPinChangedOff" else "BioTurnedOff"))
                    }
                    if (name != "PinChanged") ui.gate.clear()
                    if (name == "PinChanged") ui.changing = false
                }
                "Trouble" -> trouble(a.optJSONObject("fault") ?: JSONObject())
            }
        }
    }

    private fun trouble(f: JSONObject) {
        val code = f.optString("code")
        val human = f.optString("human")
        val g = ui.gate
        if (g.bioSent && code == "PIN_WRONG") {
            bio.void()
            ui.bioOn = false
            ui.say(w("BioTurnedOff"))
        }
        g.bioSent = false
        if (code == "KDF_BELOW_FLOOR") g.reseal = true
        if (ui.export.waiting) ui.export.waiting = false
        if (ui.key.waiting) ui.key.waiting = false
        val text = when (code) {
            "PIN_WRONG" -> Words.fill("PinWrongLeft", f.optString("tail"))
            "KDF_BELOW_FLOOR" -> human
            else -> human
        }
        val face = ui.asking
        if (face.isNotEmpty() && face == ui.onScreen) ui.sayOn(face, text, human)
    }

    override fun wake() {
        exec.execute { engine?.let { turnHere(it) } }
    }

    override fun turned(events: String) {
        val ev = JSONObject(events)
        main.post {
            ev.optJSONArray("applied")?.let { applied(it) }
            ev.optJSONArray("notices")?.objects()?.forEach { n ->
                val head = n.optString("head")
                if (!ui.claimedBy(head)) ui.say(head, n.optString("next"), n.optString("tone") == "bad")
            }
            ev.text("wizard")?.let { ui.wiz.open = true }
            ev.optJSONObject("pin")?.let { ui.pinCheck = it }
        }
    }

    override fun notify(id: String, title: String, body: String): String? = Watch.post(app, id, title, body)

    override fun installPackage(path: String): String? = Install.hand(app, path)

    override fun openExternal(url: String): String? {
        return try {
            app.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            null
        } catch (e: ActivityNotFoundException) {
            "E_APP_OPEN · ${e.message ?: "no app opens it"}"
        } catch (e: SecurityException) {
            "E_APP_OPEN · ${e.message ?: "refused"}"
        }
    }
}
