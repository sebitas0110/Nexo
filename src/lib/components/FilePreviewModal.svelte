<script lang="ts">
  import { untrack } from 'svelte';
  import { api } from '../api';
  import type { VaultEntry, VaultFile } from '../types';
  import { formatBytes } from '../updater.svelte';
  import { formatRelativeTime } from '../utils';
  import Icons from './Icons.svelte';

  interface Props {
    file: VaultFile;
    entries: VaultEntry[];
    driveEnabled?: boolean;
    onClose: () => void;
    onEdit: (file: VaultFile) => void;
    onDelete: (file: VaultFile) => void;
    onOpenEntry: (entry: VaultEntry) => void;
    onFileUpdated: (file: VaultFile) => Promise<void> | void;
    onNotify?: (msg: string) => void;
  }

  let {
    file,
    entries,
    driveEnabled = false,
    onClose,
    onEdit,
    onDelete,
    onOpenEntry,
    onFileUpdated,
    onNotify,
  }: Props = $props();

  let loadingPreview = $state(false);
  let syncingDrive = $state(false);
  let previewError = $state('');
  let previewText = $state<string | null>(null);
  let previewDataUrl = $state<string | null>(null);
  let previewPdfBlobUrl = $state<string | null>(null);
  let cachedBase64 = $state<string | null>(null);

  let isAndroid = typeof navigator !== 'undefined' && /android/i.test(navigator.userAgent);

  let linkedEntries = $derived(
    entries.filter((e) => file.linked_entry_ids?.includes(e.id))
  );

  let isImage = $derived(file.mime_type.startsWith('image/'));
  let isTextLike = $derived(
    file.mime_type.startsWith('text/') ||
      /\.(txt|md|json|pem|key|pub|env|csv|xml|log|ini|yaml|yml|toml|conf|cfg)$/i.test(file.name)
  );
  let isPdf = $derived(file.mime_type === 'application/pdf' || /\.pdf$/i.test(file.name));

  let activePdfUrl: string | null = null;

  function revokePdfUrl() {
    if (activePdfUrl) {
      URL.revokeObjectURL(activePdfUrl);
      activePdfUrl = null;
    }
    previewPdfBlobUrl = null;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  function base64ToBytes(b64: string): Uint8Array<ArrayBuffer> {
    const bin = atob(b64);
    const bytes = new Uint8Array(new ArrayBuffer(bin.length));
    for (let i = 0; i < bin.length; i++) {
      bytes[i] = bin.charCodeAt(i);
    }
    return bytes;
  }

  async function loadDecryptedContent(): Promise<string | null> {
    if (cachedBase64) return cachedBase64;
    loadingPreview = true;
    previewError = '';
    try {
      const b64 = await api.readFileBytesBase64(file.id);
      cachedBase64 = b64;
      if (!file.has_local_blob) {
        const refreshed = { ...file, has_local_blob: true };
        await onFileUpdated(refreshed);
      }
      if (isImage) {
        previewDataUrl = `data:${file.mime_type};base64,${b64}`;
      } else if (isTextLike) {
        const bytes = base64ToBytes(b64);
        previewText = new TextDecoder('utf-8', { fatal: false }).decode(bytes);
      } else if (isPdf) {
        revokePdfUrl();
        const bytes = base64ToBytes(b64);
        const pdfBlob = new Blob([bytes], { type: 'application/pdf' });
        activePdfUrl = URL.createObjectURL(pdfBlob);
        previewPdfBlobUrl = activePdfUrl;
      }
      return b64;
    } catch (err) {
      previewError = err instanceof Error ? err.message : String(err);
      return null;
    } finally {
      loadingPreview = false;
    }
  }

  $effect(() => {
    // Track ONLY file identity and local cache state — never track preview output states
    const currentId = file.id;
    const hasLocal = file.has_local_blob;
    const size = file.size_bytes;
    const autoLoad = isImage || isTextLike || (isPdf && !isAndroid);

    untrack(() => {
      previewText = null;
      previewDataUrl = null;
      revokePdfUrl();
      cachedBase64 = null;
      previewError = '';
      if (currentId && hasLocal && autoLoad && size <= 6 * 1024 * 1024) {
        void loadDecryptedContent();
      }
    });

    return () => {
      untrack(() => revokePdfUrl());
    };
  });

  async function handleExportCopy() {
    const b64 = await loadDecryptedContent();
    if (!b64) return;
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const blob = new Blob([bytes], { type: file.mime_type || 'application/octet-stream' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = file.name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 4000);
    onNotify?.('Copia descifrada guardada (recuerda que fuera de Nexo ya no está cifrada)');
  }

  async function handleSyncToDrive() {
    syncingDrive = true;
    previewError = '';
    try {
      const updated = await api.syncFileToDrive(file.id);
      await onFileUpdated(updated);
      onNotify?.('Blob cifrado respaldado en Google Drive (appDataFolder)');
    } catch (err) {
      previewError = err instanceof Error ? err.message : String(err);
    } finally {
      syncingDrive = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="file-preview-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[540px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-4 flex items-start justify-between gap-3">
      <div class="flex min-w-0 items-center gap-3">
        <div class="accent-chip flex h-11 w-11 shrink-0 items-center justify-center rounded-xl">
          <Icons name={isImage ? 'image' : 'file'} size={20} />
        </div>
        <div class="min-w-0">
          <h2 id="file-preview-title" class="nexo-heading truncate text-base font-bold">
            {file.name}
          </h2>
          <div class="mt-1 flex flex-wrap items-center gap-1.5 text-[10px]">
            <span class="glass-pill rounded-full px-2 py-0.5 font-mono text-muted">
              {formatBytes(file.size_bytes) || `${file.size_bytes} B`}
            </span>
            <span class="glass-pill rounded-full px-2 py-0.5 text-muted">
              {file.has_local_blob ? 'En este dispositivo' : 'Bajo demanda (remoto)'}
            </span>
            {#if file.drive_synced}
              <span class="accent-chip inline-flex items-center gap-1 rounded-full px-2 py-0.5 font-semibold">
                <Icons name="cloud" size={10} />
                <span>Drive cifrado</span>
              </span>
            {:else}
              <span class="glass-pill inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-faint">
                <Icons name="sync" size={10} />
                <span>Solo P2P</span>
              </span>
            {/if}
          </div>
        </div>
      </div>

      <button
        type="button"
        class="rounded-lg p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
        onclick={onClose}
        aria-label="Cerrar previsualización"
      >
        <Icons name="x" size={18} />
      </button>
    </div>

    {#if previewError}
      <div class="mb-4 flex items-start gap-2 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3 py-2.5 text-xs text-rose-300">
        <Icons name="alert" size={14} className="mt-0.5 shrink-0" />
        <span>{previewError}</span>
      </div>
    {/if}

    <!-- Safe In-Memory Preview Stage -->
    <div class="space-y-3.5">
      <div class="glass-card space-y-2.5 !p-3.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] font-semibold tracking-wider text-faint uppercase">
            Vista previa segura (en memoria)
          </span>
          <span class="font-mono text-[10px] text-faint" title={file.blob_hash}>
            BLAKE3: {file.blob_hash.slice(0, 12)}…
          </span>
        </div>

        {#if loadingPreview}
          <div class="flex items-center justify-center gap-2 py-8 text-xs text-muted">
            <Icons name="sync" size={14} className="animate-spin text-accent" />
            <span>Descifrando bloques en memoria...</span>
          </div>
        {:else if previewDataUrl && isImage}
          <div class="flex max-h-64 items-center justify-center overflow-hidden rounded-xl border border-subtle bg-black/25 p-2">
            <img src={previewDataUrl} alt={file.name} class="max-h-60 max-w-full rounded-lg object-contain" />
          </div>
        {:else if previewText !== null}
          <pre class="max-h-56 overflow-auto rounded-xl border border-subtle bg-black/30 p-3 font-mono text-[11px] leading-relaxed text-theme select-text">{previewText}</pre>
        {:else if previewPdfBlobUrl && isPdf}
          <div class="space-y-2">
            <iframe
              src={previewPdfBlobUrl}
              title={file.name}
              class="h-80 w-full rounded-xl border border-subtle bg-white"
            ></iframe>
            <div class="flex justify-end">
              <button
                type="button"
                class="btn-glass !px-3 !py-1 text-[11px]"
                onclick={() => previewPdfBlobUrl && window.open(previewPdfBlobUrl, '_blank', 'noopener')}
              >
                <Icons name="external" size={12} className="text-accent" />
                <span>Abrir PDF más grande</span>
              </button>
            </div>
          </div>
        {:else}
          <div class="flex flex-col items-center justify-center gap-2.5 rounded-xl border border-dashed border-subtle bg-subtle px-4 py-6 text-center">
            <Icons name="shield" size={22} className="text-accent" />
            <p class="text-xs text-muted">
              {#if !file.has_local_blob}
                Este archivo aún no ocupa espacio en este dispositivo. Descárgalo cifrado bajo demanda por P2P o Drive.
              {:else if isPdf && isAndroid}
                El WebView de Android no incluye visor PDF integrado. Pulsa «Guardar copia descifrada» para abrirlo con tu lector PDF.
              {:else if isPdf || isImage || isTextLike}
                Pulsa para descifrar y previsualizar en memoria sin escribir copias en disco.
              {:else}
                Archivo binario cifrado (<span class="font-mono">{file.mime_type}</span>). Usa «Guardar copia» para abrirlo externamente.
              {/if}
            </p>
            {#if !file.has_local_blob || (isPdf && !isAndroid) || isImage || isTextLike}
              <button
                type="button"
                class="btn-primary !px-3.5 !py-1.5 text-xs"
                onclick={() => void loadDecryptedContent()}
              >
                <Icons name="eye" size={13} />
                <span>{file.has_local_blob ? 'Descifrar y previsualizar' : 'Descargar y descifrar'}</span>
              </button>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Bidirectional Linked Credentials -->
      <div class="glass-card space-y-2 !p-3.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] font-semibold tracking-wider text-faint uppercase">
            Claves vinculadas ({linkedEntries.length})
          </span>
          <button
            type="button"
            class="text-[11px] font-semibold text-accent hover:underline"
            onclick={() => {
              onClose();
              onEdit(file);
            }}
          >
            Editar vínculos
          </button>
        </div>

        {#if linkedEntries.length === 0}
          <p class="text-xs text-faint">
            Archivo independiente (sin claves vinculadas).
          </p>
        {:else}
          <div class="flex flex-wrap gap-1.5">
            {#each linkedEntries as entry (entry.id)}
              <button
                type="button"
                class="btn-glass !px-3 !py-1 text-xs"
                onclick={() => {
                  onClose();
                  onOpenEntry(entry);
                }}
              >
                <Icons name="key" size={12} className="text-accent" />
                <span>{entry.title}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      {#if file.notes && file.notes.trim()}
        <div class="glass-card space-y-1 !p-3.5">
          <div class="text-[11px] font-semibold tracking-wider text-faint uppercase">Notas</div>
          <p class="whitespace-pre-wrap break-words text-xs leading-relaxed text-muted">
            {file.notes}
          </p>
        </div>
      {/if}

      <!-- Actions Row: Export & Drive Mirror -->
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="btn-glass flex-1 text-xs"
          disabled={loadingPreview}
          onclick={handleExportCopy}
          title="Guarda una copia descifrada fuera de la bóveda"
        >
          <Icons name="download" size={14} className="text-accent" />
          <span>Guardar copia descifrada</span>
        </button>

        {#if driveEnabled && !file.drive_synced && file.has_local_blob}
          <button
            type="button"
            class="btn-glass text-xs"
            disabled={syncingDrive}
            onclick={handleSyncToDrive}
          >
            <Icons name="cloud" size={14} className={syncingDrive ? 'animate-pulse text-accent' : 'text-accent'} />
            <span>{syncingDrive ? 'Subiendo...' : 'Respaldar en Drive'}</span>
          </button>
        {/if}
      </div>
    </div>

    <!-- Footer -->
    <div class="mt-5 flex flex-wrap items-center justify-between gap-2 border-t border-subtle pt-4">
      <span class="text-[11px] text-faint">
        Actualizado {formatRelativeTime(file.updated_at)}
      </span>

      <div class="flex items-center gap-2">
        <button
          type="button"
          class="btn-danger-glass !px-3 !py-1.5 text-xs"
          onclick={() => {
            onClose();
            onDelete(file);
          }}
        >
          <Icons name="trash" size={13} />
          <span>Eliminar</span>
        </button>
        <button
          type="button"
          class="btn-primary !px-3.5 !py-1.5 text-xs"
          onclick={() => {
            onClose();
            onEdit(file);
          }}
        >
          <Icons name="edit" size={13} />
          <span>Editar</span>
        </button>
      </div>
    </div>
  </div>
</div>
