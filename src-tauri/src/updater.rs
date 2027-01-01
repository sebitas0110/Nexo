use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

const ALLOWED_RELEASE_PREFIX: &str = "https://github.com/sebitas0110/Nexo/releases/download/";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub percent: u8,
    pub downloaded: u64,
    pub total: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallUpdateOutcome {
    pub action: String,
    pub file_path: String,
    pub message: String,
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    percent: u8,
    downloaded: u64,
    total: u64,
    message: impl Into<String>,
) {
    let _ = app.emit(
        "update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            percent,
            downloaded,
            total,
            message: message.into(),
        },
    );
}

fn sanitize_version(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .take(32)
        .collect();
    if clean.is_empty() {
        "latest".to_string()
    } else {
        clean
    }
}

fn resolve_updates_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_cache_dir()
        .or_else(|_| app.path().temp_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("updates");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("No se pudo preparar la carpeta de actualización: {e}"))?;
    Ok(dir)
}

#[tauri::command]
pub async fn install_app_update(
    download_url: String,
    version: String,
    app: AppHandle,
) -> Result<InstallUpdateOutcome, String> {
    if !download_url.starts_with(ALLOWED_RELEASE_PREFIX) {
        return Err("URL de actualización no autorizada".into());
    }

    // Build a self-contained rustls ClientConfig backed by ring + Mozilla webpki-roots.
    // This avoids rustls-platform-verifier's uninitialized Android JNI panic/abort on mobile
    // while working identically on Windows and Android.
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let _ = rustls::crypto::ring::default_provider().install_default();

    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let mut tls_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("Error inicializando TLS: {e}"))?
        .with_root_certificates(root_store)
        .with_no_client_auth();
    tls_config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    let safe_ver = sanitize_version(&version);
    let ext = if cfg!(target_os = "android") {
        "apk"
    } else if cfg!(target_os = "windows") {
        "exe"
    } else {
        "bin"
    };

    let updates_dir = resolve_updates_dir(&app)?;
    let target_path = updates_dir.join(format!("Nexo-update-{safe_ver}.{ext}"));
    let part_path = updates_dir.join(format!("Nexo-update-{safe_ver}.{ext}.part"));

    emit_progress(
        &app,
        "downloading",
        0,
        0,
        0,
        format!("Conectando con GitHub para v{safe_ver}..."),
    );

    let client = reqwest::Client::builder()
        .tls_backend_preconfigured(tls_config)
        .user_agent("Nexo-Updater/0.3")
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Error inicializando cliente de descarga: {e}"))?;

    let mut response = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("No se pudo conectar para descargar la actualización: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Error al descargar la actualización (HTTP {})",
            response.status().as_u16()
        ));
    }

    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("No se pudo crear el archivo temporal: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    let mut last_percent: u8 = 0;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Descarga interrumpida: {e}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Error escribiendo la actualización: {e}"))?;
        downloaded = downloaded.saturating_add(chunk.len() as u64);

        let percent = if total > 0 {
            ((downloaded.saturating_mul(100)) / total).min(99) as u8
        } else {
            0
        };

        if percent != last_percent || last_emit.elapsed() >= Duration::from_millis(120) {
            last_percent = percent;
            last_emit = Instant::now();
            emit_progress(
                &app,
                "downloading",
                percent,
                downloaded,
                total,
                format!("Descargando Nexo v{safe_ver}..."),
            );
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Error finalizando la descarga: {e}"))?;
    drop(file);

    if downloaded == 0 {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err("El paquete descargado está vacío".into());
    }

    let _ = tokio::fs::remove_file(&target_path).await;
    tokio::fs::rename(&part_path, &target_path)
        .await
        .map_err(|e| format!("No se pudo finalizar el paquete descargado: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        emit_progress(
            &app,
            "installing",
            100,
            downloaded,
            total.max(downloaded),
            "Instalando actualización y reiniciando Nexo...",
        );

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo detectar la ruta de Nexo: {e}"))?;

        launch_windows_silent_upgrade(&target_path, &current_exe)?;

        let app_for_exit = app.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            app_for_exit.exit(0);
        });

        return Ok(InstallUpdateOutcome {
            action: "restarting".into(),
            file_path: target_path.to_string_lossy().to_string(),
            message: "Instalando actualización en segundo plano y reiniciando Nexo...".into(),
        });
    }

    #[cfg(target_os = "android")]
    {
        emit_progress(
            &app,
            "ready",
            100,
            downloaded,
            total.max(downloaded),
            "Descarga completada. Abriendo actualizador del sistema...",
        );

        return Ok(InstallUpdateOutcome {
            action: "android_install".into(),
            file_path: target_path.to_string_lossy().to_string(),
            message: "Paquete listo para instalar en Android".into(),
        });
    }

    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        emit_progress(
            &app,
            "ready",
            100,
            downloaded,
            total.max(downloaded),
            "Actualización descargada",
        );

        Ok(InstallUpdateOutcome {
            action: "downloaded".into(),
            file_path: target_path.to_string_lossy().to_string(),
            message: "Actualización guardada localmente".into(),
        })
    }
}

#[cfg(target_os = "windows")]
fn launch_windows_silent_upgrade(
    installer_path: &PathBuf,
    current_exe: &PathBuf,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let esc = |p: &PathBuf| p.to_string_lossy().replace('\'', "''");
    let inst = esc(installer_path);
    let exe = esc(current_exe);

    // Wait briefly for Nexo to exit, run NSIS installer silently (/S), relaunch updated Nexo, clean up.
    let ps_script = format!(
        "Start-Sleep -Milliseconds 1200; \
         $p = Start-Process -FilePath '{inst}' -ArgumentList '/S' -Wait -PassThru; \
         Start-Sleep -Milliseconds 500; \
         if (Test-Path '{exe}') {{ Start-Process -FilePath '{exe}' }}; \
         Remove-Item -LiteralPath '{inst}' -Force -ErrorAction SilentlyContinue"
    );

    Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo lanzar el actualizador silencioso: {e}"))?;

    Ok(())
}
