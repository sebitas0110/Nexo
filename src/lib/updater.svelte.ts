import { api, isWebPreview, type UpdateProgressPayload } from './api';
import { formatRelativeTime } from './utils';

declare global {
  interface Window {
    NexoAndroidUpdater?: {
      installApk: (filePath: string) => string;
      getInstalledPackageInfo?: () => string;
    };
  }
}

export interface AndroidPackageDiagnostic {
  packageName: string;
  versionName: string;
  versionCode: number;
  certSha1: string;
}

export function getAndroidPackageDiagnostic(): AndroidPackageDiagnostic | null {
  try {
    const raw =
      typeof window !== 'undefined' ? window.NexoAndroidUpdater?.getInstalledPackageInfo?.() : undefined;
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<AndroidPackageDiagnostic>;
    if (!parsed.certSha1 && !parsed.versionCode) return null;
    return {
      packageName: String(parsed.packageName || 'dev.nexo.vault'),
      versionName: String(parsed.versionName || ''),
      versionCode: Number(parsed.versionCode || 0),
      certSha1: String(parsed.certSha1 || ''),
    };
  } catch {
    return null;
  }
}

export const CURRENT_VERSION = '0.3.5';
const REPO_LATEST_API = 'https://api.github.com/repos/sebitas0110/Nexo/releases/latest';
const REPO_ALL_API = 'https://api.github.com/repos/sebitas0110/Nexo/releases?per_page=8';
export const REPO_RELEASES_URL = 'https://github.com/sebitas0110/Nexo/releases';
const PREFS_KEY = 'nexo.update.prefs.v1';
const SIX_HOURS_MS = 6 * 60 * 60 * 1000;

export interface UpdateInfo {
  latestVersion: string;
  releaseName: string;
  publishedAt: string;
  notes: string;
  downloadUrl: string;
  releaseUrl: string;
  assetName: string;
  assetSizeBytes: number | null;
  isPrerelease: boolean;
  isSimulated?: boolean;
}

export interface UpdatePreferences {
  autoCheckOnStart: boolean;
  periodicCheck: boolean;
  showBannerAlerts: boolean;
  showToastAlerts: boolean;
  showSystemNotifications: boolean;
  includePrereleases: boolean;
  skippedVersion: string;
  lastCheckedAt: number | null;
}

export type UpdateStatus = 'idle' | 'checking' | 'available' | 'up-to-date' | 'error';

const DEFAULT_PREFS: UpdatePreferences = {
  autoCheckOnStart: true,
  periodicCheck: true,
  showBannerAlerts: true,
  showToastAlerts: true,
  showSystemNotifications: false,
  includePrereleases: false,
  skippedVersion: '',
  lastCheckedAt: null,
};

interface GitHubAsset {
  name: string;
  browser_download_url: string;
  size?: number;
}

interface GitHubRelease {
  tag_name?: string;
  name?: string;
  body?: string;
  html_url?: string;
  published_at?: string;
  prerelease?: boolean;
  draft?: boolean;
  assets?: GitHubAsset[];
}

function loadPrefs(): UpdatePreferences {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (!raw) return { ...DEFAULT_PREFS };
    const parsed = JSON.parse(raw) as Partial<UpdatePreferences>;
    return { ...DEFAULT_PREFS, ...parsed };
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

function savePrefs(prefs: UpdatePreferences): void {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota issues
  }
}

export function isNewerVersion(latest: string, current: string): boolean {
  const clean = (v: string) => v.replace(/^v/i, '').split('-')[0].split('.').map((n) => Number(n) || 0);
  const a = clean(latest);
  const b = clean(current);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const diff = (a[i] || 0) - (b[i] || 0);
    if (diff > 0) return true;
    if (diff < 0) return false;
  }
  return false;
}

export function formatBytes(bytes: number | null): string {
  if (!bytes || bytes <= 0) return '';
  const mb = bytes / (1024 * 1024);
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}

export function getPlatformLabel(): string {
  if (typeof navigator === 'undefined') return 'Escritorio';
  if (/android/i.test(navigator.userAgent)) return 'Android (APK arm64)';
  if (/win/i.test(navigator.userAgent)) return 'Windows (x64 .exe)';
  if (/mac/i.test(navigator.userAgent)) return 'macOS';
  return 'Linux / Escritorio';
}

