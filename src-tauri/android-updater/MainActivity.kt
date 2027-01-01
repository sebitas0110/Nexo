package dev.nexo.vault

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
      val file = File(filePath)
      if (!file.exists()) {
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
          activity.startActivity(permIntent)
        }
        return "permission_required"
      }

      val uri = FileProvider.getUriForFile(
        activity,
        "${activity.packageName}.nexo.fileprovider",
        file
      )
      val installIntent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.runOnUiThread {
        activity.startActivity(installIntent)
      }
      "ok"
    } catch (e: Exception) {
      "error:${e.message ?: "unknown"}"
    }
  }
}
