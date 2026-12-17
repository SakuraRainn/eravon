package com.kaptonia.eravon.app

import android.content.Context
import java.io.File

object DebugStations {
    const val FILE = "debug-stations"

    fun apply(ctx: Context) {
        val f = File(ctx.filesDir, FILE)
        val line = runCatching { f.readText().trim() }.getOrNull()?.takeIf { it.isNotEmpty() } ?: return
        android.system.Os.setenv("ERAVON_POST_STATIONS", line, true)
    }
}
