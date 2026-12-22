package com.kaptonia.eravon.app

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.core.content.FileProvider
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.coroutines.delay

data class Picked(val name: String, val file: File, val bytes: Long = file.length(), val over: Boolean = false)

private const val OCTETS = "application/octet-stream"

class MainActivity : ComponentActivity() {
    private val host: Host get() = (application as EravonApp).host

    private val openDoc = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val done = host.picking
        host.picking = null
        val cap = host.pickCap
        host.pickCap = null
        val got = uri?.let { copyIn(it, cap) }
        if (uri != null && got == null) host.ui.say(w("MsgPickFailed"), bad = true)
        done?.invoke(got)
    }

    private val createDoc = registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val (file, done) = host.storing ?: return@registerForActivityResult
        host.storing = null
        val stored = if (uri == null) null else runCatching {
            contentResolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } } != null
        }.getOrDefault(false)
        done(stored)
    }

    private val notifyAsk = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    private var cameraDone: ((Boolean) -> Unit)? = null

    private val cameraAsk = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        val done = cameraDone
        cameraDone = null
        done?.invoke(ok)
    }

    private var photoDone: ((Uri?) -> Unit)? = null

    private val photoPick = registerForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        val done = photoDone
        photoDone = null
        done?.invoke(uri)
    }

    private var folderDone: ((Uri?) -> Unit)? = null

    private val openTree = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        val done = folderDone
        folderDone = null
        done?.invoke(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        host.start()
        if (savedInstanceState == null && (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0 && !Install.landed(this, host, intent)) take(intent)
        host.activity = this
        setContent { EravonTheme(host.ui.vault?.optString("look") ?: "") { Root(host, this) } }
    }

    override fun onDestroy() {
        if (host.activity === this) host.activity = null
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (!Install.landed(this, host, intent)) take(intent)
    }

    override fun onStart() {
        super.onStart()
        host.foreground()
        Install.back(this, host)
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) host.touch()
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) host.touch()
        return super.dispatchKeyEvent(event)
    }

    private fun take(i: Intent) {
        i.getStringExtra(Watch.REMIND)?.split(":")?.takeIf { it.size >= 3 && it[0] == "msg" }?.let { k ->
            host.ui.chatFrom = "inbox"
            host.step("home-order", "i" to k[1], "tab" to "messages", "line" to k[2], face = "chat")
        }
        val url = i.dataString
        if (i.action == Intent.ACTION_VIEW && url != null) host.pushUrl(url)
        setIntent(Intent(this, MainActivity::class.java))
    }

    fun pick(done: (Picked?) -> Unit) {
        host.picking = done
        openDoc.launch(arrayOf("*/*"))
    }

    fun pickUpTo(cap: Long, done: (Picked?) -> Unit) {
        host.pickCap = cap
        pick(done)
    }

    fun store(file: File, done: (Boolean?) -> Unit) {
        host.storing = file to done
        createDoc.launch(file.name)
    }

    fun pickFolder(done: (Picked?) -> Unit) {
        folderDone = { uri -> done(uri?.let { copyTreeIn(it) }) }
        openTree.launch(null)
    }

    fun storeFolder(files: List<File>, done: (Boolean?) -> Unit) = storeTyped(files.map { it to OCTETS }, done)

    fun storeTyped(files: List<Pair<File, String>>, done: (Boolean?) -> Unit) {
        folderDone = { uri -> done(if (uri == null) null else runCatching { files.all { (f, mime) -> writeInto(uri, f, mime) } }.getOrDefault(false)) }
        openTree.launch(null)
    }

    fun view(file: File) {
        val dir = host.dirs.fresh(File(cacheDir, "share"))
        val to = File(dir, file.name)
        runCatching { file.copyTo(to, overwrite = true) }.onFailure { host.ui.say(w("MsgOpenFailed"), bad = true); return }
        val uri = FileProvider.getUriForFile(this, "$packageName.files", to)
        val mime = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "*/*"
        val open = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        runCatching { startActivity(Intent.createChooser(open, null)) }.onFailure { host.ui.say(w("MsgOpenFailed"), bad = true) }
    }

    fun share(files: List<File>) = shareTyped(files.map { it to OCTETS })

    fun shareTyped(typed: List<Pair<File, String>>) {
        val files = typed.map { it.first }
        val dir = host.dirs.fresh(File(cacheDir, "share"))
        val uris = ArrayList(files.map { f ->
            val to = File(dir, f.name)
            f.copyTo(to, overwrite = true)
            FileProvider.getUriForFile(this, "$packageName.files", to)
        })
        val send = if (uris.size == 1) {
            Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0])
        } else {
            Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
        }
        send.type = typed.map { it.second }.distinct().singleOrNull() ?: "*/*"
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(Intent.createChooser(send, null))
    }

    private fun writeInto(tree: Uri, f: File, mime: String): Boolean {
        val doc = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        val made = DocumentsContract.createDocument(contentResolver, doc, mime, f.name) ?: return false
        return contentResolver.openOutputStream(made)?.use { out -> f.inputStream().use { it.copyTo(out) }; true } ?: false
    }

    private fun copyTreeIn(tree: Uri): Picked? = runCatching {
        val rootId = DocumentsContract.getTreeDocumentId(tree)
        val name = DocumentsContract.buildDocumentUriUsingTree(tree, rootId).let { u ->
            contentResolver.query(u, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
        } ?: "folder"
        val into = File(host.dirs.fresh(host.dirs.inbox), name)
        copyChildren(tree, rootId, into)
        Picked(name, into)
    }.getOrNull()

    private fun copyChildren(tree: Uri, parentId: String, into: File) {
        into.mkdirs()
        val kids = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId)
        val cols = arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME, DocumentsContract.Document.COLUMN_MIME_TYPE)
        contentResolver.query(kids, cols, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val (id, name, mime) = Triple(c.getString(0), c.getString(1).substringAfterLast('/'), c.getString(2))
                if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                    copyChildren(tree, id, File(into, name))
                } else {
                    contentResolver.openInputStream(DocumentsContract.buildDocumentUriUsingTree(tree, id))?.use { input -> File(into, name).outputStream().use { input.copyTo(it) } }
                }
            }
        }
    }

    fun pasted(): String? = getSystemService(ClipboardManager::class.java).primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString()?.trim()

    fun copy(text: String) {
        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Eravon", text))
        host.ui.say(w("SaidCopied"))
    }

    fun askNotify() {
        val kept = getSharedPreferences("host", MODE_PRIVATE)
        if (kept.getBoolean("notifyAsked", false)) return
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            kept.edit().putBoolean("notifyAsked", true).apply()
            notifyAsk.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    fun notifyAllowed(): Boolean {
        val nm = getSystemService(android.app.NotificationManager::class.java)
        val asked = Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
        return !asked && nm.areNotificationsEnabled()
    }

    fun cameraAllowed(): Boolean = checkSelfPermission(Manifest.permission.CAMERA) == android.content.pm.PackageManager.PERMISSION_GRANTED

    fun askCamera(done: (Boolean) -> Unit) {
        val kept = getSharedPreferences("host", MODE_PRIVATE)
        when {
            cameraAllowed() -> done(true)
            kept.getBoolean("cameraAsked", false) -> done(false)
            else -> {
                kept.edit().putBoolean("cameraAsked", true).apply()
                cameraDone = done
                cameraAsk.launch(Manifest.permission.CAMERA)
            }
        }
    }

    fun pickPhoto(done: (Uri?) -> Unit) {
        photoDone = done
        photoPick.launch(androidx.activity.result.PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    }

    fun appSettings() {
        startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }

    fun notifySettings() {
        startActivity(Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, packageName))
    }

    fun storeTree(dir: File, done: (Boolean?) -> Unit) {
        folderDone = { uri -> done(if (uri == null) null else runCatching { treeInto(uri, DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri)), dir) }.getOrDefault(false)) }
        openTree.launch(null)
    }

    private fun treeInto(tree: Uri, parent: Uri, f: File): Boolean {
        if (f.isDirectory) {
            val made = DocumentsContract.createDocument(contentResolver, parent, DocumentsContract.Document.MIME_TYPE_DIR, f.name) ?: return false
            return (f.listFiles() ?: emptyArray()).sortedBy { it.name }.all { treeInto(tree, made, it) }
        }
        val made = DocumentsContract.createDocument(contentResolver, parent, "application/octet-stream", f.name) ?: return false
        return contentResolver.openOutputStream(made)?.use { out -> f.inputStream().use { it.copyTo(out) }; true } ?: false
    }

    private fun copyIn(uri: Uri, cap: Long? = null): Picked? = runCatching {
        val (shown, size) = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) to (if (c.isNull(1)) -1L else c.getLong(1)) else null to -1L } ?: (null to -1L)
        val name = (shown ?: uri.lastPathSegment ?: "file").substringAfterLast('/').ifEmpty { "file" }
        if (cap != null && size > cap) return@runCatching Picked(name, File(name), size, over = true)
        val into = File(host.dirs.fresh(host.dirs.inbox), name)
        contentResolver.openInputStream(uri)?.use { input -> into.outputStream().use { input.copyTo(it) } } ?: return null
        Picked(name, into)
    }.getOrNull()
}

