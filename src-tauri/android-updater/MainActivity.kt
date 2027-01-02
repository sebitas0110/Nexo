package dev.nexo.vault

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.File
import java.io.FileInputStream
import java.lang.ref.WeakReference
import java.security.MessageDigest

/**
 * Dedicated FileProvider subclass so AndroidManifest.xml never declares two <provider>
 * entries sharing the exact same androidx.core.content.FileProvider class as Tauri's core.
 */
class NexoUpdateFileProvider : FileProvider()

object NexoUpdaterState {
  const val ACTION_INSTALL_COMMIT = "dev.nexo.vault.ACTION_INSTALL_COMMIT"
  const val EXTRA_APK_PATH = "dev.nexo.vault.EXTRA_APK_PATH"

  @Volatile
  var currentActivity: WeakReference<MainActivity>? = null

  @Volatile
  var currentWebView: WeakReference<WebView>? = null

  @Volatile
  var pendingApkPath: String? = null

  fun emitJsInstallResult(status: String, message: String, detailCode: Int = 0) {
    val act = currentActivity?.get() ?: return
    val wv = currentWebView?.get() ?: return
    val payload = JSONObject().apply {
      put("status", status)
      put("message", message)
      put("code", detailCode)
    }.toString()

    act.runOnUiThread {
      try {
        wv.evaluateJavascript(
          "window.dispatchEvent(new CustomEvent('nexo-android-install-result', { detail: $payload }));",
          null
        )
      } catch (_: Exception) {
      }
    }
  }

  fun isValidZipHeader(file: File): Boolean {
    if (!file.exists() || file.length() < 1024L) return false
    return try {
      FileInputStream(file).use { fis ->
        val hdr = ByteArray(4)
        val read = fis.read(hdr)
        read == 4 &&
          hdr[0] == 0x50.toByte() &&
          hdr[1] == 0x4B.toByte() &&
          hdr[2] == 0x03.toByte() &&
          hdr[3] == 0x04.toByte()
      }
    } catch (_: Exception) {
      false
    }
  }

  fun consumePendingApkIfPermitted(activity: MainActivity) {
    val path = pendingApkPath ?: return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
      !activity.packageManager.canRequestPackageInstalls()
    ) {
      return
    }
    pendingApkPath = null
    val apkFile = File(path)
    if (isValidZipHeader(apkFile)) {
      emitJsInstallResult("staging", "Permiso concedido. Preparando instalador de Android...")
      startPackageInstallerSession(activity, apkFile)
    }
  }

  fun startPackageInstallerSession(activity: MainActivity, sourceFile: File) {
    Thread({
      val packageInstaller = activity.packageManager.packageInstaller
      var sessionId = -1
      try {
        // Clean up any stale unfinished sessions owned by Nexo
        try {
          for (info in packageInstaller.mySessions) {
            if (!info.isActive) {
              try {
                packageInstaller.abandonSession(info.sessionId)
              } catch (_: Exception) {
              }
            }
          }
        } catch (_: Exception) {
        }

        val totalBytes = sourceFile.length()
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
          setAppPackageName(activity.packageName)
          setSize(totalBytes)
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
          }
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setPackageSource(PackageInstaller.PACKAGE_SOURCE_DOWNLOADED_FILE)
          }
          if (Build.VERSION.SDK_INT >= 34) {
            setRequestUpdateOwnership(true)
          }
        }

        sessionId = packageInstaller.createSession(params)
        packageInstaller.openSession(sessionId).use { session ->
          FileInputStream(sourceFile).use { input ->
            session.openWrite("nexo_update.apk", 0L, totalBytes).use { output ->
              val buffer = ByteArray(65536)
              var read: Int
              while (input.read(buffer).also { read = it } != -1) {
                output.write(buffer, 0, read)
              }
              session.fsync(output)
            }
          }

          // Explicit ComponentName intent satisfies Android 14+ PendingIntent.FLAG_MUTABLE rules
          val callbackIntent = Intent(activity, NexoInstallReceiver::class.java).apply {
            action = ACTION_INSTALL_COMMIT
            putExtra(EXTRA_APK_PATH, sourceFile.absolutePath)
          }
          val flags = PendingIntent.FLAG_UPDATE_CURRENT or
            (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)

          val pendingIntent = PendingIntent.getBroadcast(activity, sessionId, callbackIntent, flags)
          session.commit(pendingIntent.intentSender)
        }
      } catch (e: Exception) {
        if (sessionId != -1) {
          try {
            packageInstaller.abandonSession(sessionId)
          } catch (_: Exception) {
          }
        }
        // Emergency fallback to FileProvider + explicit per-package URI permission grant
        val fallbackOk = launchFallbackViewIntent(activity, sourceFile)
        if (!fallbackOk) {
          emitJsInstallResult(
            "error",
            "No se pudo iniciar la sesión de instalación de Android: ${e.message ?: "error desconocido"}"
          )
        }
      }
    }, "nexo-apk-installer").start()
  }

  private fun launchFallbackViewIntent(activity: MainActivity, sourceFile: File): Boolean {
    return try {
      val authority = "${activity.packageName}.nexo.fileprovider"
      val uri = try {
        FileProvider.getUriForFile(activity, authority, sourceFile)
      } catch (_: IllegalArgumentException) {
        val updatesDir = File(activity.cacheDir, "updates").apply { mkdirs() }
        val safeCopy = File(updatesDir, sourceFile.name)
        if (sourceFile.canonicalPath != safeCopy.canonicalPath) {
          sourceFile.copyTo(safeCopy, overwrite = true)
        }
        FileProvider.getUriForFile(activity, authority, safeCopy)
      }

      // Note: Do NOT add FLAG_ACTIVITY_NEW_TASK when launching from foreground Activity,
      // otherwise Android's InstallStart loses getLaunchedFromUid() and URI grant forwarding.
      val installIntent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        clipData = ClipData.newRawUri("Nexo Update APK", uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }

      val resolved = activity.packageManager.queryIntentActivities(
        installIntent,
        PackageManager.MATCH_DEFAULT_ONLY
      )
      for (info in resolved) {
        val pkg = info.activityInfo?.packageName ?: continue
        try {
          activity.grantUriPermission(pkg, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        } catch (_: Exception) {
        }
      }

      activity.runOnUiThread {
        activity.startActivity(installIntent)
      }
      true
    } catch (_: Exception) {
      false
    }
  }
}

