<script lang="ts">
  import {
    CURRENT_VERSION,
    REPO_RELEASES_URL,
    formatBytes,
    getPlatformLabel,
    updateManager,
  } from '../updater.svelte';
  import Icons from './Icons.svelte';

  interface Props {
    unlocked: boolean;
    onClose: () => void;
    onOpenUrl: (url: string) => void;
    onOpenStudio: () => void;
    onOpenSync?: () => void;
    onNotify?: (msg: string) => void;
  }

  let { unlocked, onClose, onOpenUrl, onOpenStudio, onOpenSync, onNotify }: Props = $props();

  let notifFeedback = $state('');

  let prefs = $derived(updateManager.prefs);
  let status = $derived(updateManager.status);
  let info = $derived(updateManager.updateInfo);
  let errorMsg = $derived(updateManager.errorMessage);
  let lastCheckedLabel = $derived(updateManager.lastCheckedLabel);
  let platformLabel = getPlatformLabel();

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
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[540px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-5 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <div class="accent-chip flex h-9 w-9 items-center justify-center rounded-xl">
          <Icons name="settings" size={17} />
        </div>
        <div>
          <h2 id="settings-modal-title" class="nexo-heading text-base font-semibold">
            Configuración
          </h2>
          <p class="text-[11px] text-faint">
            Actualizaciones, avisos y preferencias de Nexo v{CURRENT_VERSION}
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

    <div class="space-y-5">
      <!-- ================================================================ -->
      <!-- SECCIÓN 1: ACTUALIZACIONES DISPONIBLES                            -->
      <!-- ================================================================ -->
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
                  onclick={() => info && onOpenUrl(info.releaseUrl)}
                >
                  <span>Notas</span>
                  <Icons name="external" size={12} />
                </button>
                <button
                  type="button"
                  class="btn-primary !px-3 !py-1.5 text-[11px]"
                  onclick={() => info && onOpenUrl(info.downloadUrl)}
                >
                  <Icons name="download" size={12} />
                  <span>Descargar</span>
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

      <!-- ================================================================ -->
      <!-- SECCIÓN 2: AVISOS Y COMPROBACIÓN AUTOMÁTICA                       -->
      <!-- ================================================================ -->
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

      <!-- ================================================================ -->
      <!-- SECCIÓN 3: ACCESOS RÁPIDOS                                        -->
      <!-- ================================================================ -->
      <section class="flex flex-wrap items-center justify-between gap-2 pt-1">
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
      </section>
    </div>
  </div>
</div>