@Composable
fun Root(host: Host, act: MainActivity) {
    val ui = host.ui
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onBackground) {
        val fatal = ui.fatal
        val step = wizardStep(ui)
        LaunchedEffect(step) {
            if (step == "pin" || step == "key" || step == "network") ui.wiz.open = true
            if (ui.vault != null) host.wizardUp(step)
        }
        LaunchedEffect(ui.card) {
            if (ui.card != "none") {
                ui.enabling = false
                ui.changing = false
                ui.security = false
                closeWords(ui)
            } else {
                ui.gate.bioAsked = false
            }
        }
        LaunchedEffect(ui.key.storing) {
            val file = ui.key.storing ?: return@LaunchedEffect
            if (host.storing != null) return@LaunchedEffect
            act.store(file) { got ->
                val stored = got == true
                host.keyStored(stored)
                if (stored) file.parentFile?.deleteRecursively()
                ui.key.clear()
            }
        }
        LaunchedEffect(ui.export.storing) {
            val file = ui.export.storing ?: return@LaunchedEffect
            if (host.storing != null) return@LaunchedEffect
            act.store(file) { got ->
                val stored = got == true
                host.backupStored(stored)
                if (stored) file.parentFile?.deleteRecursively()
                ui.export.clear()
                ui.wiz.exporting = false
            }
        }
        when {
            fatal != null -> Text(fatal, color = MaterialTheme.colorScheme.error, modifier = Modifier.safeDrawingPadding().padding(24.dp))
            !ui.fresh || ui.vault == null -> {}
            ui.card != "none" -> Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f)) { GateScreen(host, act) }
                Said(ui, Modifier)
            }
            step != null -> Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f)) { WizardScreen(host, act, step) }
                Said(ui, Modifier)
            }
            else -> {
                MainScreen(host, act)
                WebCard(host, act)
            }
        }
        if (fatal != null || !ui.fresh || ui.vault == null) Said(ui, Modifier.align(Alignment.BottomCenter))
        }
    }
}

@Composable
private fun Said(ui: Ui, modifier: Modifier) {
    val top = ui.said.lastOrNull() ?: return
    LaunchedEffect(top.id) {
        delay(if (top.bad) 6000 else 3500)
        ui.said.remove(top)
    }
    Snackbar(modifier = modifier.safeDrawingPadding().padding(16.dp)) {
        Column {
            Text(top.head)

        }
    }
}
