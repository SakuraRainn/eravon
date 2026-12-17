package com.kaptonia.eravon.app

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import java.io.File
import org.json.JSONObject

object Install {
    const val ACTION = "com.kaptonia.eravon.app.INSTALLED"
    const val ALLOW = "allow"

    @Volatile
    var waiting = false

    fun hand(ctx: Context, path: String): String? {
        if (!ctx.packageManager.canRequestPackageInstalls()) return ALLOW
        val file = File(path)
        return try {
            val installer = ctx.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(ctx.packageName)
            if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
            val id = installer.createSession(params)
            installer.openSession(id).use { s ->
                s.openWrite("base.apk", 0, file.length()).use { out ->
                    file.inputStream().use { it.copyTo(out) }
                    s.fsync(out)
                }
                val back = Intent(ctx, MainActivity::class.java).setAction(ACTION).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                s.commit(PendingIntent.getActivity(ctx, id, back, flags).intentSender)
            }
            null
        } catch (e: Exception) {
            e.message ?: e.javaClass.simpleName
        }
    }

    fun allow(act: MainActivity) {
        waiting = true
        act.startActivity(Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${act.packageName}")))
    }

    fun back(act: MainActivity, host: Host) {
        if (!waiting) return
        waiting = false
        host.family(JSONObject().put("do", "PhoneUpdate").put("step", "install").put("again", true), "settings")
    }

    fun landed(act: MainActivity, host: Host, i: Intent): Boolean {
        if (i.action != ACTION) return false
        val status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            val confirm = if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) else @Suppress("DEPRECATION") i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
            if (confirm != null) act.startActivity(confirm)
            return true
        }
        val message = i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE).orEmpty()
        val code = if (status < 0) 1L else status.toLong()
        host.family(JSONObject().put("do", "PhoneUpdate").put("step", "installed").put("status", code).put("message", message), "settings")
        return true
    }
}