function parseRelease(data: GitHubRelease): UpdateInfo | null {
  const latestVersion = String(data.tag_name || '').replace(/^v/i, '');
  if (!latestVersion || !isNewerVersion(latestVersion, CURRENT_VERSION)) {
    return null;
  }

  const isAndroid = typeof navigator !== 'undefined' && /android/i.test(navigator.userAgent);
  const assets = data.assets ?? [];
  const matched = assets.find((a) =>
    isAndroid ? a.name.endsWith('.apk') : a.name.endsWith('-setup.exe') || a.name.endsWith('.exe')
  );

  const rawNotes = String(data.body || '').trim();
  const cleanNotes = rawNotes
    .replace(/^#+\s*/gm, '')
    .replace(/\r\n/g, '\n')
    .slice(0, 420);

  return {
    latestVersion,
    releaseName: String(data.name || `v${latestVersion}`),
    publishedAt: String(data.published_at || ''),
    notes: cleanNotes,
    downloadUrl: matched?.browser_download_url || String(data.html_url || REPO_RELEASES_URL),
    releaseUrl: String(data.html_url || REPO_RELEASES_URL),
    assetName: matched?.name || (isAndroid ? 'Nexo-android-arm64.apk' : 'Nexo-windows-x64-setup.exe'),
    assetSizeBytes: typeof matched?.size === 'number' ? matched.size : null,
    isPrerelease: Boolean(data.prerelease),
  };
}

export async function checkForAppUpdate(includePrereleases = false): Promise<UpdateInfo | null> {
  const url = includePrereleases ? REPO_ALL_API : REPO_LATEST_API;
  const res = await fetch(url, {
    headers: { Accept: 'application/vnd.github+json' },
  });
  if (!res.ok) {
    if (res.status === 403 || res.status === 429) {
      throw new Error('Límite temporal de consultas a GitHub alcanzado. Intenta en unos minutos.');
    }
    throw new Error(`GitHub respondió con estado HTTP ${res.status}`);
  }

  if (includePrereleases) {
    const list = (await res.json()) as GitHubRelease[];
    const candidate = list.find((r) => !r.draft);
    return candidate ? parseRelease(candidate) : null;
  }

  const data = (await res.json()) as GitHubRelease;
  return parseRelease(data);
}

class UpdateManager {
  prefs = $state<UpdatePreferences>(loadPrefs());
  status = $state<UpdateStatus>('idle');
  updateInfo = $state<UpdateInfo | null>(null);
  errorMessage = $state('');
  bannerDismissed = $state(false);

  // Real-time in-app installation progress state
  installing = $state(false);
  installStage = $state<'idle' | 'downloading' | 'installing' | 'ready' | 'done' | 'error'>('idle');
  installPercent = $state(0);
  installDownloaded = $state(0);
  installTotal = $state(0);
  installMessage = $state('');
  installError = $state('');

  private intervalId: ReturnType<typeof setInterval> | null = null;
  private onAlertCallback: ((msg: string) => void) | null = null;

  get hasUpdate(): boolean {
    return this.updateInfo !== null;
  }

  get isSkipped(): boolean {
    return (
      this.updateInfo !== null &&
      !this.updateInfo.isSimulated &&
      this.prefs.skippedVersion === this.updateInfo.latestVersion
    );
  }

  get showBanner(): boolean {
    return (
      this.updateInfo !== null &&
      this.prefs.showBannerAlerts &&
      !this.bannerDismissed &&
      !this.isSkipped
    );
  }

  get hasAttentionDot(): boolean {
    return this.updateInfo !== null && !this.isSkipped;
  }

  get lastCheckedLabel(): string {
    if (!this.prefs.lastCheckedAt) return 'Nunca';
    return formatRelativeTime(Math.floor(this.prefs.lastCheckedAt / 1000));
  }

  init(onAlert?: (msg: string) => void): () => void {
    this.onAlertCallback = onAlert ?? null;
    if (this.prefs.autoCheckOnStart) {
      void this.checkNow({ manual: false });
    }
    this.syncPeriodicTimer();

    let unlistenProgress: (() => void) | undefined;
    api
      .onUpdateProgress((p: UpdateProgressPayload) => {
        this.installStage = p.stage;
        this.installPercent = p.percent;
        this.installDownloaded = p.downloaded;
        this.installTotal = p.total;
        this.installMessage = p.message;
      })
      .then((fn) => {
        unlistenProgress = fn;
      })
      .catch(() => {});

    const handleAndroidResult = (ev: Event) => {
      const detail = (ev as CustomEvent<{ status?: string; message?: string }>).detail;
      if (!detail) return;
      const st = String(detail.status || '');
      const msg = String(detail.message || '');
      if (st === 'staging' || st === 'pending_user_action') {
        this.installError = '';
        this.installStage = 'ready';
        this.installPercent = 100;
        this.installMessage = msg || 'Confirma «Actualizar» en el cuadro de Android.';
      } else if (st === 'done') {
        this.installError = '';
        this.installStage = 'done';
        this.installPercent = 100;
        this.installing = false;
        this.installMessage = msg || 'Actualización instalada.';
        this.onAlertCallback?.('Actualización completada');
      } else if (st === 'aborted') {
        this.installing = false;
        this.installStage = 'ready';
        this.installMessage = msg || 'Instalación cancelada.';
      } else if (st === 'conflict' || st === 'blocked' || st === 'error') {
        this.installing = false;
        this.installStage = 'error';
        this.installError = msg || 'Android no pudo instalar el paquete APK.';
        this.onAlertCallback?.('Android reportó un problema al instalar el APK');
      }
    };

    if (typeof window !== 'undefined') {
      window.addEventListener('nexo-android-install-result', handleAndroidResult);
    }

    return () => {
      if (this.intervalId !== null) {
        clearInterval(this.intervalId);
        this.intervalId = null;
      }
      if (typeof window !== 'undefined') {
        window.removeEventListener('nexo-android-install-result', handleAndroidResult);
      }
      unlistenProgress?.();
      this.onAlertCallback = null;
    };
  }

  private syncPeriodicTimer(): void {
    if (this.intervalId !== null) {
      clearInterval(this.intervalId);
      this.intervalId = null;
    }
    if (this.prefs.periodicCheck) {
      this.intervalId = setInterval(() => {
        void this.checkNow({ manual: false });
      }, SIX_HOURS_MS);
    }
  }

  updatePrefs(patch: Partial<UpdatePreferences>): void {
    this.prefs = { ...this.prefs, ...patch };
    savePrefs(this.prefs);
    this.syncPeriodicTimer();
  }

  async enableSystemNotifications(enabled: boolean): Promise<'granted' | 'denied' | 'unsupported'> {
    if (!enabled) {
      this.updatePrefs({ showSystemNotifications: false });
      return 'granted';
    }
    if (typeof window === 'undefined' || !('Notification' in window)) {
      this.updatePrefs({ showSystemNotifications: false });
      return 'unsupported';
    }
    if (Notification.permission === 'granted') {
      this.updatePrefs({ showSystemNotifications: true });
      return 'granted';
    }
    if (Notification.permission === 'denied') {
      this.updatePrefs({ showSystemNotifications: false });
      return 'denied';
    }
    const perm = await Notification.requestPermission();
    if (perm === 'granted') {
      this.updatePrefs({ showSystemNotifications: true });
      return 'granted';
    }
    this.updatePrefs({ showSystemNotifications: false });
    return 'denied';
  }

  private dispatchAlerts(info: UpdateInfo, forceToast: boolean): void {
    const skipped = !info.isSimulated && this.prefs.skippedVersion === info.latestVersion;
    if (skipped && !forceToast) return;

    if (this.prefs.showToastAlerts || forceToast) {
      this.onAlertCallback?.(`Nueva versión de Nexo v${info.latestVersion} disponible`);
    }

    if (
      this.prefs.showSystemNotifications &&
      typeof window !== 'undefined' &&
      'Notification' in window &&
      Notification.permission === 'granted'
    ) {
      try {
        new Notification(`Actualización disponible: Nexo v${info.latestVersion}`, {
          body: info.isSimulated
            ? 'Este es un aviso de prueba desde Configuración.'
            : `Nueva versión lista para descargar (${info.assetName}).`,
        });
      } catch {
        // Ignore platform Notification constructor restrictions
      }
    }
  }

  async checkNow(options: { manual?: boolean } = {}): Promise<UpdateStatus> {
    const manual = Boolean(options.manual);
    if (this.status === 'checking') return this.status;

    this.status = 'checking';
    this.errorMessage = '';

    try {
      const info = await checkForAppUpdate(this.prefs.includePrereleases);
      this.updatePrefs({ lastCheckedAt: Date.now() });

      if (info) {
        this.updateInfo = info;
        this.status = 'available';
        this.bannerDismissed = false;
        this.dispatchAlerts(info, manual);
      } else {
        this.updateInfo = null;
        this.status = 'up-to-date';
        if (manual) {
          this.onAlertCallback?.(`Nexo v${CURRENT_VERSION} ya está actualizado`);
        }
      }
      return this.status;
    } catch (err) {
      this.status = 'error';
      const raw = err instanceof Error ? err.message : String(err);
      this.errorMessage =
        /failed to fetch|network/i.test(raw)
          ? 'No se pudo conectar con GitHub. Verifica tu conexión a internet.'
          : raw;
      if (manual) {
        this.onAlertCallback?.('Error al comprobar actualizaciones');
      }
      return 'error';
    }
  }

  async installUpdateNow(fallbackOpenUrl?: (url: string) => void): Promise<void> {
    const info = this.updateInfo;
    if (!info || this.installing) return;

    this.installing = true;
    this.installError = '';
    this.installStage = 'downloading';
    this.installPercent = 0;
    this.installDownloaded = 0;
    this.installTotal = info.assetSizeBytes ?? 0;
    this.installMessage = `Preparando actualización v${info.latestVersion}...`;

    try {
      // Simulated alert in native app also runs visual preview safely
      if (info.isSimulated && !isWebPreview) {
        const total = info.assetSizeBytes ?? 4_500_000;
        for (const pct of [15, 38, 64, 88, 100]) {
          await new Promise((r) => setTimeout(r, 240));
          this.installPercent = pct;
          this.installDownloaded = Math.round((total * pct) / 100);
          this.installTotal = total;
          this.installMessage = `Descargando Nexo v${info.latestVersion}...`;
        }
        this.installStage = 'done';
        this.installMessage = `Prueba completada: en un release real Nexo se actualiza y reinicia automáticamente.`;
        this.onAlertCallback?.('Prueba de actualización en tiempo real completada');
        return;
      }

      const outcome = await api.installAppUpdate(
        info.downloadUrl,
        info.latestVersion,
        info.assetSizeBytes
      );

      if (outcome.action === 'restarting') {
        this.installStage = 'installing';
        this.installPercent = 100;
        this.installMessage = outcome.message;
        return;
      }

      if (outcome.action === 'android_install') {
        const bridge = typeof window !== 'undefined' ? window.NexoAndroidUpdater : undefined;
        if (bridge) {
          const res = bridge.installApk(outcome.file_path);
          if (res === 'ok') {
            this.installStage = 'ready';
            this.installPercent = 100;
            this.installMessage =
              'Preparando sesión del instalador de Android. Confirma «Actualizar» cuando aparezca.';
            this.onAlertCallback?.('Abriendo instalador de Android...');
            return;
          }
          if (res === 'permission_required') {
            this.installStage = 'ready';
            this.installPercent = 100;
            this.installMessage =
              'Activa «Permitir desde esta fuente» y regresa a Nexo (la instalación continuará sola).';
            this.onAlertCallback?.('Activa el permiso para instalar actualizaciones');
            return;
          }
          if (res && res.startsWith('error:')) {
            this.installStage = 'error';
            this.installError = res.slice(6);
            return;
          }
          if (res === 'missing') {
            this.installStage = 'error';
            this.installError = 'No se encontró el APK descargado en caché. Toca Actualizar de nuevo.';
            return;
          }
        }
        // Safe fallback if Android bridge unavailable
        this.installStage = 'ready';
        this.installMessage = 'Abriendo descarga directa del APK en el navegador...';
        fallbackOpenUrl?.(info.downloadUrl);
        return;
      }

      if (outcome.action === 'simulated') {
        this.installStage = 'done';
        this.onAlertCallback?.('Actualización simulada en tiempo real completada');
        return;
      }

      this.installStage = 'ready';
      this.installMessage = outcome.message;
      fallbackOpenUrl?.(info.downloadUrl);
    } catch (err) {
      this.installStage = 'error';
      this.installError = err instanceof Error ? err.message : String(err);
      this.onAlertCallback?.('Error al descargar la actualización');
    } finally {
      if (this.installStage !== 'installing') {
        this.installing = false;
      }
    }
  }

  dismissBanner(): void {
    if (this.installing) return;
    this.bannerDismissed = true;
    this.installStage = 'idle';
    this.installError = '';
    if (this.updateInfo?.isSimulated) {
      this.updateInfo = null;
      this.status = 'idle';
    }
  }

  skipCurrentUpdate(): void {
    if (!this.updateInfo || this.installing) return;
    if (this.updateInfo.isSimulated) {
      this.updateInfo = null;
      this.status = 'idle';
      this.installStage = 'idle';
      return;
    }
    this.updatePrefs({ skippedVersion: this.updateInfo.latestVersion });
    this.bannerDismissed = true;
  }

  clearSkippedVersion(): void {
    this.updatePrefs({ skippedVersion: '' });
    this.bannerDismissed = false;
  }

  triggerPreviewAlert(): void {
    const isAndroid = typeof navigator !== 'undefined' && /android/i.test(navigator.userAgent);
    const preview: UpdateInfo = {
      latestVersion: '0.3.2',
      releaseName: 'Nexo v0.3.2 (Vista previa)',
      publishedAt: new Date().toISOString(),
      notes:
        'Pulsa «Actualizar ahora» para ver la descarga en tiempo real con barra de progreso directamente dentro de Nexo.',
      downloadUrl: REPO_RELEASES_URL,
      releaseUrl: REPO_RELEASES_URL,
      assetName: isAndroid ? 'Nexo-android-arm64.apk' : 'Nexo-windows-x64-setup.exe',
      assetSizeBytes: isAndroid ? 17_900_000 : 4_500_000,
      isPrerelease: false,
      isSimulated: true,
    };
    this.updateInfo = preview;
    this.status = 'available';
    this.bannerDismissed = false;
    this.installStage = 'idle';
    this.installPercent = 0;
    this.installError = '';
    this.dispatchAlerts(preview, true);
  }
}

export const updateManager = new UpdateManager();
