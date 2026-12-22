package com.kaptonia.eravon.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONArray
import org.json.JSONObject

data class Said(val head: String, val next: String, val bad: Boolean, val id: Int)

class Gate {
    var recover by mutableStateOf(false)
    var reseal by mutableStateOf(false)
    var pin by mutableStateOf("")
    var first by mutableStateOf("")
    var words by mutableStateOf(List(12) { "" })
    var byFile by mutableStateOf(false)
    var file by mutableStateOf<Picked?>(null)
    var filePassword by mutableStateOf("")
    var fromBackup by mutableStateOf(false)
    var backupPassword by mutableStateOf("")
    var aside by mutableStateOf<JSONObject?>(null)
    var bioAsked by mutableStateOf(false)
    var bioSent by mutableStateOf(false)

    fun clear() {
        recover = false
        reseal = false
        pin = ""
        first = ""
        words = List(12) { "" }
        byFile = false
        file = null
        filePassword = ""
        fromBackup = false
        backupPassword = ""
        aside = null
        bioSent = false
    }

    fun back() {
        val keepReseal = reseal
        clear()
        reseal = keepReseal
    }
}

class Wiz {
    var at by mutableStateOf<String?>(null)
    var open by mutableStateOf(false)
    var pin by mutableStateOf("")
    var first by mutableStateOf("")
    var label by mutableStateOf("")
    var wordsOpen by mutableStateOf(false)
    var wordsSeen by mutableStateOf(false)
    var confirming by mutableStateOf(false)
    var answers by mutableStateOf(List(3) { "" })
    var shown by mutableStateOf<List<String>>(emptyList())
    var importing by mutableStateOf(false)
    var importWords by mutableStateOf(List(12) { "" })
    var restoring by mutableStateOf(false)
    var restoreFile by mutableStateOf<Picked?>(null)
    var restorePassword by mutableStateOf("")
    var pick by mutableIntStateOf(0)
    var test by mutableStateOf(false)
    var custom by mutableStateOf(false)
    var cells by mutableStateOf<List<String>>(emptyList())
    var customAsked by mutableStateOf(false)
    var exporting by mutableStateOf(false)
}

class Export {
    var settings by mutableStateOf(false)
    var password by mutableStateOf("")
    var again by mutableStateOf("")
    var pin by mutableStateOf("")
    var waiting by mutableStateOf(false)
    var storing by mutableStateOf<java.io.File?>(null)

    fun clear() {
        password = ""
        again = ""
        pin = ""
        waiting = false
        storing = null
        settings = false
    }
}

class Send {
    var amount by mutableStateOf("")
    var to by mutableStateOf("")
    var filled by mutableStateOf("")

    fun clear() {
        amount = ""
        to = ""
        filled = ""
    }
}

class ChainForm {
    var begun = false
        private set
    var preset by mutableIntStateOf(-1)
    var cells by mutableStateOf<List<String>>(emptyList())
    val presetTyped = mutableStateMapOf<Long, List<String>>()
    var sent by mutableStateOf(false)
    var fixedOpen by mutableStateOf(false)

    fun begin(preset: Int, cells: List<String>) {
        if (begun) return
        begun = true
        this.preset = preset
        this.cells = cells
    }
}

class KeyOut {
    var password by mutableStateOf("")
    var again by mutableStateOf("")
    var pin by mutableStateOf("")
    var open by mutableStateOf(false)
    var waiting by mutableStateOf(false)
    var storing by mutableStateOf<java.io.File?>(null)

    fun clear() {
        password = ""
        again = ""
        pin = ""
        open = false
        waiting = false
        storing = null
    }
}

class Complain {
    var text by mutableStateOf("")
    var guild by mutableStateOf("")
    var files by mutableStateOf<List<Triple<String, String, String>>>(emptyList())
    var open by mutableStateOf(false)

    fun clear() {
        text = ""
        guild = ""
        files = emptyList()
        open = false
    }
}

