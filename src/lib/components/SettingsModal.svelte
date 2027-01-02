<script lang="ts">
  import {
    CURRENT_VERSION,
    REPO_RELEASES_URL,
    formatBytes,
    getAndroidPackageDiagnostic,
    getPlatformLabel,
    updateManager,
  } from '../updater.svelte';
  import { api } from '../api';
  import { tagManager } from '../tags.svelte';
  import { themeEngine } from '../theme/store.svelte';
  import type { DriveCloudConfig, VaultEntry } from '../types';
  import Icons from './Icons.svelte';

  export type SettingsTab = 'updates' | 'tags' | 'cloud';

  interface Props {
    unlocked: boolean;
    entries: VaultEntry[];
    initialTab?: SettingsTab;
    onClose: () => void;
    onOpenUrl: (url: string) => void;
    onOpenStudio: () => void;
    onOpenSync?: () => void;
    onEntriesChanged?: () => Promise<void> | void;
    onDriveConfigChanged?: (cfg: DriveCloudConfig) => void;
    onNotify?: (msg: string) => void;
  }

  let {
    unlocked,
    entries,
    initialTab = 'updates',
    onClose,
    onOpenUrl,
    onOpenStudio,
    onOpenSync,
    onEntriesChanged,
    onDriveConfigChanged,
    onNotify,
  }: Props = $props();

  let activeTab = $state<SettingsTab>('updates');
  let notifFeedback = $state('');

  // Tag management state
  let newTagInput = $state('');
  let editingTag = $state<string | null>(null);
  let editingTagValue = $state('');
  let tagBusy = $state(false);
  let tagFeedback = $state('');
  let tagError = $state('');

  // Optional Zero-Knowledge Google Drive (`drive.appdata`) state
  let driveCfg = $state<DriveCloudConfig>({
    enabled: false,
    client_id: '',
    client_secret: '',
    access_token: '',
    refresh_token: '',
    account_email: '',
    auto_upload: false,
  });
  let driveBusy = $state(false);
  let driveFeedback = $state('');
  let driveError = $state('');
  let showDriveGuide = $state(false);

  $effect(() => {
    activeTab = initialTab;
  });

  $effect(() => {
    if (unlocked) {
      api
        .getDriveConfig()
        .then((cfg) => {
          driveCfg = cfg;
        })
        .catch(() => {});
    }
  });

  async function handleSaveDriveConfig(e: SubmitEvent) {
    e.preventDefault();
    driveBusy = true;
    driveError = '';
    driveFeedback = '';
    try {
      await api.saveDriveConfig(driveCfg);
      onDriveConfigChanged?.({ ...driveCfg });
      driveFeedback = driveCfg.enabled
        ? 'Conector Google Drive cifrado guardado dentro de tu bóveda.'
        : 'Conector Google Drive desactivado (modo P2P puro activo).';
      onNotify?.('Configuración de Nube Drive guardada');
    } catch (err) {
      driveError = err instanceof Error ? err.message : String(err);
    } finally {
      driveBusy = false;
    }
  }

  async function handleTestDrive() {
    driveBusy = true;
    driveError = '';
    driveFeedback = '';
    try {
      await api.saveDriveConfig(driveCfg);
      onDriveConfigChanged?.({ ...driveCfg });
      const blobCount = await api.testDriveConnection();
      driveFeedback = `Conexión verificada con appDataFolder (${blobCount} blob(s) cifrados en Drive).`;
      onNotify?.('Conexión con Google Drive verificada');
    } catch (err) {
      driveError = err instanceof Error ? err.message : String(err);
    } finally {
      driveBusy = false;
    }
  }

  let prefs = $derived(updateManager.prefs);
  const androidDiag = getAndroidPackageDiagnostic();
  let status = $derived(updateManager.status);
  let info = $derived(updateManager.updateInfo);
  let errorMsg = $derived(updateManager.errorMessage);
  let lastCheckedLabel = $derived(updateManager.lastCheckedLabel);
  let installing = $derived(updateManager.installing);
  let installStage = $derived(updateManager.installStage);
  let installPercent = $derived(updateManager.installPercent);
  let installDownloaded = $derived(updateManager.installDownloaded);
  let installTotal = $derived(updateManager.installTotal);
  let installMessage = $derived(updateManager.installMessage);
  let installError = $derived(updateManager.installError);
  let liquidGlassEnabled = $derived(themeEngine.config.glass.liquidGlass);
  let platformLabel = getPlatformLabel();

  let managedTags = $derived.by(() => {
    const names = tagManager.getAvailableTags(entries);
    return names.map((name) => {
      const lower = name.toLowerCase();
      const count = entries.filter((e) => e.tags?.some((t) => t.toLowerCase() === lower)).length;
      return { name, count };
    });
  });

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  async function handleToggleSystemNotif() {
    notifFeedback = '';
    const next = !prefs.showSystemNotifications;
    const res = await updateManager.enableSystemNotifications(next);
    if (next && res === 'denied') {
      notifFeedback =
        'El sistema bloqueó las notificaciones nativas. Puedes seguir usando los avisos dentro de la app.';
    } else if (next && res === 'unsupported') {
      notifFeedback =
        'Este WebView no expone notificaciones nativas; se usarán los avisos integrados de Nexo.';
    } else if (next && res === 'granted') {
      onNotify?.('Avisos del sistema activados');
    }
  }

  function formatDate(iso: string): string {
    if (!iso) return '';
    try {
      return new Date(iso).toLocaleDateString('es-ES', {
        day: '2-digit',
        month: 'short',
        year: 'numeric',
      });
    } catch {
      return '';
    }
  }

  function handleAddTag(e: SubmitEvent) {
    e.preventDefault();
    tagError = '';
    tagFeedback = '';
    const res = tagManager.addTag(newTagInput);
    if (!res.ok) {
      tagError = res.error ?? 'No se pudo agregar la etiqueta.';
      return;
    }
    newTagInput = '';
    tagFeedback = `Etiqueta «#${res.name}» añadida a tu lista.`;
    onNotify?.(`Etiqueta #${res.name} creada`);
  }

  function startRename(name: string) {
    editingTag = name;
    editingTagValue = name;
    tagError = '';
    tagFeedback = '';
  }

  async function confirmRename(oldName: string) {
    tagError = '';
    tagFeedback = '';
    tagBusy = true;
    try {
      const res = await tagManager.renameTag(oldName, editingTagValue, entries, unlocked);
      if (!res.ok) {
        tagError = res.error ?? 'No se pudo renombrar.';
        return;
      }
      editingTag = null;
      editingTagValue = '';
      if (res.updatedEntries > 0) {
        await onEntriesChanged?.();
      }
      tagFeedback =
        res.updatedEntries > 0
          ? `Renombrada a «#${res.newName}» y actualizada en ${res.updatedEntries} credencial(es).`
          : `Renombrada a «#${res.newName}».`;
      onNotify?.(`Etiqueta renombrada a #${res.newName}`);
    } catch (err) {
      tagError = String(err);
    } finally {
      tagBusy = false;
    }
  }

  async function handleDeleteTag(name: string) {
    tagError = '';
    tagFeedback = '';
    tagBusy = true;
    try {
      const res = await tagManager.deleteTag(name, entries, unlocked);
      if (res.updatedEntries > 0) {
        await onEntriesChanged?.();
      }
      tagFeedback =
        res.updatedEntries > 0
          ? `Etiqueta «#${name}» eliminada de tu lista y de ${res.updatedEntries} credencial(es).`
          : `Etiqueta «#${name}» eliminada de tu lista.`;
      onNotify?.(`Etiqueta #${name} eliminada`);
    } catch (err) {
      tagError = String(err);
    } finally {
      tagBusy = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="settings-modal-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[550px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-4 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <div class="accent-chip flex h-9 w-9 items-center justify-center rounded-xl">
          <Icons name="settings" size={17} />
        </div>
        <div>
          <h2 id="settings-modal-title" class="nexo-heading text-base font-semibold">
            Configuración
          </h2>
          <p class="text-[11px] text-faint">
            Actualizaciones, etiquetas y preferencias · Nexo v{CURRENT_VERSION}
          </p>
        </div>
      </div>
      <button
        type="button"
        class="rounded-lg p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
        onclick={onClose}
        aria-label="Cerrar configuración"
      >
        <Icons name="x" size={18} />
      </button>
    </div>

    <!-- Settings Tabs -->
    <div class="mb-5 grid grid-cols-3 gap-1.5 rounded-xl border border-subtle bg-subtle p-1">
      <button
        type="button"
        class="flex items-center justify-center gap-1.5 rounded-lg px-2 py-2 text-xs font-semibold transition-all {activeTab === 'updates'
          ? 'nav-item-active'
          : 'nav-item-idle'}"
        onclick={() => (activeTab = 'updates')}
      >
        <Icons name="bell" size={14} />
        <span class="truncate">Updates</span>
      </button>
      <button
        type="button"
        class="flex items-center justify-center gap-1.5 rounded-lg px-2 py-2 text-xs font-semibold transition-all {activeTab === 'tags'
          ? 'nav-item-active'
          : 'nav-item-idle'}"
        onclick={() => (activeTab = 'tags')}
      >
        <Icons name="tag" size={14} />
        <span class="truncate">Etiquetas ({managedTags.length})</span>
      </button>
      <button
        type="button"
        class="flex items-center justify-center gap-1.5 rounded-lg px-2 py-2 text-xs font-semibold transition-all {activeTab === 'cloud'
          ? 'nav-item-active'
          : 'nav-item-idle'}"
        onclick={() => (activeTab = 'cloud')}
      >
        <Icons name="cloud" size={14} />
        <span class="truncate">Nube Drive</span>
      </button>
    </div>

    {#if activeTab === 'updates'}
      <div class="space-y-5">
        <!-- SECCIÓN 1: ACTUALIZACIONES DISPONIBLES -->
        <section class="glass-card space-y-3.5 !p-4">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <div>
              <div class="flex items-center gap-2">
                <h3 class="text-xs font-bold tracking-wider text-theme uppercase">
                  Actualizaciones de Nexo
                </h3>
                {#if status === 'checking'}
                  <span class="accent-chip rounded-full px-2 py-0.5 text-[10px] font-semibold">
                    Comprobando...
                  </span>
                {:else if status === 'available' && info}
                  <span class="accent-chip rounded-full px-2 py-0.5 text-[10px] font-semibold">
                    Nueva v{info.latestVersion}
                  </span>
                {:else if status === 'up-to-date'}
                  <span class="rounded-full border border-emerald-400/35 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">
                    Actualizado
                  </span>
                {:else if status === 'error'}
                  <span class="rounded-full border border-rose-400/35 bg-rose-500/15 px-2 py-0.5 text-[10px] font-semibold text-rose-300">
                    Error de red
                  </span>
                {/if}
              </div>
              <p class="mt-1 text-[11px] text-faint">
                Versión instalada: <strong class="font-mono text-muted">v{CURRENT_VERSION}</strong>
                · {platformLabel}
              </p>
              {#if androidDiag && androidDiag.certSha1}
                <p class="text-[11px] text-faint">
                  Firma APK activa: <span class="font-mono text-muted">{androidDiag.certSha1.slice(0, 8)}…{androidDiag.certSha1.slice(-4)}</span>
                  (build {androidDiag.versionCode})
                </p>
              {/if}
              <p class="text-[11px] text-faint">
                Última comprobación: <span class="text-muted">{lastCheckedLabel}</span>
              </p>
            </div>

            <button
              type="button"
              class="btn-primary !px-3.5 !py-2 text-xs"
              disabled={status === 'checking'}
              onclick={() => updateManager.checkNow({ manual: true })}
            >
              <Icons name="sync" size={13} className={status === 'checking' ? 'animate-spin' : ''} />
              <span>{status === 'checking' ? 'Buscando...' : 'Comprobar ahora'}</span>
            </button>
          </div>

          {#if status === 'error' && errorMsg}
            <div
              role="alert"
              class="flex items-start gap-2 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2.5 text-xs text-rose-300"
            >
              <Icons name="alert" size={14} className="mt-0.5 shrink-0" />
              <span>{errorMsg}</span>
            </div>
          {:else if status === 'up-to-date'}
            <div class="flex items-center gap-2 rounded-xl border border-emerald-400/30 bg-emerald-500/10 px-3 py-2.5 text-xs text-emerald-300">
              <Icons name="check" size={14} />
              <span>Tienes instalada la última versión estable disponible (v{CURRENT_VERSION}).</span>
            </div>
          {:else if info}
            <div class="space-y-3 rounded-xl border border-[rgba(var(--accent-rgb),0.4)] bg-[rgba(var(--accent-rgb),0.08)] p-3.5">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <Icons name="download" size={15} className="text-accent" />
                  <span class="text-xs font-bold text-theme">
                    {info.releaseName}
                  </span>
                  {#if info.isPrerelease}
                    <span class="glass-pill rounded-full px-2 py-0.5 text-[10px] text-accent">
                      Pre-release
                    </span>
                  {/if}
                  {#if info.isSimulated}
                    <span class="glass-pill rounded-full px-2 py-0.5 text-[10px] text-muted">
                      Prueba
                    </span>
                  {/if}
                </div>
                {#if info.publishedAt}
                  <span class="text-[10px] text-faint">{formatDate(info.publishedAt)}</span>
                {/if}
              </div>

              {#if info.notes}
                <p class="whitespace-pre-line text-[11px] leading-relaxed text-muted">
                  {info.notes}
                </p>
              {/if}

              <!-- Real-Time In-App Update Progress Bar -->
              {#if installing || installStage === 'installing' || installStage === 'ready' || installStage === 'done'}
                <div class="space-y-1.5 rounded-xl border border-subtle bg-subtle p-3">
                  <div class="flex items-center justify-between gap-2 text-[11px]">
                    <span class="font-medium text-theme">{installMessage}</span>
                    <span class="font-mono font-bold text-accent">{installPercent}%</span>
                  </div>
                  <div class="h-2 w-full overflow-hidden rounded-full border border-subtle bg-black/25">
                    <div
                      class="h-full rounded-full bg-[var(--accent)] transition-all duration-200"
                      style="width: {installPercent}%;"
                    ></div>
                  </div>
                  {#if installTotal > 0}
                    <div class="flex items-center justify-between text-[10px] font-mono text-faint">
                      <span>{formatBytes(installDownloaded)} / {formatBytes(installTotal)}</span>
                      <span>
                        {installStage === 'installing'
                          ? 'Aplicando...'
                          : installStage === 'done'
                            ? 'Listo'
                            : 'En tiempo real'}
                      </span>
                    </div>
                  {/if}
                </div>
              {/if}

              {#if installError}
                <div class="space-y-2 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2.5 text-[11px] text-rose-300">
                  <div class="flex items-start gap-2">
                    <Icons name="alert" size={13} className="mt-0.5 shrink-0" />
                    <span>{installError}</span>
                  </div>
                  <div class="flex justify-end">
                    <button
                      type="button"
                      class="btn-glass !px-2.5 !py-1 text-[11px]"
                      onclick={() => info && onOpenUrl(info.downloadUrl)}
                    >
                      <span>Descargar paquete directo</span>
                      <Icons name="external" size={11} />
                    </button>
                  </div>
                </div>
              {/if}

              <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
                <span class="font-mono text-[10px] text-faint">
                  {info.assetName}
                  {#if info.assetSizeBytes}
                    · {formatBytes(info.assetSizeBytes)}
                  {/if}
                </span>

                <div class="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    class="btn-glass !px-2.5 !py-1.5 text-[11px]"
                    disabled={installing}
                    onclick={() => info && onOpenUrl(info.releaseUrl)}
                  >
                    <span>Notas</span>
                    <Icons name="external" size={12} />
                  </button>
                  <button
                    type="button"
                    class="btn-primary !px-3 !py-1.5 text-[11px]"
                    disabled={installing}
                    onclick={() => updateManager.installUpdateNow(onOpenUrl)}
                  >
                    <Icons name={installing ? 'sync' : 'download'} size={12} className={installing ? 'animate-spin' : ''} />
                    <span>
                      {installing
                        ? `${installPercent}%`
                        : installStage === 'done'
                          ? 'Probar de nuevo'
                          : 'Actualizar ahora'}
                    </span>
                  </button>
                </div>
              </div>

              {#if !info.isSimulated}
                <div class="flex items-center justify-end border-t border-subtle pt-2">
                  <button
                    type="button"
                    class="text-[11px] text-faint hover:text-theme hover:underline"
                    onclick={() => {
                      const ver = info?.latestVersion;
                      updateManager.skipCurrentUpdate();
                      if (ver) onNotify?.(`Avisos omitidos para v${ver}`);
                    }}
                  >
                    Omitir avisos para v{info.latestVersion}
                  </button>
                </div>
              {/if}
            </div>
          {/if}

          {#if prefs.skippedVersion}
            <div class="flex items-center justify-between gap-2 rounded-xl border border-subtle bg-subtle px-3 py-2 text-[11px]">
              <span class="text-muted">
                Versión omitida actualmente: <strong class="font-mono text-theme">v{prefs.skippedVersion}</strong>
              </span>
              <button
                type="button"
                class="font-semibold text-accent hover:underline"
                onclick={() => {
                  updateManager.clearSkippedVersion();
                  onNotify?.('Avisos de versión restaurados');
                }}
              >
                Restaurar avisos
              </button>
            </div>
          {/if}
        </section>

        <!-- SECCIÓN 2: AVISOS Y COMPROBACIÓN AUTOMÁTICA -->
        <section class="glass-card space-y-2.5 !p-4">
          <div class="flex items-center justify-between gap-2 pb-1">
            <div class="flex items-center gap-2">
              <Icons name="bell" size={14} className="text-accent" />
              <h3 class="text-xs font-bold tracking-wider text-theme uppercase">
                Avisos y comprobación automática
              </h3>
            </div>
            <button
              type="button"
              class="text-[11px] font-semibold text-accent hover:underline"
              onclick={() => updateManager.triggerPreviewAlert()}
              title="Muestra un aviso de ejemplo para comprobar cómo aparecen las alertas"
            >
              Probar aviso
            </button>
          </div>

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.autoCheckOnStart
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => updateManager.updatePrefs({ autoCheckOnStart: !prefs.autoCheckOnStart })}
          >
            <div>
              <div class="text-xs font-medium text-theme">Comprobar al abrir Nexo</div>
              <div class="text-[10px] text-faint">Busca nuevas versiones en GitHub al iniciar la app</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.autoCheckOnStart ? 'ON' : 'OFF'}
            </span>
          </button>

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.periodicCheck
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => updateManager.updatePrefs({ periodicCheck: !prefs.periodicCheck })}
          >
            <div>
              <div class="text-xs font-medium text-theme">Comprobación periódica (cada 6 h)</div>
              <div class="text-[10px] text-faint">Revisa automáticamente si mantienes Nexo abierto</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.periodicCheck ? 'ON' : 'OFF'}
            </span>
          </button>

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.showBannerAlerts
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => updateManager.updatePrefs({ showBannerAlerts: !prefs.showBannerAlerts })}
          >
            <div>
              <div class="text-xs font-medium text-theme">Aviso destacado en pantalla (Banner)</div>
              <div class="text-[10px] text-faint">Muestra la tarjeta de actualización en bóveda y pantalla de acceso</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.showBannerAlerts ? 'ON' : 'OFF'}
            </span>
          </button>

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.showToastAlerts
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => updateManager.updatePrefs({ showToastAlerts: !prefs.showToastAlerts })}
          >
            <div>
              <div class="text-xs font-medium text-theme">Notificación emergente (Toast)</div>
              <div class="text-[10px] text-faint">Muestra un aviso flotante cuando se detecta una actualización</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.showToastAlerts ? 'ON' : 'OFF'}
            </span>
          </button>

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.showSystemNotifications
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={handleToggleSystemNotif}
          >
            <div>
              <div class="text-xs font-medium text-theme">Avisos del sistema operativo</div>
              <div class="text-[10px] text-faint">Envía notificación nativa cuando el entorno lo permite</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.showSystemNotifications ? 'ON' : 'OFF'}
            </span>
          </button>

          {#if notifFeedback}
            <p class="px-1 text-[11px] text-amber-300">{notifFeedback}</p>
          {/if}

          <button
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left transition-all {prefs.includePrereleases
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => updateManager.updatePrefs({ includePrereleases: !prefs.includePrereleases })}
          >
            <div>
              <div class="text-xs font-medium text-theme">Incluir versiones preliminares (Beta)</div>
              <div class="text-[10px] text-faint">Recibe avisos también de pre-releases publicados en GitHub</div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {prefs.includePrereleases ? 'ON' : 'OFF'}
            </span>
          </button>
        </section>
      </div>
    {:else if activeTab === 'tags'}
      <!-- ================================================================ -->
      <!-- TAB 2: GESTIÓN DE ETIQUETAS                                       -->
      <!-- ================================================================ -->
      <div class="space-y-4">
        <section class="glass-card space-y-3 !p-4">
          <div>
            <h3 class="text-xs font-bold tracking-wider text-theme uppercase">
              Crear nueva etiqueta
            </h3>
            <p class="mt-0.5 text-[11px] text-faint">
              Las etiquetas que agregues aquí aparecerán como lista seleccionable al crear o editar credenciales.
            </p>
          </div>

          <form onsubmit={handleAddTag} class="flex gap-2">
            <div class="relative flex-1">
              <span class="pointer-events-none absolute top-1/2 left-3.5 z-10 -translate-y-1/2 text-faint">
                <Icons name="tag" size={14} />
              </span>
              <input
                class="glass-input !py-2 !pl-10 text-xs"
                bind:value={newTagInput}
                placeholder="Ej. Universidad, Bancos, Juegos..."
                maxlength="32"
              />
            </div>
            <button type="submit" class="btn-primary shrink-0 !px-3.5 !py-2 text-xs">
              <Icons name="plus" size={14} />
              <span>Añadir</span>
            </button>
          </form>

          {#if tagError}
            <div class="rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2 text-xs text-rose-300">
              {tagError}
            </div>
          {/if}
          {#if tagFeedback}
            <div class="rounded-xl border border-emerald-400/35 bg-emerald-500/12 px-3 py-2 text-xs text-emerald-300">
              {tagFeedback}
            </div>
          {/if}
        </section>

        <section class="glass-card space-y-2.5 !p-4">
          <div class="flex items-center justify-between gap-2">
            <h3 class="text-xs font-bold tracking-wider text-theme uppercase">
              Tus etiquetas ({managedTags.length})
            </h3>
            <button
              type="button"
              class="text-[11px] font-medium text-faint hover:text-accent hover:underline"
              onclick={() => {
                tagManager.resetDefaults();
                tagFeedback = 'Lista base de etiquetas restaurada.';
              }}
            >
              Restaurar sugeridas
            </button>
          </div>

          {#if managedTags.length === 0}
            <div class="rounded-xl border border-dashed border-subtle bg-subtle px-4 py-6 text-center text-xs text-faint">
              No tienes etiquetas configuradas todavía. Agrega una arriba.
            </div>
          {:else}
            <ul class="space-y-2">
              {#each managedTags as item (item.name)}
                <li class="flex items-center justify-between gap-2 rounded-xl border border-subtle bg-subtle px-3 py-2">
                  {#if editingTag === item.name}
                    <div class="flex min-w-0 flex-1 items-center gap-2">
                      <input
                        class="glass-input !py-1.5 text-xs"
                        bind:value={editingTagValue}
                        maxlength="32"
                        aria-label="Nuevo nombre de etiqueta"
                      />
                      <button
                        type="button"
                        class="btn-primary !px-2.5 !py-1.5 text-xs"
                        disabled={tagBusy}
                        onclick={() => confirmRename(item.name)}
                        aria-label="Guardar nombre"
                      >
                        <Icons name="check" size={13} />
                      </button>
                      <button
                        type="button"
                        class="btn-glass !p-1.5"
                        onclick={() => (editingTag = null)}
                        aria-label="Cancelar"
                      >
                        <Icons name="x" size={13} />
                      </button>
                    </div>
                  {:else}
                    <div class="flex min-w-0 items-center gap-2">
                      <span class="accent-chip flex h-7 w-7 shrink-0 items-center justify-center rounded-lg">
                        <Icons name="tag" size={13} />
                      </span>
                      <div class="min-w-0">
                        <div class="truncate text-xs font-semibold text-theme">#{item.name}</div>
                        <div class="text-[10px] text-faint">
                          {item.count} {item.count === 1 ? 'credencial' : 'credenciales'}
                        </div>
                      </div>
                    </div>

                    <div class="flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        class="btn-glass !p-1.5"
                        disabled={tagBusy}
                        onclick={() => startRename(item.name)}
                        title="Renombrar etiqueta"
                        aria-label="Renombrar etiqueta"
                      >
                        <Icons name="edit" size={13} />
                      </button>
                      <button
                        type="button"
                        class="btn-danger-glass !p-1.5"
                        disabled={tagBusy}
                        onclick={() => handleDeleteTag(item.name)}
                        title="Eliminar etiqueta"
                        aria-label="Eliminar etiqueta"
                      >
                        <Icons name="trash" size={13} />
                      </button>
                    </div>
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      </div>
    {:else}
      <!-- ================================================================ -->
      <!-- TAB 3: NUBE GOOGLE DRIVE CIFRADA (OPCIONAL · ZERO-KNOWLEDGE)     -->
      <!-- ================================================================ -->
      <form onsubmit={handleSaveDriveConfig} class="space-y-4">
        <section class="glass-card space-y-2.5 !p-4">
          <div class="flex items-start gap-2.5">
            <span class="accent-chip flex h-8 w-8 shrink-0 items-center justify-center rounded-xl">
              <Icons name="shield" size={15} />
            </span>
            <div class="space-y-1">
              <h3 class="text-xs font-bold tracking-wider text-theme uppercase">
                Almacén ciego en Google Drive (Opcional)
              </h3>
              <p class="text-[11px] leading-relaxed text-muted">
                Desactivado por defecto. Si lo activas, Nexo cifra cada archivo localmente en bloques (<code class="text-accent">XChaCha20-Poly1305</code>) y sube únicamente blobs opacos <code class="text-accent">&lt;hash&gt;.nxb</code> a la carpeta oculta <code class="text-theme">appDataFolder</code> (scope mínimo <code class="text-theme">drive.appdata</code>). Google nunca ve nombres reales ni contenido.
              </p>
            </div>
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={driveCfg.enabled}
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3.5 py-2.5 text-left transition-all {driveCfg.enabled
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => (driveCfg.enabled = !driveCfg.enabled)}
          >
            <div>
              <div class="text-xs font-semibold text-theme">Activar espejo cifrado en Google Drive</div>
              <div class="text-[10px] text-faint">
                Permite descargar archivos grandes bajo demanda sin tener la PC encendida
              </div>
            </div>
            <span class="shrink-0 text-[10px] font-bold uppercase">
              {driveCfg.enabled ? 'ON' : 'OFF'}
            </span>
          </button>

          {#if driveCfg.enabled}
            <button
              type="button"
              role="switch"
              aria-checked={driveCfg.auto_upload}
              class="flex w-full items-center justify-between gap-3 rounded-xl px-3.5 py-2 text-left transition-all {driveCfg.auto_upload
                ? 'nav-item-active'
                : 'glass-pill text-muted'}"
              onclick={() => (driveCfg.auto_upload = !driveCfg.auto_upload)}
            >
              <div>
                <div class="text-xs font-medium text-theme">Subir nuevos archivos automáticamente</div>
                <div class="text-[10px] text-faint">
                  Sube copia cifrada a appDataFolder al agregar archivos
                </div>
              </div>
              <span class="shrink-0 text-[10px] font-bold uppercase">
                {driveCfg.auto_upload ? 'ON' : 'OFF'}
              </span>
            </button>
          {/if}
        </section>

        <!-- Collapsible Step-by-Step Google Drive Tutorial (closed by default) -->
        <section class="glass-card space-y-3 !p-3.5">
          <button
            type="button"
            class="flex w-full cursor-pointer items-center justify-between gap-2 text-left"
            aria-expanded={showDriveGuide}
            onclick={() => (showDriveGuide = !showDriveGuide)}
          >
            <div class="flex min-w-0 items-center gap-2">
              <span class="accent-chip flex h-7 w-7 shrink-0 items-center justify-center rounded-lg">
                <Icons name="cloud" size={14} />
              </span>
              <div class="min-w-0">
                <div class="truncate text-xs font-bold text-theme">
                  Cómo conectar Google Drive paso a paso
                </div>
                <div class="truncate text-[10px] text-faint">
                  Pulsa para ver el instructivo con permiso mínimo drive.appdata
                </div>
              </div>
            </div>
            <span class="glass-pill shrink-0 rounded-full px-2.5 py-1 text-[10px] font-semibold text-accent">
              {showDriveGuide ? 'Ocultar guía' : 'Ver guía'}
            </span>
          </button>

          {#if showDriveGuide}
            <div class="space-y-3 border-t border-subtle pt-3 text-[11px] leading-relaxed text-muted">
              <div class="space-y-1.5">
                <div class="text-[10px] font-bold tracking-wider text-accent uppercase">
                  Opción A · Prueba rápida (2 min con OAuth Playground)
                </div>
                <ol class="list-decimal space-y-1 pl-4">
                  <li>
                    Abre
                    <button
                      type="button"
                      class="font-semibold text-accent hover:underline"
                      onclick={() => onOpenUrl('https://developers.google.com/oauthplayground/')}
                    >
                      Google OAuth 2.0 Playground
                    </button>.
                  </li>
                  <li>
                    En <em>Step 1</em> busca <strong>Drive API v3</strong> y marca <strong>únicamente</strong>
                    <code class="text-theme">https://www.googleapis.com/auth/drive.appdata</code>.
                  </li>
                  <li>
                    Pulsa <strong>Authorize APIs</strong>, inicia sesión y luego pulsa
                    <strong>Exchange authorization code for tokens</strong>.
                  </li>
                  <li>
                    Copia el <strong>Access token</strong> (<code class="text-theme">ya29...</code>), pégalo abajo y pulsa
                    <strong>Probar conexión</strong>. <em>(Este token de prueba dura ~1 hora).</em>
                  </li>
                </ol>
              </div>

              <div class="space-y-1.5 border-t border-subtle pt-2.5">
                <div class="text-[10px] font-bold tracking-wider text-accent uppercase">
                  Opción B · Conexión permanente (renovación automática)
                </div>
                <ol class="list-decimal space-y-1 pl-4">
                  <li>
                    Abre
                    <button
                      type="button"
                      class="font-semibold text-accent hover:underline"
                      onclick={() =>
                        onOpenUrl('https://console.cloud.google.com/apis/library/drive.googleapis.com')}
                    >
                      Google Cloud Console
                    </button>, crea un proyecto y habilita <strong>Google Drive API</strong>.
                  </li>
                  <li>
                    En <em>Credenciales</em>, crea un <strong>ID de cliente OAuth 2.0</strong> (Web) con URI de redirección
                    <code class="text-theme">https://developers.google.com/oauthplayground</code>.
                  </li>
                  <li>
                    En OAuth Playground abre el engranaje (⚙), marca <em>Use your own OAuth credentials</em>, ingresa tu <strong>Client ID</strong> y <strong>Client Secret</strong> y autoriza solo <code class="text-theme">drive.appdata</code>.
                  </li>
                  <li>
                    Pega abajo el <strong>Refresh Token</strong> (<code class="text-theme">1//0...</code>), <strong>Client ID</strong> y <strong>Client Secret</strong> para que Nexo renueve el acceso automáticamente.
                  </li>
                </ol>
              </div>
            </div>
          {/if}
        </section>

        {#if driveCfg.enabled}
          <section class="glass-card space-y-3 !p-4">
            <div class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Credenciales OAuth (drive.appdata · cifradas en bóveda)
            </div>

            <div>
              <label for="drv-email" class="mb-1 block text-[11px] font-medium text-muted">
                Cuenta Google (referencia)
              </label>
              <input
                id="drv-email"
                class="glass-input !py-2 text-xs"
                bind:value={driveCfg.account_email}
                placeholder="tu.correo@gmail.com"
              />
            </div>

            <div>
              <label for="drv-token" class="mb-1 block text-[11px] font-medium text-muted">
                Access Token OAuth (scope <code class="text-accent">drive.appdata</code>)
              </label>
              <input
                id="drv-token"
                type="password"
                class="glass-input !py-2 font-mono text-xs"
                bind:value={driveCfg.access_token}
                placeholder="ya29.a0..."
              />
            </div>

            <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <div>
                <label for="drv-refresh" class="mb-1 block text-[11px] font-medium text-muted">
                  Refresh Token <span class="text-faint">(permanente)</span>
                </label>
                <input
                  id="drv-refresh"
                  type="password"
                  class="glass-input !py-2 font-mono text-xs"
                  bind:value={driveCfg.refresh_token}
                  placeholder="1//0..."
                />
              </div>
              <div>
                <label for="drv-cid" class="mb-1 block text-[11px] font-medium text-muted">
                  OAuth Client ID <span class="text-faint">(opcional)</span>
                </label>
                <input
                  id="drv-cid"
                  class="glass-input !py-2 font-mono text-xs"
                  bind:value={driveCfg.client_id}
                  placeholder="xxxx.apps.googleusercontent.com"
                />
              </div>
            </div>

            <div>
              <label for="drv-csec" class="mb-1 block text-[11px] font-medium text-muted">
                OAuth Client Secret <span class="text-faint">(opcional · solo para renovación automática)</span>
              </label>
              <input
                id="drv-csec"
                type="password"
                class="glass-input !py-2 font-mono text-xs"
                bind:value={driveCfg.client_secret}
                placeholder="GOCSPX-..."
              />
            </div>
          </section>
        {/if}

        {#if driveError}
          <div class="rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2 text-xs text-rose-300">
            {driveError}
          </div>
        {/if}
        {#if driveFeedback}
          <div class="rounded-xl border border-emerald-400/35 bg-emerald-500/12 px-3 py-2 text-xs text-emerald-300">
            {driveFeedback}
          </div>
        {/if}

        <div class="flex flex-wrap items-center justify-end gap-2">
          {#if driveCfg.enabled}
            <button
              type="button"
              class="btn-glass text-xs"
              disabled={driveBusy}
              onclick={handleTestDrive}
            >
              <Icons name="sync" size={13} className={driveBusy ? 'animate-spin' : ''} />
              <span>Probar conexión</span>
            </button>
          {/if}
          <button type="submit" class="btn-primary text-xs" disabled={driveBusy}>
            <Icons name="save" size={13} />
            <span>Guardar configuración</span>
          </button>
        </div>
      </form>
    {/if}

    <!-- APARIENCIA RÁPIDA: VIDRIO LÍQUIDO UNIVERSAL -->
    <section class="mt-5 space-y-3 border-t border-subtle pt-4">
      <button
        type="button"
        role="switch"
        aria-checked={liquidGlassEnabled}
        class="flex w-full items-center justify-between gap-3 rounded-xl px-3.5 py-2.5 text-left transition-all {liquidGlassEnabled
          ? 'nav-item-active'
          : 'glass-pill text-muted'}"
        onclick={() => {
          const enabled = themeEngine.toggleLiquidGlass();
          onNotify?.(
            enabled
              ? 'Vidrio Líquido activado para todos los temas'
              : 'Vidrio Líquido desactivado (modo sólido)'
          );
        }}
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <Icons name="droplet" size={15} className="text-accent" />
          <div class="min-w-0">
            <div class="text-xs font-semibold text-theme">Vidrio Líquido en todos los temas</div>
            <div class="truncate text-[10px] text-faint">
              Activa o desactiva la interfaz de cristal translúcido en cualquier tema
            </div>
          </div>
        </div>
        <span class="shrink-0 text-[10px] font-bold uppercase">
          {liquidGlassEnabled ? 'ON' : 'OFF'}
        </span>
      </button>

      <!-- ACCESOS RÁPIDOS -->
      <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="btn-glass text-xs"
          onclick={() => {
            onClose();
            onOpenStudio();
          }}
        >
          <Icons name="palette" size={14} className="text-accent" />
          <span>Estudio de temas</span>
        </button>

        {#if unlocked && onOpenSync}
          <button
            type="button"
            class="btn-glass text-xs"
            onclick={() => {
              onClose();
              onOpenSync();
            }}
          >
            <Icons name="sync" size={14} className="text-accent" />
            <span>Sync P2P</span>
          </button>
        {/if}
      </div>

        <button
          type="button"
          class="btn-glass text-xs"
          onclick={() => onOpenUrl(REPO_RELEASES_URL)}
        >
          <span>Ver releases</span>
          <Icons name="external" size={13} />
        </button>
      </div>
    </section>
  </div>
</div>
