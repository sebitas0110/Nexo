<script lang="ts">
  import { onMount } from 'svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api, isWebPreview } from './lib/api';
  import { CURRENT_VERSION, formatBytes, updateManager } from './lib/updater.svelte';
  import type { VaultEntry, VaultFile } from './lib/types';
  import { formatDomain, getAvatarStyle, getInitials } from './lib/utils';
  import { themeEngine } from './lib/theme/store.svelte';
  import UnlockScreen from './lib/components/UnlockScreen.svelte';
  import EntryModal from './lib/components/EntryModal.svelte';
  import EntryPreviewModal from './lib/components/EntryPreviewModal.svelte';
  import FileModal from './lib/components/FileModal.svelte';
  import FilePreviewModal from './lib/components/FilePreviewModal.svelte';
  import SyncModal from './lib/components/SyncModal.svelte';
  import ThemeStudio from './lib/components/ThemeStudio.svelte';
  import SettingsModal, { type SettingsTab } from './lib/components/SettingsModal.svelte';
  import NexoLogo from './lib/components/NexoLogo.svelte';
  import Icons from './lib/components/Icons.svelte';

  let loading = $state(true);
  let initialized = $state(false);
  let unlocked = $state(false);
  let entries = $state<VaultEntry[]>([]);
  let files = $state<VaultFile[]>([]);
  let driveEnabled = $state(false);
  let peerCount = $state(0);
  let search = $state('');
  let filterMode = $state<'all' | 'favorites' | 'files' | string>('all');
  let toast = $state('');
  let copiedKey = $state('');

  let editingEntry = $state<VaultEntry | null>(null);
  let previewingEntryId = $state<string | null>(null);
  let deletingEntry = $state<VaultEntry | null>(null);
  let showEntryModal = $state(false);

  let editingFile = $state<VaultFile | null>(null);
  let initialFileLinkedEntryIds = $state<string[]>([]);
  let previewingFileId = $state<string | null>(null);
  let deletingFile = $state<VaultFile | null>(null);
  let showFileModal = $state(false);

  let showSyncModal = $state(false);
  let showThemeStudio = $state(false);
  let showSettingsModal = $state(false);
  let showMobileNav = $state(false);
  let settingsInitialTab = $state<SettingsTab>('updates');

  let previewingEntry = $derived(
    previewingEntryId ? entries.find((e) => e.id === previewingEntryId) ?? null : null
  );
  let previewingFile = $derived(
    previewingFileId ? files.find((f) => f.id === previewingFileId) ?? null : null
  );

  let searchInputEl = $state<HTMLInputElement | null>(null);

  let layoutCfg = $derived(themeEngine.config.layout);
  let updateInfo = $derived(updateManager.updateInfo);
  let showUpdateBanner = $derived(updateManager.showBanner);
  let hasUpdateDot = $derived(updateManager.hasAttentionDot);
  let updateInstalling = $derived(updateManager.installing);
  let updateStage = $derived(updateManager.installStage);
  let updatePercent = $derived(updateManager.installPercent);
  let updateDownloaded = $derived(updateManager.installDownloaded);
  let updateTotal = $derived(updateManager.installTotal);
  let updateMessage = $derived(updateManager.installMessage);
  let updateError = $derived(updateManager.installError);

  let favoriteCount = $derived(entries.filter((e) => e.favorite).length);

  let allTags = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const entry of entries) {
      for (const tag of entry.tags ?? []) {
        const clean = tag.trim();
        if (clean) counts.set(clean, (counts.get(clean) ?? 0) + 1);
      }
    }
    return Array.from(counts.entries()).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  });

  let filteredEntries = $derived.by(() => {
    let base = entries;
    if (filterMode === 'favorites') {
      base = base.filter((e) => e.favorite);
    } else if (filterMode !== 'all') {
      base = base.filter((e) => e.tags?.includes(filterMode));
    }

    const q = search.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (e) =>
        e.title.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q) ||
        e.url.toLowerCase().includes(q) ||
        e.tags?.some((t) => t.toLowerCase().includes(q))
    );
  });

  let displayEntries = $derived.by(() =>
    filteredEntries.map((entry) => {
      const domain = formatDomain(entry.url);
      return {
        entry,
        domain,
        avatarStyle: getAvatarStyle(entry.title + domain),
      };
    })
  );

  let activeSectionTitle = $derived.by(() => {
    if (filterMode === 'all') return 'Todas las credenciales';
    if (filterMode === 'favorites') return 'Favoritas';
    if (filterMode === 'files') return 'Archivos cifrados';
    return `#${filterMode}`;
  });

  let filteredFiles = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return files;
    return files.filter((f) => {
      const linkedTitles = entries
        .filter((e) => f.linked_entry_ids?.includes(e.id))
        .map((e) => e.title.toLowerCase());
      return (
        f.name.toLowerCase().includes(q) ||
        f.notes.toLowerCase().includes(q) ||
        f.tags?.some((t) => t.toLowerCase().includes(q)) ||
        linkedTitles.some((t) => t.includes(q))
      );
    });
  });

  function getLinkedFilesForEntry(entryId: string): VaultFile[] {
    return files.filter((f) => f.linked_entry_ids?.includes(entryId));
  }

  function getLinkedEntriesForFile(file: VaultFile): VaultEntry[] {
    return entries.filter((e) => file.linked_entry_ids?.includes(e.id));
  }

  let entriesGridClass = $derived.by(() => {
    switch (layoutCfg.entriesLayout) {
      case 'grid-2':
        return 'entries-container grid grid-cols-1 sm:grid-cols-2';
      case 'grid-3':
        return 'entries-container grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3';
      case 'compact':
      case 'list':
      default:
        return 'entries-container entries-list-mode flex flex-col';
    }
  });

  let isGridView = $derived(
    layoutCfg.entriesLayout === 'grid-2' || layoutCfg.entriesLayout === 'grid-3'
  );

  function openSettings(tab: SettingsTab = 'updates') {
    settingsInitialTab = tab;
    showSettingsModal = true;
  }

  async function refreshEntriesAndFilter() {
    const [nextEntries, nextFiles] = await Promise.all([api.listEntries(), api.listFiles()]);
    entries = nextEntries;
    files = nextFiles;
    if (filterMode !== 'all' && filterMode !== 'favorites' && filterMode !== 'files') {
      const stillExists = entries.some((e) => e.tags?.includes(filterMode));
      if (!stillExists) filterMode = 'all';
    }
  }

  function showToast(msg: string) {
    toast = msg;
    setTimeout(() => {
      if (toast === msg) toast = '';
    }, 2200);
  }

  async function refreshState() {
    const st = await api.getVaultState();
    initialized = st.initialized;
    unlocked = st.unlocked;
    peerCount = st.summary?.peer_count ?? 0;
    if (unlocked) {
      const [nextEntries, nextFiles, driveCfg] = await Promise.all([
        api.listEntries(),
        api.listFiles(),
        api.getDriveConfig().catch(() => null),
      ]);
      entries = nextEntries;
      files = nextFiles;
      driveEnabled = Boolean(driveCfg?.enabled);
    } else {
      entries = [];
      files = [];
      driveEnabled = false;
    }
    loading = false;
  }

  function handleGlobalKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && unlocked) {
      e.preventDefault();
      searchInputEl?.focus();
    } else if ((e.ctrlKey || e.metaKey) && e.key === ',' && unlocked) {
      e.preventDefault();
      showThemeStudio = !showThemeStudio;
    } else if (e.key === 'Escape' && deletingEntry) {
      deletingEntry = null;
    } else if (e.key === 'Escape' && deletingFile) {
      deletingFile = null;
    } else if (e.key === 'Escape' && showMobileNav) {
      showMobileNav = false;
    }
  }

  onMount(() => {
    refreshState();
    const stopUpdater = updateManager.init((msg) => showToast(msg));
    let unlisten: (() => void) | undefined;
    api
      .onVaultSynced(() => {
        if (unlocked) {
          Promise.all([api.listEntries(), api.listFiles(), api.getVaultState()]).then(
            ([list, fileList, st]) => {
              entries = list;
              files = fileList;
              peerCount = st.summary?.peer_count ?? peerCount;
              showToast('Bóveda sincronizada por P2P');
            }
          );
        }
      })
      .then((fn) => (unlisten = fn));

    return () => {
      stopUpdater();
      unlisten?.();
    };
  });

  async function copyText(text: string, label: string, keyId: string) {
    await navigator.clipboard.writeText(text);
    copiedKey = keyId;
    showToast(`${label} copiada al portapapeles`);
    setTimeout(() => {
      if (copiedKey === keyId) copiedKey = '';
    }, 1500);
  }

  async function openExternalUrl(url: string) {
    try {
      await openUrl(url);
    } catch {
      try {
        window.open(url, '_blank', 'noopener,noreferrer');
      } catch {
        await navigator.clipboard.writeText(url);
        showToast('Enlace copiado al portapapeles');
      }
    }
  }

  async function toggleFavorite(entry: VaultEntry) {
    try {
      await api.updateEntry({
        id: entry.id,
        title: entry.title,
        url: entry.url,
        username: entry.username,
        password: entry.password,
        notes: entry.notes,
        tags: entry.tags ?? [],
        favorite: !entry.favorite,
      });
      entries = await api.listEntries();
    } catch (err) {
      showToast(`Error: ${String(err)}`);
    }
  }

  async function confirmDelete() {
    if (!deletingEntry) return;
    const target = deletingEntry;
    deletingEntry = null;
    await api.deleteEntry(target.id);
    await refreshEntriesAndFilter();
    showToast(`"${target.title}" eliminada (archivos vinculados conservados)`);
  }

  async function confirmDeleteFile() {
    if (!deletingFile) return;
    const target = deletingFile;
    deletingFile = null;
    await api.deleteFile(target.id);
    files = await api.listFiles();
    showToast(`Archivo «${target.name}» eliminado`);
  }

  async function handleLock() {
    await api.lockVault();
    unlocked = false;
    entries = [];
    files = [];
    search = '';
    filterMode = 'all';
    showThemeStudio = false;
    showSettingsModal = false;
    showMobileNav = false;
    showEntryModal = false;
    showFileModal = false;
    showSyncModal = false;
    previewingEntryId = null;
    previewingFileId = null;
    deletingEntry = null;
    deletingFile = null;
  }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

