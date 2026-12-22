package com.kaptonia.eravon.app

import android.graphics.BitmapFactory
import androidx.activity.compose.BackHandler
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.UseCaseGroup
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import java.util.concurrent.Executors

private const val FINDER_DP = 264
private const val FINDER_TOP_DP = 136

fun startScan(host: Host, act: MainActivity) {
    host.ui.scanBad = ""
    host.ui.torch = false
    act.askCamera { ok -> host.ui.scan = if (ok) "live" else "denied" }
}

private fun bytes(p: ImageProxy.PlaneProxy): ByteArray {
    val buf = p.buffer
    return ByteArray(buf.remaining()).also { buf.get(it) }
}

private fun frame(img: ImageProxy, view: android.view.View): String? {
    val (y, u, v) = img.planes
    val f = Yuv(bytes(y), y.rowStride, bytes(u), bytes(v), v.rowStride, v.pixelStride, img.width, img.height)
    val w = view.width.toFloat()
    val h = view.height.toFloat()
    val c = img.cropRect
    val crop = Area(c.left, c.top, c.right, c.bottom)
    if (w <= 0f || h <= 0f) return Qr.read(f, crop)
    val d = view.resources.displayMetrics.density
    val side = FINDER_DP * d
    val pad = side / 8f
    val left = (w - side) / 2f
    val top = FINDER_TOP_DP * d
    val box = Qr.box(crop, img.imageInfo.rotationDegrees, (left - pad) / w, (top - pad) / h, (left + side + pad) / w, (top + side + pad) / h)
    return Qr.read(f, box)
}

internal fun scanSaid(bad: String): String = when (bad) {
    "unread" -> "PhoneScanUnread"
    "login" -> "LgScanned"
    else -> "PhoneScanNotLink"
}

private fun found(host: Host, text: String) {
    val ui = host.ui
    val web = uniffi.eravon_mobile.webLink(text)
    val pay = uniffi.eravon_mobile.isPayLink(text)
    if (!pay && web != "prove") {
        ui.scanBad = web.ifEmpty { "notLink" }
        return
    }
    ui.scan = ""
    ui.scanBad = ""
    ui.torch = false
    if (pay) {
        host.step("pl-tab", "v" to "pay")
        host.openLink(text.trim())
    } else {
        host.pushUrl(text.trim())
    }
}

private fun fromPhoto(host: Host, act: MainActivity) {
    act.pickPhoto { uri ->
        if (uri == null) return@pickPhoto
        val text = runCatching {
            val opts = BitmapFactory.Options().apply { inSampleSize = 1 }
            val bmp = act.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, opts) } ?: return@runCatching null
            val px = IntArray(bmp.width * bmp.height)
            bmp.getPixels(px, 0, bmp.width, 0, 0, bmp.width, bmp.height)
            Qr.read(px, bmp.width, bmp.height, Area(0, 0, bmp.width, bmp.height))
        }.getOrNull()
        if (text == null) host.ui.scanBad = "unread" else found(host, text)
    }
}

