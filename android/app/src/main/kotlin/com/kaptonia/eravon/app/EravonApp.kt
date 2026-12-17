package com.kaptonia.eravon.app

import android.app.Application

class EravonApp : Application() {
    lateinit var host: Host
        private set

    override fun onCreate() {
        super.onCreate()
        DebugStations.apply(this)
        host = Host(this)
    }
}
