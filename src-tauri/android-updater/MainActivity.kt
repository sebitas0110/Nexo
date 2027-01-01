package dev.nexo.vault

import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.content.FileProvider
import java.io.File

class MainActivity : TauriActivity() {
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(NexoAndroidUpdaterBridge(this), "NexoAndroidUpdater")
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

      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
        !activity.packageManager.canRequestPackageInstalls()
      ) {
        val permIntent = Intent(
          Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
          Uri.parse("package:${activity.packageName}")
        ).apply {
          addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        activity.runOnUiThread {
          try {
            activity.startActivity(permIntent)
          } catch (_: Exception) {
          }
        }
        return "permission_required"
      }

      val authority = "${activity.packageName}.nexo.fileprovider"
      val uri = try {
        FileProvider.getUriForFile(activity, authority, sourceFile)
      } catch (_: IllegalArgumentException) {
        // Fallback: copy into activity.cacheDir/updates so FileProvider always resolves it
        val updatesDir = File(activity.cacheDir, "updates").apply { mkdirs() }
        val safeCopy = File(updatesDir, sourceFile.name)
        if (sourceFile.canonicalPath != safeCopy.canonicalPath) {
          sourceFile.copyTo(safeCopy, overwrite = true)
        }
        FileProvider.getUriForFile(activity, authority, safeCopy)
      }

      val installIntent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        clipData = ClipData.newRawUri("Nexo Update APK", uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.runOnUiThread {
        try {
          activity.startActivity(installIntent)
        } catch (_: Exception) {
        }
      }
      "ok"
    } catch (e: Exception) {
      "error:${e.message ?: "unknown"}"
    }
  }
}