class Ui {
    var vault by mutableStateOf<JSONObject?>(null)
    var wallet by mutableStateOf<JSONObject?>(null)
    var queue by mutableStateOf<JSONObject?>(null)
    var exports by mutableStateOf<JSONObject?>(null)
    var addrbook by mutableStateOf<JSONObject?>(null)
    var post by mutableStateOf<JSONObject?>(null)
    var chatFrom by mutableStateOf("overview")
    val book = BookUi()
    var settings by mutableStateOf<JSONObject?>(null)
    var resultFor by mutableStateOf("")
    var scan by mutableStateOf("")
    var scanBad by mutableStateOf("")
    var torch by mutableStateOf(false)
    var receive by mutableStateOf(false)
    var findTx by mutableStateOf(false)
    var exAt by mutableStateOf<java.io.File?>(null)
    var picker by mutableStateOf(false)
    var dialog by mutableStateOf("")
    var wordsPage by mutableStateOf("")
    var newStep by mutableIntStateOf(1)
    var newAnswers by mutableStateOf(List(3) { "" })
    var newLabel by mutableStateOf("")
    var newTest by mutableStateOf(false)
    var proxyPage by mutableStateOf(false)
    var licences by mutableStateOf(false)
    var photos by mutableStateOf(false)
    var avatarSheet by mutableStateOf(false)
    var payPage by mutableStateOf("")
    var orderLinkTab by mutableStateOf<String?>(null)
    var payOther by mutableStateOf(false)
    var avatarGen by mutableIntStateOf(0)
    var picked by mutableStateOf<Picked?>(null)
    val send = Send()
    var swapAmount by mutableStateOf("")
    var swapTake by mutableStateOf(false)
    var nodePrefill by mutableStateOf<Pair<Long, String>?>(null)
    val key = KeyOut()
    val complain = Complain()
    var wizard by mutableStateOf<JSONObject?>(null)
    var shell by mutableStateOf<JSONObject?>(null)
    var home by mutableStateOf<JSONObject?>(null)
    var paylink by mutableStateOf<JSONObject?>(null)
    var orders by mutableStateOf<JSONObject?>(null)
    var lastTab = "home"
    var payConfirm by mutableStateOf(false)
    var evPath by mutableStateOf<Picked?>(null)
    var evNote by mutableStateOf("")
    var evKit by mutableStateOf<String?>(null)
    var offerIn by mutableStateOf("")
    var sweepToken by mutableStateOf("")
    private var addChainAt by mutableStateOf<Long?>(null)
    var chainForm by mutableStateOf(ChainForm())
        private set
    var addChain: Long?
        get() = addChainAt
        set(v) {
            addChainAt = v
            chainForm = ChainForm()
        }
    var addWallet by mutableStateOf(false)
    var actSel by mutableStateOf<JSONObject?>(null)
    var actsPage by mutableStateOf(false)
    var page by mutableStateOf("home")
    var card by mutableStateOf("none")
    var fresh by mutableStateOf(true)
    var fatal by mutableStateOf<String?>(null)
    var bioOn by mutableStateOf(false)
    var security by mutableStateOf(false)
    var changing by mutableStateOf(false)
    var enabling by mutableStateOf(false)
    var pinCheck by mutableStateOf<JSONObject?>(null)
    var trouble by mutableStateOf<Pair<String, String>?>(null)
    var strip by mutableStateOf(StripState())
    var stripAsked = 0
    var stripLanded = 0
    var asking = ""
    var onScreen = ""
    private var claimed: Pair<List<String>, Long>? = null
    val gate = Gate()
    val wiz = Wiz()
    val export = Export()
    val said = mutableStateListOf<Said>()
    private var next = 0

    fun say(head: String, next: String = "", bad: Boolean = false) {
        if (head.isEmpty()) return
        said.add(Said(head, next, bad, this.next++))
        while (said.size > 3) said.removeAt(0)
    }

    fun troubleOn(face: String): String? = trouble?.takeIf { it.first == face }?.second

    fun sayOn(face: String, text: String?, human: String = "") {
        if (text.isNullOrEmpty()) {
            if (trouble?.first == face) trouble = null
            return
        }
        trouble = face to text
        claimed = listOf(text, human).filter { it.isNotEmpty() } to System.currentTimeMillis()
    }

    fun claimedBy(head: String): Boolean {
        val (texts, at) = claimed ?: return false
        if (System.currentTimeMillis() - at > 5000 || head.isEmpty()) return false
        return texts.any { it == head || it.startsWith(head) || head.startsWith(it) }
    }

    fun flying(kind: String): Boolean {
        val f = shell?.optJSONArray("flying") ?: return false
        return (0 until f.length()).any { f.optString(it) == kind }
    }

    fun reading(page: String): Boolean {
        val f = shell?.optJSONArray("flying") ?: return false
        return (0 until f.length()).any { f.optString(it) == page || f.optString(it).startsWith("$page-") }
    }
}

fun JSONObject.text(key: String): String? = if (isNull(key) || !has(key)) null else optString(key)

fun JSONArray.objects(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

fun JSONArray.texts(): List<String> = (0 until length()).map { optString(it) }
