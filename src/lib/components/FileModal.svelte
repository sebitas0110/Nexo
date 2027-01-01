<script lang="ts">
  import { api } from '../api';
  import { tagManager } from '../tags.svelte';
  import type { VaultEntry, VaultFile } from '../types';
  import { formatBytes } from '../updater.svelte';
  import Icons from './Icons.svelte';

  interface Props {
    file: VaultFile | null;
    entries: VaultEntry[];
    initialLinkedEntryIds?: string[];
    driveEnabled?: boolean;
    onClose: () => void;
    onSaved: (file: VaultFile) => Promise<void> | void;
    onOpenDriveSettings?: () => void;
  }

  let {
    file,
    entries,
    initialLinkedEntryIds = [],
    driveEnabled = false,
    onClose,
    onSaved,
    onOpenDriveSettings,
  }: Props = $props();

  let name = $state('');
  let notes = $state('');
  let selectedTags = $state<string[]>([]);
  let linkedEntryIds = $state<string[]>([]);
  let favorite = $state(false);
  let storageMode = $state<'p2p' | 'p2p+drive'>('p2p');
  let entryFilter = $state('');

  // File upload state (only for new files)
  let pickedFileName = $state('');
  let pickedMime = $state('application/octet-stream');
  let pickedSize = $state(0);
  let pickedBase64 = $state('');

  let saving = $state(false);
  let error = $state('');

  const MAX_FILE_BYTES = 25 * 1024 * 1024;

  $effect(() => {
    if (file) {
      name = file.name;
      notes = file.notes;
      selectedTags = [...(file.tags ?? [])];
      linkedEntryIds = [...(file.linked_entry_ids ?? [])];
      favorite = file.favorite;
      storageMode = file.storage_mode === 'p2p+drive' ? 'p2p+drive' : 'p2p';
      pickedFileName = '';
      pickedBase64 = '';
      pickedSize = file.size_bytes;
    } else {
      name = '';
      notes = '';
      selectedTags = [];
      linkedEntryIds = [...initialLinkedEntryIds];
      favorite = false;
      storageMode = driveEnabled ? 'p2p+drive' : 'p2p';
      pickedFileName = '';
      pickedBase64 = '';
      pickedSize = 0;
    }
    entryFilter = '';
    error = '';
  });

  let availableTags = $derived.by(() => {
    const base = tagManager.getAvailableTags(entries);
    const merged = new Map<string, string>();
    for (const t of base) merged.set(t.toLowerCase(), t);
    for (const t of selectedTags) {
      if (!merged.has(t.toLowerCase())) merged.set(t.toLowerCase(), t);
    }
    return Array.from(merged.values()).sort((a, b) => a.localeCompare(b, 'es'));
  });

  let filteredEntries = $derived.by(() => {
    const q = entryFilter.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) =>
        e.title.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q) ||
        e.url.toLowerCase().includes(q)
    );
  });

  function toggleLinkedEntry(id: string) {
    if (linkedEntryIds.includes(id)) {
      linkedEntryIds = linkedEntryIds.filter((eid) => eid !== id);
    } else {
      linkedEntryIds = [...linkedEntryIds, id];
    }
  }

  function toggleTag(tag: string) {
    const lower = tag.toLowerCase();
    if (selectedTags.some((t) => t.toLowerCase() === lower)) {
      selectedTags = selectedTags.filter((t) => t.toLowerCase() !== lower);
    } else {
      selectedTags = [...selectedTags, tag];
    }
  }

  function readFileAsBase64(blob: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => {
        const res = String(reader.result || '');
        const idx = res.indexOf(',');
        resolve(idx >= 0 ? res.slice(idx + 1) : res);
      };
      reader.onerror = () => reject(new Error('No se pudo leer el archivo seleccionado'));
      reader.readAsDataURL(blob);
    });
  }

  async function handleFileInput(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const picked = input.files?.[0];
    if (!picked) return;
    error = '';

    if (picked.size > MAX_FILE_BYTES) {
      error = `El archivo pesa ${formatBytes(picked.size)}. El límite actual es de 25 MB para mantener la app rápida en móvil.`;
      input.value = '';
      return;
    }

    try {
      pickedBase64 = await readFileAsBase64(picked);
      pickedFileName = picked.name;
      pickedMime = picked.type || 'application/octet-stream';
      pickedSize = picked.size;
      if (!name.trim()) {
        name = picked.name;
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    error = '';

    const cleanName = name.trim();
    if (!cleanName) {
      error = 'Indica un nombre para el archivo.';
      return;
    }

    if (!file && !pickedBase64) {
      error = 'Selecciona un archivo de tu dispositivo para cifrarlo y guardarlo.';
      return;
    }

    saving = true;
    try {
      let saved: VaultFile;
      if (file) {
        saved = await api.updateFileMeta({
          id: file.id,
          name: cleanName,
          linked_entry_ids: linkedEntryIds,
          tags: selectedTags,
          notes: notes.trim(),
          favorite,
          storage_mode: storageMode,
        });
      } else {
        saved = await api.uploadFileBase64({
          name: cleanName,
          mimeType: pickedMime,
          dataBase64: pickedBase64,
          linkedEntryIds,
          tags: selectedTags,
          notes: notes.trim(),
          storageMode,
        });
      }
      await onSaved(saved);
      onClose();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="file-modal-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[530px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-5 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <div class="accent-chip flex h-9 w-9 items-center justify-center rounded-xl">
          <Icons name={file ? 'edit' : 'upload'} size={17} />
        </div>
        <div>
          <h2 id="file-modal-title" class="nexo-heading text-base font-semibold">
            {file ? 'Editar archivo y vínculos' : 'Subir archivo cifrado'}
          </h2>
          <p class="text-[11px] text-faint">
            Cifrado local por bloques (XChaCha20) · Deduplicado por hash
          </p>
        </div>
      </div>
      <button
        type="button"
        class="rounded-lg p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
        onclick={onClose}
        aria-label="Cerrar"
      >
        <Icons name="x" size={18} />
      </button>
    </div>

    {#if error}
      <div
        role="alert"
        class="mb-4 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3.5 py-2.5 text-xs text-rose-300"
      >
        {error}
      </div>
    {/if}

    <form onsubmit={handleSubmit} class="space-y-4">
      {#if !file}
        <!-- File Picker Dropzone -->
        <label
          class="glass-card flex cursor-pointer flex-col items-center justify-center gap-2 border-dashed !py-5 text-center transition-colors hover:!border-[var(--accent)]"
        >
          <span class="accent-chip flex h-10 w-10 items-center justify-center rounded-xl">
            <Icons name="paperclip" size={18} />
          </span>
          {#if pickedFileName}
            <div class="max-w-full px-3">
              <div class="truncate text-xs font-semibold text-theme">{pickedFileName}</div>
              <div class="mt-0.5 text-[11px] text-accent">
                {formatBytes(pickedSize)} · Listo para cifrar (toca para cambiar)
              </div>
            </div>
          {:else}
            <div>
              <div class="text-xs font-semibold text-theme">
                Elegir imagen, PDF, ZIP, llave .pem o cualquier archivo
              </div>
              <div class="mt-0.5 text-[11px] text-faint">
                Máx. 25 MB · Se cifra en bloques de 1 MB antes de guardarse
              </div>
            </div>
          {/if}
          <input type="file" class="hidden" onchange={handleFileInput} />
        </label>
      {/if}

      <div>
        <label for="f-name" class="mb-1.5 block text-xs font-medium text-muted">
          Nombre visible en tu bóveda
        </label>
        <input
          id="f-name"
          class="glass-input"
          bind:value={name}
          placeholder="Ej. Pasaporte.pdf, Llave_Servidor.pem, Respaldo.zip..."
          required
        />
      </div>

      <!-- Storage / Sync Mode (P2P Pure vs Optional Encrypted Google Drive) -->
      <div class="space-y-1.5">
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-muted">Modo de sincronización</span>
          {#if !driveEnabled && onOpenDriveSettings}
            <button
              type="button"
              class="text-[11px] font-semibold text-accent hover:underline"
              onclick={() => {
                onClose();
                onOpenDriveSettings?.();
              }}
            >
              Configurar Google Drive
            </button>
          {/if}
        </div>
        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            class="rounded-xl px-3 py-2 text-left transition-all {storageMode === 'p2p'
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => (storageMode = 'p2p')}
          >
            <div class="flex items-center gap-1.5 text-xs font-semibold text-theme">
              <Icons name="sync" size={13} className="text-accent" />
              <span>Solo P2P</span>
            </div>
            <div class="mt-0.5 text-[10px] text-faint">
              100% sin nube · Descarga bajo demanda
            </div>
          </button>

          <button
            type="button"
            class="rounded-xl px-3 py-2 text-left transition-all {storageMode === 'p2p+drive'
              ? 'nav-item-active'
              : 'glass-pill text-muted'}"
            onclick={() => (storageMode = 'p2p+drive')}
          >
            <div class="flex items-center gap-1.5 text-xs font-semibold text-theme">
              <Icons name="cloud" size={13} className="text-accent" />
              <span>P2P + Drive cifrado</span>
            </div>
            <div class="mt-0.5 text-[10px] text-faint">
              {driveEnabled
                ? 'Espejo cifrado en appDataFolder'
                : 'Requiere activar Drive en Ajustes'}
            </div>
          </button>
        </div>
      </div>

      <!-- N:M Linked Credentials Selector -->
      <div class="space-y-2">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted">
            Claves vinculadas ({linkedEntryIds.length})
          </span>
          <span class="text-[10px] text-faint">
            Opcional · Un archivo puede enlazarse a varias claves
          </span>
        </div>

        {#if entries.length === 0}
          <div class="rounded-xl border border-dashed border-subtle bg-subtle px-3 py-2.5 text-[11px] text-faint">
            Aún no tienes credenciales creadas. Puedes guardar este archivo de forma independiente y vincularlo después.
          </div>
        {:else}
          {#if entries.length > 5}
            <input
              class="glass-input !py-1.5 text-xs"
              bind:value={entryFilter}
              placeholder="Filtrar credenciales para vincular..."
            />
          {/if}
          <div class="flex max-h-36 flex-wrap gap-1.5 overflow-y-auto rounded-xl border border-subtle bg-subtle p-2.5">
            {#each filteredEntries as entry (entry.id)}
              {@const linked = linkedEntryIds.includes(entry.id)}
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium transition-all {linked
                  ? 'nav-item-active'
                  : 'glass-pill text-muted hover:text-theme'}"
                onclick={() => toggleLinkedEntry(entry.id)}
              >
                <Icons name={linked ? 'check' : 'key'} size={11} className={linked ? 'text-accent' : ''} />
                <span class="max-w-[160px] truncate">{entry.title}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Tags -->
      {#if availableTags.length > 0}
        <div class="space-y-1.5">
          <span class="block text-xs font-medium text-muted">Etiquetas</span>
          <div class="flex max-h-24 flex-wrap gap-1.5 overflow-y-auto rounded-xl border border-subtle bg-subtle p-2">
            {#each availableTags as tag (tag)}
              {@const active = selectedTags.some((t) => t.toLowerCase() === tag.toLowerCase())}
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition-all {active
                  ? 'nav-item-active'
                  : 'glass-pill text-muted hover:text-theme'}"
                onclick={() => toggleTag(tag)}
              >
                <Icons name={active ? 'check' : 'tag'} size={10} className={active ? 'text-accent' : ''} />
                <span>{tag}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div>
        <label for="f-notes" class="mb-1.5 block text-xs font-medium text-muted">
          Notas (opcional)
        </label>
        <textarea
          id="f-notes"
          rows="2"
          class="glass-input resize-none"
          bind:value={notes}
          placeholder="Contexto, fecha de vencimiento o instrucciones..."
        ></textarea>
      </div>

      <!-- Footer -->
      <div class="flex items-center justify-between gap-3 border-t border-subtle pt-4">
        {#if file}
          <button
            type="button"
            class="btn-glass text-xs {favorite ? '!border-[var(--accent)] text-accent' : 'text-muted'}"
            onclick={() => (favorite = !favorite)}
          >
            <Icons name={favorite ? 'star-filled' : 'star'} size={14} className={favorite ? 'text-accent' : ''} />
            <span>{favorite ? 'Favorito' : 'Marcar favorito'}</span>
          </button>
        {:else}
          <span class="text-[11px] text-faint">Cifrado E2E local</span>
        {/if}

        <div class="flex items-center gap-2">
          <button type="button" class="btn-glass text-xs" onclick={onClose}>
            Cancelar
          </button>
          <button type="submit" class="btn-primary text-xs" disabled={saving}>
            <Icons name={file ? 'check' : 'shield'} size={14} />
            <span>{saving ? 'Cifrando...' : file ? 'Guardar cambios' : 'Cifrar y guardar'}</span>
          </button>
        </div>
      </div>
    </form>
  </div>
</div>