{#if loading}
  <div class="nexo-canvas flex h-full flex-col items-center justify-center gap-4">
    <div class="nexo-backdrop-layer" aria-hidden="true"></div>
    <NexoLogo size={56} glow={true} className="animate-pulse" />
    <p class="text-xs font-medium tracking-wide text-muted">Iniciando núcleo Nexo...</p>
  </div>
{:else if !unlocked}
  <UnlockScreen
    {initialized}
    onUnlocked={refreshState}
    onOpenUrl={openExternalUrl}
  />
{:else}
  <div
    class="nexo-canvas flex min-h-full {layoutCfg.sidebarPosition === 'right'
      ? 'md:flex-row-reverse'
      : ''}"
  >
    <!-- Ambient Optical Layers -->
    <div class="nexo-wallpaper-layer" aria-hidden="true"></div>
    <div class="nexo-wallpaper-scrim" aria-hidden="true"></div>
    <div class="nexo-backdrop-layer" aria-hidden="true"></div>
    <div class="nexo-grain-layer" aria-hidden="true"></div>

    <!-- Desktop Frosted Liquid-Glass Sidebar -->
    {#if layoutCfg.sidebarPosition !== 'hidden'}
      <aside
        class="glass-sidebar sticky top-0 z-20 hidden h-screen shrink-0 flex-col justify-between gap-4 p-4 md:flex {layoutCfg.sidebarPosition === 'right'
          ? 'border-l'
          : 'border-r'}"
        style="width: var(--sidebar-width);"
      >
        <div class="min-h-0 flex-1 space-y-5 overflow-y-auto pr-0.5">
          <div class="panel-title-chip px-1">
            <span>[ BÓVEDA ]</span>
          </div>

          <!-- Brand Header -->
          <div class="flex items-center justify-between px-1">
            <div class="flex items-center gap-2.5">
              <NexoLogo size={38} glow={true} />
              <div>
                <div class="flex items-center gap-1.5">
                  <span class="nexo-heading text-base font-bold">Nexo</span>
                  <span class="glass-pill rounded-md px-1.5 py-0.5 font-mono text-[10px] text-faint">
                    v{CURRENT_VERSION}
                  </span>
                </div>
                <div class="flex items-center gap-1.5 text-[11px] text-emerald-400">
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]"></span>
                  <span>Cifrada E2E</span>
                </div>
              </div>
            </div>
          </div>

          <!-- Vault Navigation -->
          <nav class="space-y-1" aria-label="Filtros de bóveda">
            <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-faint uppercase">
              Bóveda local
            </p>
            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === 'all'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => (filterMode = 'all')}
            >
              <span class="flex items-center gap-2.5">
                <Icons
                  name="layers"
                  size={15}
                  className={filterMode === 'all' ? 'text-accent' : 'text-faint'}
                />
                <span>Todas</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {entries.length}
              </span>
            </button>

            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === 'favorites'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => (filterMode = 'favorites')}
            >
              <span class="flex items-center gap-2.5">
                <Icons
                  name="star"
                  size={15}
                  className={filterMode === 'favorites' ? 'text-accent' : 'text-faint'}
                />
                <span>Favoritas</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {favoriteCount}
              </span>
            </button>

            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === 'files'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => (filterMode = 'files')}
            >
              <span class="flex items-center gap-2.5">
                <Icons
                  name="folder"
                  size={15}
                  className={filterMode === 'files' ? 'text-accent' : 'text-faint'}
                />
                <span>Archivos</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {files.length}
              </span>
            </button>
          </nav>

          <!-- Dynamic Tags -->
          {#if allTags.length > 0}
            <div class="space-y-1">
              <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-faint uppercase">
                Etiquetas
              </p>
              <div class="space-y-1">
                {#each allTags as [tag, count]}
                  <button
                    type="button"
                    class="flex w-full items-center justify-between rounded-xl px-3 py-1.5 text-xs font-medium transition-all {filterMode === tag
                      ? 'nav-item-active'
                      : 'nav-item-idle'}"
                    onclick={() => (filterMode = tag)}
                  >
                    <span class="flex min-w-0 items-center gap-2 truncate">
                      <Icons name="tag" size={13} className={filterMode === tag ? 'text-accent' : ''} />
                      <span class="truncate">{tag}</span>
                    </span>
                    <span class="text-[11px] tabular-nums text-faint">{count}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </div>

        <!-- Bottom Sync, Personalization & Security Controls -->
        <div class="space-y-2 border-t border-subtle pt-3.5">
          <button
            type="button"
            class="btn-glass flex w-full items-center justify-between !px-3 !py-2.5 text-xs"
            onclick={() => (showSyncModal = true)}
            title="Sincronizar o vincular dispositivos por código QR"
          >
            <span class="flex items-center gap-2 font-medium text-theme">
              <Icons name="sync" size={14} className="text-accent" />
              <span>Sincronizar</span>
            </span>
            <span class="accent-chip rounded-full px-2 py-0.5 text-[10px] font-semibold tabular-nums">
              {peerCount > 0 ? `${peerCount} disp.` : 'QR'}
            </span>
          </button>

          <div class="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              class="btn-glass !px-2 !py-2 text-xs"
              onclick={() => (showThemeStudio = true)}
              title="Abrir Estudio de Personalización (Ctrl+,)"
            >
              <Icons name="palette" size={14} className="text-accent" />
              <span>Temas</span>
            </button>

            <button
              type="button"
              class="btn-glass relative !px-2 !py-2 text-xs"
              onclick={() => openSettings('updates')}
              title="Configuración y actualizaciones"
            >
              <Icons name="settings" size={14} className="text-accent" />
              <span>Ajustes</span>
              {#if hasUpdateDot}
                <span
                  class="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-[var(--accent)]"
                  title="Actualización disponible"
                ></span>
              {/if}
            </button>
          </div>

          <button
            type="button"
            class="btn-glass w-full !py-2 text-xs text-muted hover:!border-rose-400/35 hover:!bg-rose-500/12 hover:!text-rose-300"
            onclick={handleLock}
            title="Bloquear bóveda y limpiar la clave maestra de la RAM (zeroize)"
          >
            <Icons name="lock" size={14} />
            <span>Bloquear bóveda</span>
          </button>
        </div>
      </aside>
    {/if}

    <!-- Main Glass Content Stage -->
    <div class="relative z-10 flex min-w-0 flex-1 flex-col">
      <!-- Sticky Compact Topbar (Mobile uses lateral collapsible drawer so content fills the screen) -->
      <header class="glass-topbar safe-top-header sticky top-0 z-30 px-3.5 pb-2.5 sm:px-6 md:pb-3">
        <div class="mx-auto" style="max-width: var(--container-max);">
          <div class="flex items-center justify-between gap-2 sm:gap-3">
            <!-- Mobile / Hidden-Sidebar Hamburger Button -->
            <button
              type="button"
              class="btn-glass relative flex h-10 w-10 shrink-0 items-center justify-center !p-0 {layoutCfg.sidebarPosition === 'hidden'
                ? 'flex'
                : 'md:hidden'}"
              onclick={() => (showMobileNav = true)}
              title="Abrir menú lateral"
              aria-label="Abrir menú lateral"
            >
              <Icons name="menu" size={18} />
              {#if hasUpdateDot}
                <span
                  class="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-[var(--accent)]"
                  title="Actualización disponible"
                ></span>
              {/if}
            </button>

            <!-- Search Capsule -->
            <div class="relative min-w-0 flex-1 md:max-w-lg">
              <span class="pointer-events-none absolute top-1/2 left-4 z-10 -translate-y-1/2 text-muted opacity-80">
                <Icons name="search" size={15} />
              </span>
              <input
                bind:this={searchInputEl}
                class="glass-input glass-search-bar !py-2 !pl-10 !pr-10 text-sm md:!py-2.5 md:!pl-11 md:!pr-18"
                type="search"
                bind:value={search}
                placeholder="Buscar en Nexo..."
                aria-label="Buscar credenciales"
              />
              {#if search}
                <button
                  type="button"
                  class="absolute top-1/2 right-3 z-10 -translate-y-1/2 rounded-full p-1 text-faint hover:bg-subtle hover:text-theme"
                  onclick={() => (search = '')}
                  aria-label="Limpiar búsqueda"
                >
                  <Icons name="x" size={14} />
                </button>
              {:else}
                <kbd class="glass-pill pointer-events-none absolute top-1/2 right-3.5 z-10 hidden -translate-y-1/2 rounded-full px-2 py-0.5 font-mono text-[10px] text-faint md:inline-block">
                  Ctrl K
                </kbd>
              {/if}
            </div>

            <!-- Primary CTA -->
            <div class="flex shrink-0 items-center gap-2">
              {#if filterMode === 'files'}
                <button
                  type="button"
                  class="btn-primary !px-3.5 !py-2 text-xs sm:!px-4 sm:text-sm md:!px-3.5 md:text-[13px]"
                  onclick={() => {
                    editingFile = null;
                    initialFileLinkedEntryIds = [];
                    showFileModal = true;
                  }}
                >
                  <Icons name="upload" size={15} />
                  <span class="hidden sm:inline">Subir archivo</span>
                  <span class="sm:hidden">Subir</span>
                </button>
              {:else}
                <button
                  type="button"
                  class="btn-primary !px-3.5 !py-2 text-xs sm:!px-4 sm:text-sm md:!px-3.5 md:text-[13px]"
                  onclick={() => {
                    editingEntry = null;
                    showEntryModal = true;
                  }}
                >
                  <Icons name="plus" size={15} />
                  <span>Nueva</span>
                </button>
              {/if}
            </div>
          </div>
        </div>
      </header>

      <!-- Scrollable Main Area -->
      <main
        class="safe-bottom mx-auto w-full flex-1 space-y-4 px-4 pt-5 sm:px-6"
        style="max-width: var(--container-max);"
      >
        <div class="panel-title-chip px-0.5">
          <span>[ CREDENCIALES · {filteredEntries.length} ]</span>
        </div>

        <!-- Web Preview Demo Banner -->
        {#if isWebPreview}
          <div class="glass-pill flex flex-wrap items-center justify-between gap-2 rounded-xl px-3.5 py-2 text-[11px] text-muted">
            <div class="flex items-center gap-2">
              <span class="h-2 w-2 rounded-full bg-[var(--accent)] shadow-[0_0_8px_var(--accent)]"></span>
              <span>
                <strong class="text-theme">Vista previa web (datos demo)</strong> · Prueba temas, Liquid Glass y Configuración antes de confirmar el release.
              </span>
            </div>
            <button
              type="button"
              class="font-semibold text-accent hover:underline"
              onclick={() => (showThemeStudio = true)}
            >
              Abrir Estudio de Temas
            </button>
          </div>
        {/if}

        <!-- Update Banner with Real-Time In-App Progress -->
        {#if showUpdateBanner && updateInfo}
          <div
            class="glass-panel space-y-2.5 px-4 py-3"
            style="border-color: rgba(var(--accent-rgb), 0.45);"
          >
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="flex min-w-0 items-center gap-2.5 text-xs sm:text-sm">
                <span class="accent-chip flex h-8 w-8 shrink-0 items-center justify-center rounded-xl">
                  <Icons name={updateInstalling ? 'sync' : 'bell'} size={15} className={updateInstalling ? 'animate-spin' : ''} />
                </span>
                <div class="min-w-0">
                  <div class="flex flex-wrap items-center gap-1.5 text-muted">
                    <span>
                      Nueva versión <strong class="text-theme">v{updateInfo.latestVersion}</strong> disponible
                    </span>
                    {#if updateInfo.assetSizeBytes}
                      <span class="font-mono text-[10px] text-faint">
                        ({formatBytes(updateInfo.assetSizeBytes)})
                      </span>
                    {/if}
                    {#if updateInfo.isSimulated}
                      <span class="glass-pill rounded-full px-1.5 py-0.2 text-[10px] text-accent">
                        Prueba
                      </span>
                    {/if}
                  </div>
                  <p class="truncate text-[11px] text-faint">
                    {updateInstalling || updateStage === 'done' || updateStage === 'ready'
                      ? updateMessage
                      : `${updateInfo.assetName} · Actualización directa dentro de Nexo`}
                  </p>
                </div>
              </div>
              <div class="flex items-center gap-1.5">
                <button
                  type="button"
                  class="btn-glass !px-2.5 !py-1.5 text-xs"
                  onclick={() => openSettings('updates')}
                >
                  Detalles
                </button>
                <button
                  type="button"
                  class="btn-primary !px-3 !py-1.5 text-xs"
                  disabled={updateInstalling}
                  onclick={() => updateManager.installUpdateNow(openExternalUrl)}
                >
                  <Icons name={updateInstalling ? 'sync' : 'download'} size={13} className={updateInstalling ? 'animate-spin' : ''} />
                  <span>{updateInstalling ? `${updatePercent}%` : 'Actualizar ahora'}</span>
                </button>
                {#if !updateInstalling}
                  <button
                    type="button"
                    class="rounded-lg p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
                    onclick={() => updateManager.dismissBanner()}
                    title="Ocultar aviso"
                    aria-label="Ocultar aviso"
                  >
                    <Icons name="x" size={14} />
                  </button>
                {/if}
              </div>
            </div>

            {#if updateInstalling || updateStage === 'installing' || updateStage === 'ready' || updateStage === 'done'}
              <div class="space-y-1">
                <div class="h-1.5 w-full overflow-hidden rounded-full border border-subtle bg-black/25">
                  <div
                    class="h-full rounded-full bg-[var(--accent)] transition-all duration-200"
                    style="width: {updatePercent}%;"
                  ></div>
                </div>
                {#if updateTotal > 0}
                  <div class="flex items-center justify-between font-mono text-[10px] text-faint">
                    <span>{formatBytes(updateDownloaded)} / {formatBytes(updateTotal)}</span>
                    <span class="text-accent font-semibold">{updatePercent}%</span>
                  </div>
                {/if}
              </div>
            {/if}

            {#if updateError}
              <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2 text-[11px] text-rose-300">
                <span class="min-w-0 flex-1">{updateError}</span>
                <button
                  type="button"
                  class="btn-glass !px-2.5 !py-1 text-[11px]"
                  onclick={() => updateInfo && openExternalUrl(updateInfo.downloadUrl)}
                >
                  <span>Descargar directo</span>
                  <Icons name="external" size={11} />
                </button>
              </div>
            {/if}
          </div>
        {/if}

        <!-- Section Header -->
        <div class="flex flex-wrap items-center justify-between gap-2 px-0.5">
          <div>
            <h1 class="nexo-heading text-base font-semibold sm:text-lg">
              {activeSectionTitle}
            </h1>
            <p class="text-xs text-faint">
              {#if filterMode === 'files'}
                {filteredFiles.length}
                {filteredFiles.length === 1 ? 'archivo cifrado' : 'archivos cifrados'}
                · Blobs independientes de nexo.db
              {:else}
                {filteredEntries.length}
                {filteredEntries.length === 1 ? 'credencial' : 'credenciales'}
              {/if}
              {#if search.trim()}
                para «{search.trim()}»
              {/if}
            </p>
          </div>

          {#if filterMode === 'files'}
            <button
              type="button"
              class="btn-glass !px-3 !py-1.5 text-xs"
              onclick={() => openSettings('cloud')}
              title="Configurar espejo cifrado opcional en Google Drive (appDataFolder)"
            >
              <Icons name="cloud" size={14} className="text-accent" />
              <span>{driveEnabled ? 'Drive cifrado: ON' : 'Nube Drive: OFF (Solo P2P)'}</span>
            </button>
          {:else}
            <!-- Quick View Switcher -->
            <div class="glass-pill hidden items-center gap-0.5 rounded-xl p-0.5 sm:inline-flex">
              <button
                type="button"
                class="rounded-lg p-1.5 transition-all {layoutCfg.entriesLayout === 'list' || layoutCfg.entriesLayout === 'compact'
                  ? 'nav-item-active'
                  : 'text-faint hover:text-theme'}"
                onclick={() => themeEngine.updateLayout({ entriesLayout: 'list' })}
                title="Vista de lista"
                aria-label="Vista de lista"
              >
                <Icons name="list" size={14} />
              </button>
              <button
                type="button"
                class="rounded-lg p-1.5 transition-all {isGridView
                  ? 'nav-item-active'
                  : 'text-faint hover:text-theme'}"
                onclick={() => themeEngine.updateLayout({ entriesLayout: 'grid-2' })}
                title="Vista de cuadrícula"
                aria-label="Vista de cuadrícula"
              >
                <Icons name="grid" size={14} />
              </button>
            </div>
          {/if}
        </div>

        <!-- ENCRYPTED FILES LIBRARY VIEW -->
        {#if filterMode === 'files'}
          {#if filteredFiles.length === 0}
            <div class="glass-panel flex flex-col items-center justify-center px-6 py-14 text-center">
              <div class="accent-chip mb-4 flex h-14 w-14 items-center justify-center rounded-2xl">
                <Icons name={files.length === 0 ? 'folder' : 'search'} size={26} />
              </div>
              <h2 class="nexo-heading text-base font-semibold">
                {files.length === 0 ? 'Tu cofre de archivos cifrados está listo' : 'Sin archivos coincidentes'}
              </h2>
              <p class="mt-1.5 max-w-md text-xs leading-relaxed text-muted">
                {files.length === 0
                  ? 'Sube imágenes, PDFs, ZIPs o llaves .pem cifrados localmente por bloques (XChaCha20). Puedes vincular cada archivo a 0, 1 o varias contraseñas sin duplicarlo.'
                  : 'Prueba con otro nombre, etiqueta o nombre de credencial vinculada.'}
              </p>
              <button
                type="button"
                class="btn-primary mt-5 text-xs"
                onclick={() => {
                  editingFile = null;
                  initialFileLinkedEntryIds = [];
                  showFileModal = true;
                }}
              >
                <Icons name="upload" size={15} />
                <span>Subir primer archivo cifrado</span>
              </button>
            </div>
          {:else}
            <div class="entries-container grid grid-cols-1 sm:grid-cols-2">
              {#each filteredFiles as file (file.id)}
                {@const linkedList = getLinkedEntriesForFile(file)}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                <article
                  class="glass-card group flex cursor-pointer flex-col justify-between gap-3"
                  onclick={() => (previewingFileId = file.id)}
                >
                  <div class="flex items-start justify-between gap-3">
                    <div class="flex min-w-0 items-center gap-3">
                      <div class="accent-chip flex h-11 w-11 shrink-0 items-center justify-center rounded-xl">
                        <Icons name={file.mime_type.startsWith('image/') ? 'image' : 'file'} size={20} />
                      </div>
                      <div class="min-w-0">
                        <div class="flex items-center gap-1.5">
                          <h3 class="truncate text-sm font-semibold text-theme">{file.name}</h3>
                          {#if file.favorite}
                            <Icons name="star-filled" size={12} className="text-accent" />
                          {/if}
                        </div>
                        <div class="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px]">
                          <span class="font-mono text-muted">
                            {formatBytes(file.size_bytes) || `${file.size_bytes} B`}
                          </span>
                          <span class="text-faint">·</span>
                          <span class={file.has_local_blob ? 'text-emerald-400' : 'text-amber-300'}>
                            {file.has_local_blob ? 'Local cifrado' : 'Bajo demanda'}
                          </span>
                          {#if file.drive_synced}
                            <span class="accent-chip inline-flex items-center gap-0.5 rounded-full px-1.5 py-0.2 font-semibold">
                              <Icons name="cloud" size={9} />
                              <span>Drive</span>
                            </span>
                          {/if}
                        </div>
                      </div>
                    </div>

                    <div class="flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        class="btn-glass !p-1.5"
                        onclick={(e) => {
                          e.stopPropagation();
                          editingFile = file;
                          initialFileLinkedEntryIds = [];
                          showFileModal = true;
                        }}
                        title="Editar archivo y vínculos"
                        aria-label="Editar archivo"
                      >
                        <Icons name="edit" size={13} />
                      </button>
                      <button
                        type="button"
                        class="btn-danger-glass !p-1.5"
                        onclick={(e) => {
                          e.stopPropagation();
                          deletingFile = file;
                        }}
                        title="Eliminar archivo"
                        aria-label="Eliminar archivo"
                      >
                        <Icons name="trash" size={13} />
                      </button>
                    </div>
                  </div>

                  {#if file.notes}
                    <p class="line-clamp-2 text-xs text-muted">{file.notes}</p>
                  {/if}

                  <!-- Linked Credentials Chips (N:M) -->
                  <div class="flex flex-wrap items-center gap-1.5 border-t border-subtle pt-2.5">
                    {#if linkedList.length === 0}
                      <span class="text-[10px] text-faint">Archivo independiente · Sin claves vinculadas</span>
                    {:else}
                      {#each linkedList as linkedEntry (linkedEntry.id)}
                        <button
                          type="button"
                          class="glass-pill inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium text-theme hover:border-[var(--accent)]"
                          onclick={(e) => {
                            e.stopPropagation();
                            previewingEntryId = linkedEntry.id;
                          }}
                          title="Abrir credencial vinculada"
                        >
                          <Icons name="key" size={10} className="text-accent" />
                          <span class="max-w-[120px] truncate">{linkedEntry.title}</span>
                        </button>
                      {/each}
                    {/if}
                  </div>
                </article>
              {/each}
            </div>
          {/if}
        {:else if filteredEntries.length === 0}
          <div class="glass-panel flex flex-col items-center justify-center px-6 py-14 text-center">
            <div class="accent-chip mb-4 flex h-14 w-14 items-center justify-center rounded-2xl">
              <Icons name={entries.length === 0 ? 'shield' : 'search'} size={26} />
            </div>
            <h2 class="nexo-heading text-base font-semibold">
              {entries.length === 0 ? 'Tu bóveda cifrada está lista' : 'Sin coincidencias'}
            </h2>
            <p class="mt-1.5 max-w-sm text-xs leading-relaxed text-muted">
              {entries.length === 0
                ? 'Agrega tu primera contraseña. Todo se cifra localmente con XChaCha20-Poly1305 y se fusiona sin conflictos entre tus dispositivos.'
                : 'Prueba con otro término de búsqueda o cambia el filtro seleccionado.'}
            </p>
            {#if entries.length === 0}
              <button
                type="button"
                class="btn-primary mt-5 text-xs"
                onclick={() => {
                  editingEntry = null;
                  showEntryModal = true;
                }}
              >
                <Icons name="plus" size={15} />
                <span>Agregar primera credencial</span>
              </button>
            {:else}
              <button
                type="button"
                class="btn-glass mt-5 text-xs"
                onclick={() => {
                  search = '';
                  filterMode = 'all';
                }}
              >
                Mostrar todas las entradas
              </button>
            {/if}
          </div>
        {:else}
          <div class={entriesGridClass}>
            {#each displayEntries as { entry, domain, avatarStyle } (entry.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <article
                class="glass-card group flex cursor-pointer flex-col justify-between gap-3 {isGridView
                  ? ''
                  : 'sm:flex-row sm:items-center'}"
                onclick={() => (previewingEntryId = entry.id)}
              >
                <!-- Left Info -->
                <div class="flex min-w-0 flex-1 items-center gap-3.5">
                  {#if layoutCfg.showAvatars}
                    <div
                      class="relative flex shrink-0 items-center justify-center border text-sm font-bold tracking-tight"
                      style="width: var(--avatar-size); height: var(--avatar-size); border-radius: var(--avatar-radius); {avatarStyle}"
                    >
                      {getInitials(entry.title)}
                      {#if entry.favorite}
                        <span
                          class="accent-chip absolute -top-1 -right-1 flex h-4 w-4 items-center justify-center rounded-full"
                          style="background: var(--popup);"
                          title="Favorita"
                        >
                          <Icons name="star-filled" size={9} />
                        </span>
                      {/if}
                    </div>
                  {/if}

                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-center gap-2">
                      <h3 class="truncate text-sm font-semibold text-theme">
                        {entry.title}
                      </h3>
                      {#if domain && layoutCfg.showDomains}
                        <span class="accent-chip inline-flex max-w-[190px] items-center gap-1 truncate rounded-full px-2 py-0.5 text-[10px] font-medium">
                          <Icons name="globe" size={10} />
                          <span class="truncate">{domain}</span>
                        </span>
                      {/if}
                    </div>

                    <div class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
                      <span class="truncate">{entry.username || 'Sin usuario registrado'}</span>
                      {#if layoutCfg.showTags && entry.tags && entry.tags.length > 0}
                        <div class="flex flex-wrap items-center gap-1">
                          {#each entry.tags.slice(0, 3) as tag}
                            <span class="glass-pill rounded-md px-1.5 py-0.2 text-[10px] text-faint">
                              #{tag}
                            </span>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </div>
                </div>

                <!-- Right Actions (stopPropagation keeps instant 1-tap copy/paste) -->
                <div class="flex flex-wrap items-center justify-end gap-1.5 sm:shrink-0">
                  <button
                    type="button"
                    class="rounded-lg p-2 transition-colors hover:bg-subtle {entry.favorite
                      ? 'text-accent'
                      : 'text-faint hover:text-accent'}"
                    onclick={(e) => {
                      e.stopPropagation();
                      toggleFavorite(entry);
                    }}
                    title={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
                    aria-label={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
                  >
                    <Icons name={entry.favorite ? 'star-filled' : 'star'} size={15} />
                  </button>

                  {#if entry.username}
                    <button
                      type="button"
                      class="btn-glass !px-2.5 !py-1.5 text-xs {copiedKey === `${entry.id}-user`
                        ? '!border-emerald-400/50 !bg-emerald-500/18 !text-emerald-300'
                        : ''}"
                      onclick={(e) => {
                        e.stopPropagation();
                        copyText(entry.username, 'Usuario', `${entry.id}-user`);
                      }}
                      title="Copiar usuario"
                    >
                      <Icons name={copiedKey === `${entry.id}-user` ? 'check' : 'user'} size={13} />
                      {#if layoutCfg.entriesLayout !== 'compact'}
                        <span>{copiedKey === `${entry.id}-user` ? 'Copiado' : 'Usuario'}</span>
                      {/if}
                    </button>
                  {/if}

                  <button
                    type="button"
                    class="btn-primary !px-3 !py-1.5 text-xs {copiedKey === `${entry.id}-pass`
                      ? '!border-emerald-300 !bg-emerald-400/90 !text-slate-950'
                      : ''}"
                    onclick={(e) => {
                      e.stopPropagation();
                      copyText(entry.password, 'Contraseña', `${entry.id}-pass`);
                    }}
                    title="Copiar contraseña"
                  >
                    <Icons name={copiedKey === `${entry.id}-pass` ? 'check' : 'copy'} size={13} />
                    <span>{copiedKey === `${entry.id}-pass` ? 'Copiada' : 'Clave'}</span>
                  </button>

                  <button
                    type="button"
                    class="btn-glass !p-2"
                    onclick={(e) => {
                      e.stopPropagation();
                      editingEntry = entry;
                      showEntryModal = true;
                    }}
                    title="Editar credencial"
                    aria-label="Editar credencial"
                  >
                    <Icons name="edit" size={14} />
                  </button>

                  <button
                    type="button"
                    class="btn-danger-glass !p-2"
                    onclick={(e) => {
                      e.stopPropagation();
                      deletingEntry = entry;
                    }}
                    title="Eliminar credencial"
                    aria-label="Eliminar credencial"
                  >
                    <Icons name="trash" size={14} />
                  </button>
                </div>
              </article>
            {/each}
          </div>
        {/if}
      </main>
    </div>

  </div>

  <!-- Mobile / Hidden-Sidebar Collapsible Lateral Drawer -->
  {#if showMobileNav}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="glass-backdrop fixed inset-0 z-50 flex justify-start"
      role="dialog"
      aria-modal="true"
      aria-label="Menú lateral de Nexo"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) showMobileNav = false;
      }}
    >
      <aside
        class="glass-studio-drawer animate-drawer-left-in flex h-full w-[82vw] max-w-[300px] flex-col justify-between gap-4 border-r border-l-0 p-4 rounded-r-[var(--panel-radius)]"
      >
        <div class="safe-top-header min-h-0 flex-1 space-y-5 overflow-y-auto pr-0.5">
          <!-- Brand Header + Close -->
          <div class="flex items-center justify-between gap-2 px-1">
            <div class="flex items-center gap-2.5">
              <NexoLogo size={36} glow={true} />
              <div>
                <div class="flex items-center gap-1.5">
                  <span class="nexo-heading text-base font-bold">Nexo</span>
                  <span class="glass-pill rounded-md px-1.5 py-0.5 font-mono text-[10px] text-faint">
                    v{CURRENT_VERSION}
                  </span>
                </div>
                <div class="flex items-center gap-1.5 text-[11px] text-emerald-400">
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-400"></span>
                  <span>Cifrada E2E</span>
                </div>
              </div>
            </div>
            <button
              type="button"
              class="btn-glass !p-1.5"
              onclick={() => (showMobileNav = false)}
              aria-label="Cerrar menú lateral"
            >
              <Icons name="x" size={16} />
            </button>
          </div>

          <!-- Vault Navigation -->
          <nav class="space-y-1" aria-label="Navegación de bóveda móvil">
            <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-faint uppercase">
              Bóveda local
            </p>
            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-xs font-medium transition-all {filterMode === 'all'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => {
                filterMode = 'all';
                showMobileNav = false;
              }}
            >
              <span class="flex items-center gap-2.5">
                <Icons name="layers" size={15} className={filterMode === 'all' ? 'text-accent' : 'text-faint'} />
                <span>Todas</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {entries.length}
              </span>
            </button>

            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-xs font-medium transition-all {filterMode === 'favorites'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => {
                filterMode = 'favorites';
                showMobileNav = false;
              }}
            >
              <span class="flex items-center gap-2.5">
                <Icons name="star" size={15} className={filterMode === 'favorites' ? 'text-accent' : 'text-faint'} />
                <span>Favoritas</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {favoriteCount}
              </span>
            </button>

            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-xs font-medium transition-all {filterMode === 'files'
                ? 'nav-item-active'
                : 'nav-item-idle'}"
              onclick={() => {
                filterMode = 'files';
                showMobileNav = false;
              }}
            >
              <span class="flex items-center gap-2.5">
                <Icons name="folder" size={15} className={filterMode === 'files' ? 'text-accent' : 'text-faint'} />
                <span>Archivos</span>
              </span>
              <span class="glass-pill rounded-full px-2 py-0.5 text-[11px] tabular-nums text-muted">
                {files.length}
              </span>
            </button>
          </nav>

          <!-- Dynamic Tags -->
          {#if allTags.length > 0}
            <div class="space-y-1">
              <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-faint uppercase">
                Etiquetas
              </p>
              <div class="space-y-1">
                {#each allTags as [tag, count]}
                  <button
                    type="button"
                    class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === tag
                      ? 'nav-item-active'
                      : 'nav-item-idle'}"
                    onclick={() => {
                      filterMode = tag;
                      showMobileNav = false;
                    }}
                  >
                    <span class="flex min-w-0 items-center gap-2 truncate">
                      <Icons name="tag" size={13} className={filterMode === tag ? 'text-accent' : ''} />
                      <span class="truncate">{tag}</span>
                    </span>
                    <span class="text-[11px] tabular-nums text-faint">{count}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </div>

        <!-- Drawer Bottom Controls -->
        <div class="safe-bottom space-y-2 border-t border-subtle pt-3.5">
          <button
            type="button"
            class="btn-glass flex w-full items-center justify-between !px-3 !py-2.5 text-xs"
            onclick={() => {
              showMobileNav = false;
              showSyncModal = true;
            }}
          >
            <span class="flex items-center gap-2 font-medium text-theme">
              <Icons name="sync" size={14} className="text-accent" />
              <span>Sincronizar</span>
            </span>
            <span class="accent-chip rounded-full px-2 py-0.5 text-[10px] font-semibold tabular-nums">
              {peerCount > 0 ? `${peerCount} disp.` : 'QR'}
            </span>
          </button>

          <div class="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              class="btn-glass !px-2 !py-2 text-xs"
              onclick={() => {
                showMobileNav = false;
                showThemeStudio = true;
              }}
            >
              <Icons name="palette" size={14} className="text-accent" />
              <span>Temas</span>
            </button>

            <button
              type="button"
              class="btn-glass relative !px-2 !py-2 text-xs"
              onclick={() => {
                showMobileNav = false;
                openSettings('updates');
              }}
            >
              <Icons name="settings" size={14} className="text-accent" />
              <span>Ajustes</span>
              {#if hasUpdateDot}
                <span class="absolute top-1.5 right-1.5 h-2 w-2 rounded-full bg-[var(--accent)]"></span>
              {/if}
            </button>
          </div>

          <button
            type="button"
            class="btn-glass w-full !py-2 text-xs text-muted hover:!border-rose-400/35 hover:!bg-rose-500/12 hover:!text-rose-300"
            onclick={handleLock}
          >
            <Icons name="lock" size={14} />
            <span>Bloquear bóveda</span>
          </button>
        </div>
      </aside>
    </div>
  {/if}

  <!-- Credential Preview Modal (on card tap) -->
  {#if previewingEntry}
    <EntryPreviewModal
      entry={previewingEntry}
      linkedFiles={getLinkedFilesForEntry(previewingEntry.id)}
      {copiedKey}
      onClose={() => (previewingEntryId = null)}
      onEdit={(target) => {
        editingEntry = target;
        showEntryModal = true;
      }}
      onDelete={(target) => {
        deletingEntry = target;
      }}
      onToggleFavorite={toggleFavorite}
      onOpenUrl={openExternalUrl}
      onCopy={copyText}
      onOpenFile={(targetFile) => {
        previewingFileId = targetFile.id;
      }}
      onAttachFile={(targetEntry) => {
        editingFile = null;
        initialFileLinkedEntryIds = [targetEntry.id];
        showFileModal = true;
      }}
    />
  {/if}

  <!-- Create / Edit Entry Modal -->
  {#if showEntryModal}
    <EntryModal
      entry={editingEntry}
      allEntries={entries}
      allFiles={files}
      onClose={() => (showEntryModal = false)}
      onSaved={async () => {
        showEntryModal = false;
        await refreshEntriesAndFilter();
        showToast('Credencial cifrada y guardada');
      }}
      onManageTags={() => {
        showEntryModal = false;
        openSettings('tags');
      }}
    />
  {/if}

  <!-- Encrypted File Upload / Edit Modal -->
  {#if showFileModal}
    <FileModal
      file={editingFile}
      {entries}
      initialLinkedEntryIds={initialFileLinkedEntryIds}
      {driveEnabled}
      onClose={() => {
        showFileModal = false;
        editingFile = null;
        initialFileLinkedEntryIds = [];
      }}
      onSaved={async (saved) => {
        files = await api.listFiles();
        showToast(`Archivo «${saved.name}» cifrado y guardado`);
      }}
      onOpenDriveSettings={() => openSettings('cloud')}
    />
  {/if}

  <!-- Encrypted File Safe In-Memory Preview Modal -->
  {#if previewingFile}
    <FilePreviewModal
      file={previewingFile}
      {entries}
      {driveEnabled}
      onClose={() => (previewingFileId = null)}
      onEdit={(target) => {
        editingFile = target;
        initialFileLinkedEntryIds = [];
        showFileModal = true;
      }}
      onDelete={(target) => {
        deletingFile = target;
      }}
      onOpenEntry={(targetEntry) => {
        previewingEntryId = targetEntry.id;
      }}
      onFileUpdated={async () => {
        files = await api.listFiles();
      }}
      onNotify={(msg) => showToast(msg)}
    />
  {/if}

  <!-- Delete File Confirmation Modal -->
  {#if deletingFile}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="delete-file-title"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) deletingFile = null;
      }}
    >
      <div class="glass-modal animate-modal-in w-full max-w-sm p-6">
        <div class="mb-3 flex items-center gap-3">
          <div class="flex h-10 w-10 items-center justify-center rounded-xl border border-rose-400/30 bg-rose-500/15 text-rose-400">
            <Icons name="trash" size={18} />
          </div>
          <div>
            <h2 id="delete-file-title" class="nexo-heading text-sm font-semibold">
              Eliminar archivo cifrado
            </h2>
            <p class="text-xs text-faint">Se quitarán sus vínculos en todas las credenciales</p>
          </div>
        </div>
        <p class="mb-5 text-xs leading-relaxed text-muted">
          ¿Seguro que deseas eliminar <strong class="text-theme">«{deletingFile.name}»</strong> de tu bóveda?
        </p>
        <div class="flex items-center justify-end gap-2">
          <button type="button" class="btn-glass text-xs" onclick={() => (deletingFile = null)}>
            Cancelar
          </button>
          <button
            type="button"
            class="btn-danger-glass !bg-rose-500/25 !text-rose-100 text-xs font-semibold"
            onclick={confirmDeleteFile}
          >
            <Icons name="trash" size={13} />
            <span>Eliminar</span>
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- P2P Sync Modal -->
  {#if showSyncModal}
    <SyncModal
      onClose={() => (showSyncModal = false)}
      onSynced={async () => {
        const [list, fileList, st] = await Promise.all([
          api.listEntries(),
          api.listFiles(),
          api.getVaultState(),
        ]);
        entries = list;
        files = fileList;
        peerCount = st.summary?.peer_count ?? peerCount;
      }}
    />
  {/if}

  <!-- Frosted Glass Delete Confirmation Modal -->
  {#if deletingEntry}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="delete-modal-title"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) deletingEntry = null;
      }}
    >
      <div class="glass-modal animate-modal-in w-full max-w-sm p-6">
        <div class="mb-3 flex items-center gap-3">
          <div class="flex h-10 w-10 items-center justify-center rounded-xl border border-rose-400/30 bg-rose-500/15 text-rose-400">
            <Icons name="trash" size={18} />
          </div>
          <div>
            <h2 id="delete-modal-title" class="nexo-heading text-sm font-semibold">
              Eliminar credencial
            </h2>
            <p class="text-xs text-faint">Esta acción se propagará a tus dispositivos P2P</p>
          </div>
        </div>
        <p class="mb-5 text-xs leading-relaxed text-muted">
          ¿Seguro que deseas eliminar <strong class="text-theme">«{deletingEntry.title}»</strong> de tu bóveda?
        </p>
        <div class="flex items-center justify-end gap-2">
          <button type="button" class="btn-glass text-xs" onclick={() => (deletingEntry = null)}>
            Cancelar
          </button>
          <button
            type="button"
            class="btn-danger-glass !bg-rose-500/25 !text-rose-100 text-xs font-semibold"
            onclick={confirmDelete}
          >
            <Icons name="trash" size={13} />
            <span>Eliminar</span>
          </button>
        </div>
      </div>
    </div>
  {/if}
{/if}

<!-- Interactive Theme & Liquid Glass Studio (unlocked vault only) -->
{#if unlocked && showThemeStudio}
  <ThemeStudio
    onClose={() => (showThemeStudio = false)}
    onNotify={(msg) => showToast(msg)}
  />
{/if}

<!-- Settings & Updates Modal (unlocked vault only) -->
{#if unlocked && showSettingsModal}
  <SettingsModal
    {unlocked}
    {entries}
    initialTab={settingsInitialTab}
    onClose={() => (showSettingsModal = false)}
    onOpenUrl={openExternalUrl}
    onOpenStudio={() => (showThemeStudio = true)}
    onOpenSync={() => (showSyncModal = true)}
    onEntriesChanged={refreshEntriesAndFilter}
    onDriveConfigChanged={(cfg) => {
      driveEnabled = cfg.enabled;
    }}
    onNotify={(msg) => showToast(msg)}
  />
{/if}

<!-- Floating Frosted Glass Toast -->
{#if toast}
  <div
    role="status"
    class="glass-modal animate-toast-in fixed right-5 bottom-5 z-[60] flex items-center gap-2 !rounded-xl px-4 py-2.5 text-xs font-medium text-theme"
    style="border-color: rgba(var(--accent-rgb), 0.45);"
  >
    <span class="flex h-5 w-5 items-center justify-center rounded-full bg-emerald-400/20 text-emerald-400">
      <Icons name="check" size={12} />
    </span>
    <span>{toast}</span>
  </div>
{/if}