class MainActivity : TauriActivity() {
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    NexoUpdaterState.currentActivity = WeakReference(this)
    NexoUpdaterState.currentWebView = WeakReference(webView)
    webView.addJavascriptInterface(NexoAndroidUpdaterBridge(this), "NexoAndroidUpdater")
  }

  override fun onResume() {
    super.onResume()
    NexoUpdaterState.currentActivity = WeakReference(this)
    NexoUpdaterState.consumePendingApkIfPermitted(this)
  }

  override fun onDestroy() {
    if (NexoUpdaterState.currentActivity?.get() === this) {
      NexoUpdaterState.currentActivity = null
    }
    super.onDestroy()
  }
}

class NexoAndroidUpdaterBridge(private val activity: MainActivity) {
  @JavascriptInterface
  fun installApk(filePath: String): String {
    return try {
      val sourceFile = File(filePath)
      if (!sourceFile.exists() || sourceFile.length() == 0L) {
        return "missing"
      }
      if (!NexoUpdaterState.isValidZipHeader(sourceFile)) {
        try {
          sourceFile.delete()
        } catch (_: Exception) {
        }
        return "error:El archivo APK descargado está incompleto o dañado. Intenta de nuevo."
      }

      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
        !activity.packageManager.canRequestPackageInstalls()
      ) {
        NexoUpdaterState.pendingApkPath = sourceFile.absolutePath
        val permIntent = Intent(
          Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
          Uri.parse("package:${activity.packageName}")
        )
        activity.runOnUiThread {
          try {
            activity.startActivity(permIntent)
          } catch (_: Exception) {
            permIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            try {
              activity.startActivity(permIntent)
            } catch (_: Exception) {
            }
          }
        }
        return "permission_required"
      }

      NexoUpdaterState.pendingApkPath = null
      NexoUpdaterState.startPackageInstallerSession(activity, sourceFile)
      "ok"
    } catch (e: Exception) {
      "error:${e.message ?: "unknown"}"
    }
  }

  @JavascriptInterface
  fun getInstalledPackageInfo(): String {
    return try {
      val pm = activity.packageManager
      val pkgName = activity.packageName
      val pkgInfo: PackageInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        pm.getPackageInfo(
          pkgName,
          PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong())
        )
      } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        @Suppress("DEPRECATION")
        pm.getPackageInfo(pkgName, PackageManager.GET_SIGNING_CERTIFICATES)
      } else {
        @Suppress("DEPRECATION")
        pm.getPackageInfo(pkgName, PackageManager.GET_SIGNATURES)
      }

      val certBytes: ByteArray? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        val signingInfo = pkgInfo.signingInfo
        val sigs = if (signingInfo != null) {
          if (signingInfo.hasMultipleSigners()) signingInfo.apkContentsSigners
          else signingInfo.signingCertificateHistory
        } else null
        sigs?.firstOrNull()?.toByteArray()
      } else {
        @Suppress("DEPRECATION")
        pkgInfo.signatures?.firstOrNull()?.toByteArray()
      }

      val sha1Hex = if (certBytes != null) {
        val digest = MessageDigest.getInstance("SHA-1").digest(certBytes)
        digest.joinToString("") { "%02X".format(it) }
      } else {
        ""
      }

      val verCode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        pkgInfo.longVersionCode
      } else {
        @Suppress("DEPRECATION")
        pkgInfo.versionCode.toLong()
      }

      JSONObject().apply {
        put("packageName", pkgName)
        put("versionName", pkgInfo.versionName ?: "")
        put("versionCode", verCode)
        put("certSha1", sha1Hex)
      }.toString()
    } catch (_: Exception) {
      "{}"
    }
  }
}

class NexoInstallReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
      // Clean up staged update APKs after a successful self-update
      for (base in listOf(context.cacheDir, context.filesDir)) {
        try {
          File(base, "updates").listFiles()?.forEach { it.delete() }
        } catch (_: Exception) {
        }
      }
      return
    }

    if (intent.action != NexoUpdaterState.ACTION_INSTALL_COMMIT) return

    val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
    val rawMessage = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: ""
    val apkPath = intent.getStringExtra(NexoUpdaterState.EXTRA_APK_PATH)

    when (status) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        val confirmIntent: Intent? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
          intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
        } else {
          @Suppress("DEPRECATION")
          intent.getParcelableExtra(Intent.EXTRA_INTENT)
        }
        if (confirmIntent != null) {
          NexoUpdaterState.emitJsInstallResult(
            "pending_user_action",
            "Confirma «Actualizar» en el cuadro de Android para finalizar.",
            status
          )
          val fgActivity = NexoUpdaterState.currentActivity?.get()
          if (fgActivity != null && !fgActivity.isFinishing && !fgActivity.isDestroyed) {
            fgActivity.runOnUiThread {
              try {
                fgActivity.startActivity(confirmIntent)
              } catch (_: Exception) {
                confirmIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                context.startActivity(confirmIntent)
              }
            }
          } else {
            confirmIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            try {
              context.startActivity(confirmIntent)
            } catch (_: Exception) {
            }
          }
        } else {
          NexoUpdaterState.emitJsInstallResult(
            "error",
            "Android no devolvió el diálogo de confirmación de actualización.",
            status
          )
        }
      }

      PackageInstaller.STATUS_SUCCESS -> {
        if (!apkPath.isNullOrEmpty()) {
          try {
            File(apkPath).delete()
          } catch (_: Exception) {
          }
        }
        NexoUpdaterState.emitJsInstallResult(
          "done",
          "Actualización instalada correctamente.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_ABORTED -> {
        NexoUpdaterState.emitJsInstallResult(
          "aborted",
          "Instalación cancelada en el cuadro del sistema.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_CONFLICT -> {
        NexoUpdaterState.emitJsInstallResult(
          "conflict",
          "Conflicto de firma de Android: la versión instalada actualmente tiene una firma anterior distinta. Sincroniza tu bóveda, desinstala Nexo una única vez e instala el nuevo APK.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_BLOCKED -> {
        val extra = if (rawMessage.isNotBlank()) " ($rawMessage)" else ""
        NexoUpdaterState.emitJsInstallResult(
          "blocked",
          "El sistema bloqueó la instalación (revisa Play Protect o el Bloqueador automático de seguridad)$extra.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_STORAGE -> {
        NexoUpdaterState.emitJsInstallResult(
          "error",
          "Espacio de almacenamiento insuficiente en el dispositivo para actualizar Nexo.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> {
        val extra = if (rawMessage.isNotBlank()) " ($rawMessage)" else ""
        NexoUpdaterState.emitJsInstallResult(
          "error",
          "El APK no es compatible con este dispositivo$extra.",
          status
        )
      }

      PackageInstaller.STATUS_FAILURE_INVALID -> {
        if (!apkPath.isNullOrEmpty()) {
          try {
            File(apkPath).delete()
          } catch (_: Exception) {
          }
        }
        val extra = if (rawMessage.isNotBlank()) " ($rawMessage)" else ""
        NexoUpdaterState.emitJsInstallResult(
          "error",
          "Android rechazó el paquete APK como inválido$extra. Vuelve a intentar o usa Descargar APK.",
          status
        )
      }

      else -> {
        val extra = if (rawMessage.isNotBlank()) ": $rawMessage" else ""
        NexoUpdaterState.emitJsInstallResult(
          "error",
          "Android no pudo completar la actualización$extra.",
          status
        )
      }
    }
  }
}
