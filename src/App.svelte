<script lang="ts">
  import { onMount } from 'svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { api } from './lib/api';
  import { checkForAppUpdate, CURRENT_VERSION, type UpdateInfo } from './lib/updater';
  import type { VaultEntry } from './lib/types';
  import { formatDomain, getAvatarGradient, getInitials } from './lib/utils';
  import UnlockScreen from './lib/components/UnlockScreen.svelte';
  import EntryModal from './lib/components/EntryModal.svelte';
  import SyncModal from './lib/components/SyncModal.svelte';
  import NexoLogo from './lib/components/NexoLogo.svelte';
  import Icons from './lib/components/Icons.svelte';

  let loading = $state(true);
  let initialized = $state(false);
  let unlocked = $state(false);
  let entries = $state<VaultEntry[]>([]);
  let peerCount = $state(0);
  let search = $state('');
  let filterMode = $state<'all' | 'favorites' | string>('all');
  let toast = $state('');
  let copiedKey = $state('');

  let editingEntry = $state<VaultEntry | null>(null);
  let deletingEntry = $state<VaultEntry | null>(null);
  let showEntryModal = $state(false);
  let showSyncModal = $state(false);
  let updateInfo = $state<UpdateInfo | null>(null);

  let searchInputEl = $state<HTMLInputElement | null>(null);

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
        avatarClasses: getAvatarGradient(entry.title + domain),
      };
    })
  );

  let activeSectionTitle = $derived.by(() => {
    if (filterMode === 'all') return 'Todas las credenciales';
    if (filterMode === 'favorites') return 'Favoritas';
    return `#${filterMode}`;
  });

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
      entries = await api.listEntries();
    } else {
      entries = [];
    }
    loading = false;
  }

  function handleGlobalKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && unlocked) {
      e.preventDefault();
      searchInputEl?.focus();
    } else if (e.key === 'Escape' && deletingEntry) {
      deletingEntry = null;
    }
  }

  onMount(() => {
    refreshState();
    checkForAppUpdate().then((info) => {
      updateInfo = info;
    });
    let unlisten: (() => void) | undefined;
    api
      .onVaultSynced(() => {
        if (unlocked) {
          Promise.all([api.listEntries(), api.getVaultState()]).then(([list, st]) => {
            entries = list;
            peerCount = st.summary?.peer_count ?? peerCount;
            showToast('Bóveda sincronizada por P2P');
          });
        }
      })
      .then((fn) => (unlisten = fn));

    return () => unlisten?.();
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
    entries = await api.listEntries();
    showToast(`"${target.title}" eliminada`);
  }

  async function handleLock() {
    await api.lockVault();
    unlocked = false;
    entries = [];
    search = '';
    filterMode = 'all';
  }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

{#if loading}
  <div class="nexo-canvas flex h-full flex-col items-center justify-center gap-4">
    <NexoLogo size={56} glow={true} className="animate-pulse" />
    <p class="text-xs font-medium tracking-wide text-slate-400">Iniciando núcleo Nexo...</p>
  </div>
{:else if !unlocked}
  <UnlockScreen {initialized} onUnlocked={refreshState} />
{:else}
  <div class="nexo-canvas flex min-h-full">
    <!-- Desktop Frosted Glass Sidebar -->
    <aside class="glass-sidebar sticky top-0 hidden h-screen w-64 shrink-0 flex-col justify-between gap-4 border-r p-4 md:flex">
      <div class="min-h-0 flex-1 space-y-6 overflow-y-auto pr-0.5">
        <!-- Brand Header -->
        <div class="flex items-center justify-between px-1">
          <div class="flex items-center gap-2.5">
            <NexoLogo size={36} glow={true} />
            <div>
              <div class="flex items-center gap-1.5">
                <span class="text-base font-bold tracking-tight text-white">Nexo</span>
                <span class="rounded-md bg-white/7 px-1.5 py-0.5 font-mono text-[10px] text-slate-400">
                  v{CURRENT_VERSION}
                </span>
              </div>
              <div class="flex items-center gap-1.5 text-[11px] text-emerald-300/90">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]"></span>
                <span>Bóveda cifrada E2E</span>
              </div>
            </div>
          </div>
        </div>

        <!-- Vault Navigation -->
        <nav class="space-y-1" aria-label="Filtros de bóveda">
          <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
            Bóveda local
          </p>
          <button
            type="button"
            class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === 'all'
              ? 'bg-gradient-to-r from-sky-400/20 to-indigo-500/15 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] ring-1 ring-sky-400/30'
              : 'text-slate-300 hover:bg-white/6 hover:text-white'}"
            onclick={() => (filterMode = 'all')}
          >
            <span class="flex items-center gap-2.5">
              <Icons name="layers" size={15} className={filterMode === 'all' ? 'text-sky-300' : 'text-slate-400'} />
              <span>Todas</span>
            </span>
            <span class="rounded-full bg-white/8 px-2 py-0.5 text-[11px] tabular-nums text-slate-300">
              {entries.length}
            </span>
          </button>

          <button
            type="button"
            class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {filterMode === 'favorites'
              ? 'bg-gradient-to-r from-amber-400/20 to-orange-500/15 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] ring-1 ring-amber-400/30'
              : 'text-slate-300 hover:bg-white/6 hover:text-white'}"
            onclick={() => (filterMode = 'favorites')}
          >
            <span class="flex items-center gap-2.5">
              <Icons
                name="star"
                size={15}
                className={filterMode === 'favorites' ? 'text-amber-300' : 'text-slate-400'}
              />
              <span>Favoritas</span>
            </span>
            <span class="rounded-full bg-white/8 px-2 py-0.5 text-[11px] tabular-nums text-slate-300">
              {favoriteCount}
            </span>
          </button>
        </nav>

        <!-- Dynamic Tags -->
        {#if allTags.length > 0}
          <div class="space-y-1">
            <p class="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
              Etiquetas
            </p>
            <div class="space-y-1">
              {#each allTags as [tag, count]}
                <button
                  type="button"
                  class="flex w-full items-center justify-between rounded-xl px-3 py-1.5 text-xs font-medium transition-all {filterMode === tag
                    ? 'bg-sky-400/15 text-sky-200 ring-1 ring-sky-400/30'
                    : 'text-slate-400 hover:bg-white/6 hover:text-slate-200'}"
                  onclick={() => (filterMode = tag)}
                >
                  <span class="flex min-w-0 items-center gap-2 truncate">
                    <Icons name="tag" size={13} />
                    <span class="truncate">{tag}</span>
                  </span>
                  <span class="text-[11px] tabular-nums text-slate-500">{count}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>

      <!-- Bottom P2P & Security Controls -->
      <div class="space-y-2.5 border-t border-white/8 pt-4">
        <div class="rounded-2xl border border-white/10 bg-white/[0.04] p-3">
          <div class="mb-2 flex items-center justify-between">
            <span class="text-[11px] font-semibold text-slate-200">Red P2P QUIC</span>
            <span class="rounded-full border border-sky-400/25 bg-sky-400/12 px-2 py-0.5 text-[10px] font-medium text-sky-300">
              {peerCount} {peerCount === 1 ? 'peer' : 'peers'}
            </span>
          </div>
          <p class="mb-2.5 text-[11px] leading-snug text-slate-400">
            Sincronización directa sin VPS ni servidores centrales.
          </p>
          <button
            type="button"
            class="btn-glass w-full !py-1.5 text-xs"
            onclick={() => (showSyncModal = true)}
          >
            <Icons name="sync" size={14} className="text-sky-300" />
            <span>Sync P2P / QR</span>
          </button>
        </div>

        <button
          type="button"
          class="btn-glass w-full !py-2 text-xs text-slate-300 hover:!border-rose-400/35 hover:!bg-rose-500/10 hover:!text-rose-200"
          onclick={handleLock}
          title="Bloquear bóveda y limpiar la clave maestra de la RAM (zeroize)"
        >
          <Icons name="lock" size={14} />
          <span>Bloquear bóveda</span>
        </button>
      </div>
    </aside>

    <!-- Main Glass Content Stage -->
    <div class="relative z-10 flex min-w-0 flex-1 flex-col">
      <!-- Sticky Frosted Topbar -->
      <header class="safe-top-header sticky top-0 z-30 border-b border-white/8 bg-[#070c1b]/80 px-4 pb-3 backdrop-blur-xl sm:px-6">
        <div class="mx-auto flex max-w-4xl flex-wrap items-center justify-between gap-3">
          <!-- Mobile Brand Mark -->
          <div class="flex items-center gap-2 md:hidden">
            <NexoLogo size={32} glow={true} />
            <span class="text-sm font-bold tracking-tight text-white">Nexo</span>
          </div>

          <!-- Frosted Search Bar -->
          <div class="relative min-w-[200px] flex-1 sm:max-w-md">
            <span class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-slate-400">
              <Icons name="search" size={15} />
            </span>
            <input
              bind:this={searchInputEl}
              class="glass-input !py-2 !pl-10 !pr-16 text-xs sm:text-sm"
              type="search"
              bind:value={search}
              placeholder="Buscar sitio, usuario, URL o etiqueta..."
              aria-label="Buscar credenciales"
            />
            {#if search}
              <button
                type="button"
                class="absolute top-1/2 right-2.5 -translate-y-1/2 rounded-md p-1 text-slate-400 hover:bg-white/10 hover:text-white"
                onclick={() => (search = '')}
                aria-label="Limpiar búsqueda"
              >
                <Icons name="x" size={13} />
              </button>
            {:else}
              <kbd class="pointer-events-none absolute top-1/2 right-2.5 hidden -translate-y-1/2 rounded-md border border-white/12 bg-white/6 px-1.5 py-0.5 font-mono text-[10px] text-slate-400 sm:inline-block">
                Ctrl K
              </kbd>
            {/if}
          </div>

          <!-- Top Actions -->
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="btn-glass !p-2 md:hidden"
              onclick={() => (showSyncModal = true)}
              title="Sincronización P2P"
              aria-label="Sincronización P2P"
            >
              <Icons name="sync" size={15} className="text-sky-300" />
            </button>
            <button
              type="button"
              class="btn-glass !p-2 md:hidden"
              onclick={handleLock}
              title="Bloquear bóveda"
              aria-label="Bloquear bóveda"
            >
              <Icons name="lock" size={15} />
            </button>
            <button
              type="button"
              class="btn-primary text-xs sm:text-[13px]"
              onclick={() => {
                editingEntry = null;
                showEntryModal = true;
              }}
            >
              <Icons name="plus" size={15} />
              <span>Nueva</span>
            </button>
          </div>
        </div>

        <!-- Mobile Filter Pills -->
        <div class="mx-auto mt-2.5 flex max-w-4xl items-center gap-1.5 overflow-x-auto pb-0.5 md:hidden">
          <button
            type="button"
            class="shrink-0 rounded-full px-3 py-1 text-xs font-medium transition-all {filterMode === 'all'
              ? 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/40'
              : 'bg-white/5 text-slate-400'}"
            onclick={() => (filterMode = 'all')}
          >
            Todas ({entries.length})
          </button>
          <button
            type="button"
            class="shrink-0 rounded-full px-3 py-1 text-xs font-medium transition-all {filterMode === 'favorites'
              ? 'bg-amber-400/20 text-amber-200 ring-1 ring-amber-400/40'
              : 'bg-white/5 text-slate-400'}"
            onclick={() => (filterMode = 'favorites')}
          >
            ★ Favoritas ({favoriteCount})
          </button>
          {#each allTags as [tag, count]}
            <button
              type="button"
              class="shrink-0 rounded-full px-3 py-1 text-xs font-medium transition-all {filterMode === tag
                ? 'bg-indigo-400/25 text-indigo-200 ring-1 ring-indigo-400/40'
                : 'bg-white/5 text-slate-400'}"
              onclick={() => (filterMode = tag)}
            >
              #{tag} ({count})
            </button>
          {/each}
        </div>
      </header>

      <!-- Scrollable Main Area -->
      <main class="safe-bottom mx-auto w-full max-w-4xl flex-1 space-y-4 px-4 pt-5 sm:px-6">
        <!-- Update Banner -->
        {#if updateInfo}
          <div class="glass-panel flex flex-wrap items-center justify-between gap-3 rounded-2xl !border-sky-400/35 px-4 py-3">
            <div class="flex items-center gap-2.5 text-xs sm:text-sm">
              <span class="flex h-7 w-7 items-center justify-center rounded-lg bg-sky-400/18 text-sky-300">
                <Icons name="download" size={14} />
              </span>
              <span class="text-slate-200">
                Nueva versión <strong class="text-white">v{updateInfo.latestVersion}</strong> disponible en GitHub
              </span>
            </div>
            <button
              type="button"
              class="btn-primary !px-3 !py-1.5 text-xs"
              onclick={() => updateInfo && openExternalUrl(updateInfo.downloadUrl)}
            >
              <span>Descargar</span>
              <Icons name="external" size={13} />
            </button>
          </div>
        {/if}

        <!-- Section Header -->
        <div class="flex items-center justify-between px-0.5">
          <div>
            <h1 class="text-base font-semibold tracking-tight text-white sm:text-lg">
              {activeSectionTitle}
            </h1>
            <p class="text-xs text-slate-400">
              {filteredEntries.length}
              {filteredEntries.length === 1 ? 'credencial' : 'credenciales'}
              {#if search.trim()}
                para «{search.trim()}»
              {/if}
            </p>
          </div>
        </div>

        <!-- Entries List or Empty State -->
        {#if filteredEntries.length === 0}
          <div class="glass-panel flex flex-col items-center justify-center rounded-3xl px-6 py-14 text-center">
            <div class="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-sky-400/25 bg-gradient-to-br from-sky-400/18 to-indigo-500/18 text-sky-300 shadow-[0_0_28px_rgba(56,189,248,0.16)]">
              <Icons name={entries.length === 0 ? 'shield' : 'search'} size={26} />
            </div>
            <h2 class="text-base font-semibold text-white">
              {entries.length === 0 ? 'Tu bóveda cifrada está lista' : 'Sin coincidencias'}
            </h2>
            <p class="mt-1.5 max-w-sm text-xs leading-relaxed text-slate-400">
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
          <div class="space-y-2.5">
            {#each displayEntries as { entry, domain, avatarClasses } (entry.id)}
              <article class="glass-card group flex flex-col justify-between gap-3 rounded-2xl p-3.5 sm:flex-row sm:items-center sm:px-4">
                <!-- Left Info -->
                <div class="flex min-w-0 flex-1 items-center gap-3.5">
                  <div
                    class="relative flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border bg-gradient-to-br text-sm font-bold tracking-tight {avatarClasses}"
                  >
                    {getInitials(entry.title)}
                    {#if entry.favorite}
                      <span
                        class="absolute -top-1 -right-1 flex h-4 w-4 items-center justify-center rounded-full border border-amber-300/50 bg-[#0b1224] text-amber-300"
                        title="Favorita"
                      >
                        <Icons name="star-filled" size={9} />
                      </span>
                    {/if}
                  </div>

                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-center gap-2">
                      <h3 class="truncate text-sm font-semibold text-white">
                        {entry.title}
                      </h3>
                      {#if domain}
                        <span class="inline-flex max-w-[190px] items-center gap-1 truncate rounded-full border border-sky-400/20 bg-sky-400/10 px-2 py-0.5 text-[10px] font-medium text-sky-300">
                          <Icons name="globe" size={10} />
                          <span class="truncate">{domain}</span>
                        </span>
                      {/if}
                    </div>

                    <div class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-slate-400">
                      <span class="truncate">{entry.username || 'Sin usuario registrado'}</span>
                      {#if entry.tags && entry.tags.length > 0}
                        <div class="flex flex-wrap items-center gap-1">
                          {#each entry.tags.slice(0, 3) as tag}
                            <span class="rounded-md border border-white/8 bg-white/5 px-1.5 py-0.2 text-[10px] text-slate-300">
                              #{tag}
                            </span>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </div>
                </div>

                <!-- Right Actions -->
                <div class="flex flex-wrap items-center justify-end gap-1.5 sm:shrink-0">
                  <button
                    type="button"
                    class="rounded-lg p-2 transition-colors hover:bg-white/8 {entry.favorite
                      ? 'text-amber-300 hover:text-amber-200'
                      : 'text-slate-400 hover:text-amber-200'}"
                    onclick={() => toggleFavorite(entry)}
                    title={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
                    aria-label={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
                  >
                    <Icons name={entry.favorite ? 'star-filled' : 'star'} size={15} />
                  </button>

                  {#if entry.username}
                    <button
                      type="button"
                      class="btn-glass !px-2.5 !py-1.5 text-xs {copiedKey === `${entry.id}-user`
                        ? '!border-emerald-400/45 !bg-emerald-500/15 !text-emerald-200'
                        : ''}"
                      onclick={() => copyText(entry.username, 'Usuario', `${entry.id}-user`)}
                      title="Copiar usuario"
                    >
                      <Icons name={copiedKey === `${entry.id}-user` ? 'check' : 'user'} size={13} />
                      <span>{copiedKey === `${entry.id}-user` ? 'Copiado' : 'Usuario'}</span>
                    </button>
                  {/if}

                  <button
                    type="button"
                    class="btn-primary !px-3 !py-1.5 text-xs {copiedKey === `${entry.id}-pass`
                      ? '!border-emerald-300/60 !bg-gradient-to-r !from-emerald-300 !to-teal-400'
                      : ''}"
                    onclick={() => copyText(entry.password, 'Contraseña', `${entry.id}-pass`)}
                    title="Copiar contraseña"
                  >
                    <Icons name={copiedKey === `${entry.id}-pass` ? 'check' : 'copy'} size={13} />
                    <span>{copiedKey === `${entry.id}-pass` ? 'Copiada' : 'Clave'}</span>
                  </button>

                  <button
                    type="button"
                    class="btn-glass !p-2"
                    onclick={() => {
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
                    onclick={() => (deletingEntry = entry)}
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

    <!-- Floating Frosted Glass Toast -->
    {#if toast}
      <div
        role="status"
        class="glass-modal animate-toast-in fixed right-5 bottom-5 z-50 flex items-center gap-2 rounded-xl !border-sky-400/35 px-4 py-2.5 text-xs font-medium text-white"
      >
        <span class="flex h-5 w-5 items-center justify-center rounded-full bg-emerald-400/20 text-emerald-300">
          <Icons name="check" size={12} />
        </span>
        <span>{toast}</span>
      </div>
    {/if}
  </div>

  <!-- Create / Edit Entry Modal -->
  {#if showEntryModal}
    <EntryModal
      entry={editingEntry}
      onClose={() => (showEntryModal = false)}
      onSaved={async () => {
        showEntryModal = false;
        entries = await api.listEntries();
        showToast('Credencial cifrada y guardada');
      }}
    />
  {/if}

  <!-- P2P Sync Modal -->
  {#if showSyncModal}
    <SyncModal
      onClose={() => (showSyncModal = false)}
      onSynced={async () => {
        const [list, st] = await Promise.all([api.listEntries(), api.getVaultState()]);
        entries = list;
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
      <div class="glass-modal animate-modal-in w-full max-w-sm rounded-2xl p-6">
        <div class="mb-3 flex items-center gap-3">
          <div class="flex h-10 w-10 items-center justify-center rounded-xl border border-rose-400/30 bg-rose-500/15 text-rose-300">
            <Icons name="trash" size={18} />
          </div>
          <div>
            <h2 id="delete-modal-title" class="text-sm font-semibold text-white">
              Eliminar credencial
            </h2>
            <p class="text-xs text-slate-400">Esta acción se propagará a tus dispositivos P2P</p>
          </div>
        </div>
        <p class="mb-5 text-xs leading-relaxed text-slate-300">
          ¿Seguro que deseas eliminar <strong class="text-white">«{deletingEntry.title}»</strong> de tu bóveda?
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
