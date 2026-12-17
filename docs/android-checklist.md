# Android: real-device checklist

The Android app (`android/app`, the phone library `android/rust/eravon-mobile`) is built on a Mac or Linux host for one
ABI (`arm64-v8a`) and checked on the emulator. Neither the host tests nor the emulator run a real phone's installer, its
vendor's battery and storage rules, a low-memory device or a real fingerprint sensor. This list is for a person with an
arm64 phone on Android 11 or later: each item says what to do and what must be seen. An item that does not hold is a
finding; write down the item number, the phone model and Android version, what was seen and the exact words on screen.

Use a phone without Eravon installed for items 1 to 4.

## Build

0. With JDK 17, the Android SDK (platform 35, build-tools 35.0.1), NDK r27c and the Rust target `aarch64-linux-android`
   installed, in a clone of this repository with `JAVA_HOME`, `ANDROID_HOME` and `ANDROID_NDK_HOME` set:
   `cd android && ./gradlew --no-daemon assembleDebug bindingsCheck` finishes without errors.

## Installing

1. **Sideload**: copy the APK to the phone and open it from a file manager. The system asks to allow installs from that
   source; once allowed, the app installs. On a managed device, note each screen of the first-install flow (developer
   mode, the waiting day, the biometric or screen-lock confirmation) and whether it asked only once.
2. **Certificate**: on the host, `apksigner verify --print-certs <apk>` prints the certificate SHA-256 the release page
   gives, and `sha256sum <apk>` the file hash `SHA256SUMS.txt` gives.
3. **The other signature**: with a release-signed Eravon installed, installing a debug-signed one is refused, and the
   words of the refusal name the signature. Note them.
4. **Upgrade**: installing a newer release-signed APK over an older one keeps the identities, orders and settings.

## Links and returns

5. **Link from the browser**: tap an `eravon://open?e=…` link in a browser. Eravon opens on the payment page of that link.
6. **Cold start**: with Eravon closed (swiped away), tap the same link. Eravon starts, asks for the passcode, then opens on
   that payment page.
7. **Turning and dark mode**: on the payment page, turn the phone and switch the system to dark mode. The page stays
   where it was and the link is not opened a second time.
8. **Return**: open an `eravon://launch?e=…&back=https://…` link and pay. When the money lands the browser comes to the
   front on the return address. Back in Eravon, the result card still has the Return key, and pressing it opens the
   return address again.
9. **App return**: the same with a `back` that is another app's scheme (such as `com.example.shop://paid`); that app
   comes to the front. With the calling app stopped by the system, note what happened.

## Files

10. **Read in**: pick a file for each of: the payment link's order file, an attached text segment, an image check, a
    backup to view, a backup to restore, an evidence file and an evidence folder. Each is taken, including a file with
    a Chinese name.
11. **Save to**: export a whole-machine backup and save it to a folder you choose; the file is there. Export again and
    cancel the save: the app says the backup was not saved, and Settings › Local data does not show it as the last
    backup. Do the same with a key file: cancelled, the identity is not marked backed up.
12. **Folders**: export a dossier and choose a folder: the dossier's files and its subfolders are written there. Save an
    evidence package to a folder the same way.
13. **Share**: share an export, a complaint file and an evidence package; the share sheet lists them and another app
    receives every file.

## Notifications

14. **Refused**: refuse the notification permission when asked. It is not asked again on the next start. A reminder that
    would have been a notification is said in the app, not more than once per kind in a row.
15. **Allowed**: allow notifications in the system settings (Settings › Messages and notifications in the app opens them). With the
    app open, an order near its deadline gives one system notification.
16. **Background watch, locked**: turn on Settings › Messages and notifications › Background watch, lock the phone, and have the
    seller deliver an order. Within about fifteen minutes one notification comes: the product name as its title,
    "The seller delivered; please confirm receipt" as its text, no order number. Tapping it opens the app.
17. **Background watch, killed**: with the watch on, force-stop the app in system settings, restart the phone, and
    have the seller deliver another order. The notification still comes without opening the app.
18. **Background watch, off**: turn the watch off. The app's private storage holds no `watch` files and no further
    background notification comes; Settings › Apps › Eravon shows no pending background work.
19. **Battery saving**: with battery saving on, the round may come later than fifteen minutes; note how late.

## Life cycle

20. **Lock by idle time**: set the idle time to one minute, leave the app for two minutes, and come back. The lock screen
    is shown. Typing in a dialog counts as use: in Change passcode, type for ninety seconds; the app does not lock.
21. **Killed**: with the app in the background, have the system stop it (or force-stop it in system settings). Opening
    it again asks for the passcode and keeps everything that had landed.
22. **Turning**: on each main page, turn the phone. No page loses what was typed.

## Low-memory unlock

23. **Time**: on a phone with 3 GB of memory or less, unlock with the passcode. Note the time from the last digit to the
    home page, and whether the app was ever stopped by the system while unlocking.
24. **Fingerprint**: turn on fingerprint unlock (Settings › Security), unlock with it, then add a new fingerprint in the
    system settings: the next unlock says fingerprint unlock was turned off and takes the passcode. Change the passcode,
    restore a backup and reset the key store: each turns fingerprint unlock off.

## Platform

25. **Not checked elsewhere**: note whether the app keeps the right time zone after the phone's zone changes, whether hard links and `/dev/urandom` work on this vendor's build, whether the phone uses 16 KB pages,
    whether a system proxy set in Wi-Fi settings is followed (Settings › Network › Proxy › System), and that the app's
    data is not in the system's cloud backup (Settings › System › Backup lists no Eravon data). The app's permissions
    (Settings › Apps › Eravon › Permissions) are network, network state, notifications, fingerprint, camera, running
    at startup (for the background watch) and installing unknown apps (for the in-app update), and nothing else.

## Update

25a. **In-app update**: with a newer release on the release page, Settings › About shows it with **Download update**;
    press it: the progress shows, then the checksum and the on-chain record are checked and **Install** appears. With
    installing unknown apps not allowed, **Install** first asks to allow it in system settings; allow it, come back,
    and the system install dialog opens. Turn the network off while downloading: the row says the download was
    interrupted and offers to download again. Close the app after the package is verified and open About again: it
    still offers **Install** without downloading again. Cancel the system dialog: About says it was not installed and
    the package is kept.
25b. **Background reminders when notifications are off**: turn notifications off for Eravon, let a reminder come due
    while the app is closed, turn notifications on again: the next background round or opening the app shows it.

## Scanning

26. **Scan**: on the payment link page, press Scan. The system asks for the camera once; allow it. Point the camera at a
    payment link's QR code: the payment page opens on that link. Point it at another QR code (a web address): the
    viewfinder says it is not an Eravon payment link. Turn the flashlight on and off.
27. **Refused**: on a fresh install, refuse the camera. The page says there is no camera access and offers the system
    settings and photos; pressing Scan again does not ask again.
28. **From photos**: choose a picture of a payment link's QR code from photos: the payment page opens on it. No storage
    permission was asked for.