@Composable
fun ScanPage(host: Host, act: MainActivity) {
    val ui = host.ui
    BackHandler { ui.scan = ""; ui.torch = false }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (ui.scan == "live") {
            Viewfinder(ui.torch) { found(host, it) }
            Canvas(Modifier.fillMaxSize()) {
                val side = FINDER_DP.dp.toPx()
                val top = Offset((size.width - side) / 2f, FINDER_TOP_DP.dp.toPx())
                val hole = Path().apply { addRoundRect(androidx.compose.ui.geometry.RoundRect(top.x, top.y, top.x + side, top.y + side, CornerRadius(28.dp.toPx()))) }
                clipPath(hole, ClipOp.Difference) { drawRect(Color.Black.copy(alpha = 0.52f)) }
                drawRoundRect(Color.White, top, Size(side, side), CornerRadius(28.dp.toPx()), style = Stroke(4.dp.toPx()))
            }
        }
        Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            Row(Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 4.dp), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { ui.scan = ""; ui.torch = false }) { Icon(Sym.close, contentDescription = w("ToastClose"), tint = Color.White) }
                if (ui.scan == "live") IconButton(onClick = { ui.torch = !ui.torch }) { Icon(if (ui.torch) Sym.flashlightOn else Sym.flashlightOff, contentDescription = w("PhoneScanTorch"), tint = Color.White) }
            }
            if (ui.scan == "live") {
                Spacer(Modifier.height(72.dp + FINDER_DP.dp + 28.dp))
                Row(Modifier.fillMaxWidth().padding(horizontal = 32.dp), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                    val bad = ui.scanBad.isNotEmpty()
                    if (bad) {
                        Icon(Sym.error, contentDescription = null, tint = Color(0xFFFFB4AB), modifier = Modifier.size(20.dp))
                        Spacer(Modifier.width(8.dp))
                    }
                    Text(w(if (bad) scanSaid(ui.scanBad) else "PhoneScanHint"), color = if (bad) Color(0xFFFFB4AB) else Color.White, textAlign = TextAlign.Center)
                }
            } else {
                Column(Modifier.fillMaxWidth().padding(top = 150.dp, start = 40.dp, end = 40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon(Sym.noPhotography, contentDescription = null, tint = Color.White.copy(alpha = 0.8f), modifier = Modifier.size(56.dp))
                    Spacer(Modifier.height(12.dp))
                    Text(w("PhoneScanNoCamera"), color = Color.White, style = androidx.compose.material3.MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
                    if (ui.scanBad.isNotEmpty()) Text(w(scanSaid(ui.scanBad)), color = Color(0xFFFFB4AB), textAlign = TextAlign.Center, modifier = Modifier.padding(top = 12.dp))
                }
            }
            Spacer(Modifier.weight(1f))
            Column(Modifier.fillMaxWidth().padding(bottom = 56.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (ui.scan == "denied") Button(onClick = { act.appSettings() }, colors = ButtonDefaults.buttonColors(containerColor = Color.White, contentColor = Color(0xFF111111))) { Text(w("PhoneScanSettings")) }
                FilledTonalButton(onClick = { fromPhoto(host, act) }, colors = ButtonDefaults.filledTonalButtonColors(containerColor = Color.White.copy(alpha = 0.16f), contentColor = Color.White)) {
                    Icon(Sym.photoLibrary, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text(w("PhoneScanAlbum"))
                }
            }
        }
    }
}

@Composable
private fun Viewfinder(torch: Boolean, onText: (String) -> Unit) {
    val owner = LocalLifecycleOwner.current
    val context = LocalContext.current
    var camera by remember { mutableStateOf<Camera?>(null) }
    val worker = remember { Executors.newSingleThreadExecutor() }
    DisposableEffect(Unit) {
        onDispose {
            runCatching { ProcessCameraProvider.getInstance(context).get().unbindAll() }
            worker.shutdown()
        }
    }
    LaunchedEffect(torch, camera) { camera?.cameraControl?.enableTorch(torch) }
    AndroidView(factory = { c ->
        PreviewView(c).also { view ->
            val future = ProcessCameraProvider.getInstance(c)
            future.addListener({
                val provider = future.get()
                fun bind() {
                    val port = view.viewPort ?: run { view.post { bind() }; return }
                    val preview = Preview.Builder().build().also { it.surfaceProvider = view.surfaceProvider }
                    val sharp = ResolutionSelector.Builder().setResolutionStrategy(ResolutionStrategy(android.util.Size(1280, 720), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER)).build()
                    val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).setResolutionSelector(sharp).build()
                    analysis.setAnalyzer(worker) { img ->
                        val text = runCatching { frame(img, view) }.getOrNull()
                        img.close()
                        if (text != null) view.post { onText(text) }
                    }
                    provider.unbindAll()
                    val group = UseCaseGroup.Builder().setViewPort(port).addUseCase(preview).addUseCase(analysis).build()
                    camera = runCatching { provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, group) }.getOrNull()
                }
                bind()
            }, ContextCompat.getMainExecutor(c))
        }
    }, modifier = Modifier.fillMaxSize())
}
