<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './lib/api';
  import { checkForAppUpdate, type UpdateInfo } from './lib/updater';
  import type { VaultEntry } from './lib/types';
  import UnlockScreen from './lib/components/UnlockScreen.svelte';
  import EntryModal from './lib/components/EntryModal.svelte';
  import SyncModal from './lib/components/SyncModal.svelte';

  let loading = $state(true);
  let initialized = $state(false);
  let unlocked = $state(false);
  let entries = $state<VaultEntry[]>([]);
  let search = $state('');
  let toast = $state('');

  let editingEntry = $state<VaultEntry | null>(null);
  let showEntryModal = $state(false);
  let showSyncModal = $state(false);
  let updateInfo = $state<UpdateInfo | null>(null);

  let filteredEntries = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) =>
        e.title.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q) ||
        e.url.toLowerCase().includes(q)
    );
  });

  function showToast(msg: string) {
    toast = msg;
    setTimeout(() => {
      if (toast === msg) toast = '';
    }, 2000);
  }

  async function refreshState() {
    const st = await api.getVaultState();
    initialized = st.initialized;
    unlocked = st.unlocked;
    if (unlocked) {
      entries = await api.listEntries();
    } else {
      entries = [];
    }
    loading = false;
  }

  onMount(() => {
    refreshState();
    checkForAppUpdate().then((info) => {
      updateInfo = info;
    });
    let unlisten: (() => void) | undefined;
    api.onVaultSynced(() => {
      if (unlocked) {
        api.listEntries().then((list) => {
          entries = list;
          showToast('Bóveda actualizada por P2P');
        });
      }
    }).then((fn) => (unlisten = fn));

    return () => unlisten?.();
  });

  async function copyText(text: string, label: string) {
    await navigator.clipboard.writeText(text);
    showToast(`${label} copiado`);
  }

  async function handleDelete(entry: VaultEntry) {
    if (!confirm(`¿Eliminar "${entry.title}"?`)) return;
    await api.deleteEntry(entry.id);
    entries = await api.listEntries();
    showToast('Entrada eliminada');
  }

  async function handleLock() {
    await api.lockVault();
    unlocked = false;
    entries = [];
  }
</script>

{#if loading}
  <div class="center-msg">Iniciando Nexo...</div>
{:else if !unlocked}
  <UnlockScreen {initialized} onUnlocked={refreshState} />
{:else}
  <div class="app-shell">
    {#if updateInfo}
      <div class="update-banner">
        <span>Nueva versión <strong>v{updateInfo.latestVersion}</strong> disponible en GitHub</span>
        <a class="update-link" href={updateInfo.downloadUrl} target="_blank" rel="noreferrer">
          Descargar actualización
        </a>
      </div>
    {/if}
    <header class="topbar">
      <div class="topbar-left">
        <span class="badge">NX</span>
        <input
          class="search"
          type="search"
          bind:value={search}
          placeholder="Buscar sitio, correo o URL..."
        />
      </div>
      <div class="topbar-actions">
        <button
          class="primary"
          onclick={() => {
            editingEntry = null;
            showEntryModal = true;
          }}
        >
          + Nueva
        </button>
        <button onclick={() => (showSyncModal = true)}>Sync P2P</button>
        <button onclick={handleLock} title="Bloquear bóveda y limpiar RAM">Bloquear</button>
      </div>
    </header>

    <main class="vault-list">
      {#if filteredEntries.length === 0}
        <div class="empty-state">
          <p>{entries.length === 0 ? 'Tu bóveda está vacía.' : 'Sin resultados para tu búsqueda.'}</p>
          {#if entries.length === 0}
            <button
              class="primary"
              onclick={() => {
                editingEntry = null;
                showEntryModal = true;
              }}
            >
              Agregar primera contraseña
            </button>
          {/if}
        </div>
      {:else}
        {#each filteredEntries as entry (entry.id)}
          <article class="entry-card">
            <div class="entry-main">
              <div class="avatar">{entry.title.slice(0, 1).toUpperCase()}</div>
              <div class="entry-info">
                <div class="entry-title">
                  {entry.favorite ? '★ ' : ''}{entry.title}
                </div>
                <div class="entry-sub">
                  {entry.username || 'Sin usuario'}
                  {#if entry.url}
                    · <span class="url">{entry.url}</span>
                  {/if}
                </div>
              </div>
            </div>
            <div class="entry-actions">
              {#if entry.username}
                <button onclick={() => copyText(entry.username, 'Usuario')}>Usuario</button>
              {/if}
              <button class="primary" onclick={() => copyText(entry.password, 'Contraseña')}>
                Copiar clave
              </button>
              <button
                onclick={() => {
                  editingEntry = entry;
                  showEntryModal = true;
                }}
              >
                Editar
              </button>
              <button class="danger" onclick={() => handleDelete(entry)}>✕</button>
            </div>
          </article>
        {/each}
      {/if}
    </main>

    {#if toast}
      <div class="toast">{toast}</div>
    {/if}
  </div>

  {#if showEntryModal}
    <EntryModal
      entry={editingEntry}
      onClose={() => (showEntryModal = false)}
      onSaved={async () => {
        showEntryModal = false;
        entries = await api.listEntries();
        showToast('Guardado en SQLite WAL');
      }}
    />
  {/if}

  {#if showSyncModal}
    <SyncModal
      onClose={() => (showSyncModal = false)}
      onSynced={async () => {
        entries = await api.listEntries();
      }}
    />
  {/if}
{/if}

<style>
  .center-msg {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--muted);
  }

  .app-shell {
    max-width: 960px;
    margin: 0 auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 100%;
  }

  .update-banner {
    background: rgba(56, 189, 248, 0.14);
    border: 1px solid rgba(56, 189, 248, 0.45);
    border-radius: 10px;
    padding: 10px 14px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 13px;
  }

  .update-link {
    background: var(--accent);
    color: #06131f;
    text-decoration: none;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 8px;
  }

  .topbar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    justify-content: space-between;
  }

  .topbar-left {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 220px;
  }

  .badge {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: linear-gradient(135deg, #38bdf8, #6366f1);
    color: #06131f;
    font-weight: 800;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .search {
    max-width: 420px;
  }

  .topbar-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .vault-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .entry-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 12px 14px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .entry-main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 200px;
    flex: 1;
  }

  .avatar {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: #1d2842;
    color: var(--accent);
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .entry-title {
    font-weight: 600;
    font-size: 15px;
  }

  .entry-sub {
    font-size: 12px;
    color: var(--muted);
    word-break: break-all;
  }

  .url {
    color: #7dd3fc;
  }

  .entry-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .empty-state {
    text-align: center;
    padding: 48px 16px;
    color: var(--muted);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }

  .toast {
    position: fixed;
    bottom: 20px;
    right: 20px;
    background: #1e293b;
    border: 1px solid var(--accent);
    color: var(--text);
    padding: 9px 14px;
    border-radius: 10px;
    font-size: 13px;
    z-index: 100;
  }
</style>
