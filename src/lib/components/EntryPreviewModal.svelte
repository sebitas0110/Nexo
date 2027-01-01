<script lang="ts">
  import type { VaultEntry, VaultFile } from '../types';
  import { formatBytes } from '../updater.svelte';
  import {
    evaluatePasswordStrength,
    formatDomain,
    formatRelativeTime,
    getAvatarStyle,
    getInitials,
  } from '../utils';
  import Icons from './Icons.svelte';

  interface Props {
    entry: VaultEntry;
    linkedFiles?: VaultFile[];
    onClose: () => void;
    onEdit: (entry: VaultEntry) => void;
    onDelete: (entry: VaultEntry) => void;
    onToggleFavorite: (entry: VaultEntry) => Promise<void> | void;
    onOpenUrl: (url: string) => void;
    onCopy: (text: string, label: string, keyId: string) => Promise<void> | void;
    onOpenFile?: (file: VaultFile) => void;
    onAttachFile?: (entry: VaultEntry) => void;
    copiedKey: string;
  }

  let {
    entry,
    linkedFiles = [],
    onClose,
    onEdit,
    onDelete,
    onToggleFavorite,
    onOpenUrl,
    onCopy,
    onOpenFile,
    onAttachFile,
    copiedKey,
  }: Props = $props();

  let showPassword = $state(false);

  let domain = $derived(formatDomain(entry.url));
  let avatarStyle = $derived(getAvatarStyle(entry.title + domain));
  let strength = $derived(evaluatePasswordStrength(entry.password));

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  function normalizedUrl(raw: string): string {
    const t = raw.trim();
    if (!t) return '';
    return t.includes('://') ? t : `https://${t}`;
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="preview-modal-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[490px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-5 flex items-start justify-between gap-3">
      <div class="flex min-w-0 items-center gap-3.5">
        <div
          class="flex h-12 w-12 shrink-0 items-center justify-center border text-base font-bold tracking-tight"
          style="border-radius: var(--avatar-radius); {avatarStyle}"
        >
          {getInitials(entry.title)}
        </div>
        <div class="min-w-0">
          <h2 id="preview-modal-title" class="nexo-heading truncate text-base font-bold">
            {entry.title}
          </h2>
          {#if domain}
            <button
              type="button"
              class="accent-chip mt-1 inline-flex max-w-full items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium transition-opacity hover:opacity-85"
              onclick={() => onOpenUrl(normalizedUrl(entry.url))}
              title="Abrir sitio web"
            >
              <Icons name="globe" size={11} />
              <span class="truncate">{domain}</span>
              <Icons name="external" size={10} />
            </button>
          {:else}
            <p class="mt-0.5 text-[11px] text-faint">Credencial cifrada en bóveda local</p>
          {/if}
        </div>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        <button
          type="button"
          class="rounded-lg p-2 transition-colors hover:bg-subtle {entry.favorite
            ? 'text-accent'
            : 'text-faint hover:text-accent'}"
          onclick={() => onToggleFavorite(entry)}
          title={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
          aria-label={entry.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
        >
          <Icons name={entry.favorite ? 'star-filled' : 'star'} size={17} />
        </button>
        <button
          type="button"
          class="rounded-lg p-2 text-faint transition-colors hover:bg-subtle hover:text-theme"
          onclick={onClose}
          aria-label="Cerrar previsualización"
        >
          <Icons name="x" size={18} />
        </button>
      </div>
    </div>

    <!-- Credentials Preview Fields -->
    <div class="space-y-3">
      <!-- Username -->
      <div class="glass-card space-y-1.5 !p-3.5">
        <div class="flex items-center justify-between">
          <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-wider text-faint uppercase">
            <Icons name="user" size={12} />
            <span>Usuario o correo</span>
          </span>
          {#if entry.username}
            <button
              type="button"
              class="btn-glass !px-2.5 !py-1 text-[11px] {copiedKey === `${entry.id}-prev-user`
                ? '!border-emerald-400/50 !bg-emerald-500/18 !text-emerald-300'
                : ''}"
              onclick={() => onCopy(entry.username, 'Usuario', `${entry.id}-prev-user`)}
            >
              <Icons name={copiedKey === `${entry.id}-prev-user` ? 'check' : 'copy'} size={12} />
              <span>{copiedKey === `${entry.id}-prev-user` ? 'Copiado' : 'Copiar'}</span>
            </button>
          {/if}
        </div>
        <div class="select-all break-all text-sm font-medium text-theme">
          {entry.username || 'Sin usuario registrado'}
        </div>
      </div>

      <!-- Password -->
      <div class="glass-card space-y-2 !p-3.5">
        <div class="flex items-center justify-between gap-2">
          <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-wider text-faint uppercase">
            <Icons name="key" size={12} />
            <span>Contraseña</span>
          </span>
          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="btn-glass !px-2.5 !py-1 text-[11px]"
              onclick={() => (showPassword = !showPassword)}
            >
              <Icons name={showPassword ? 'eye-off' : 'eye'} size={12} />
              <span>{showPassword ? 'Ocultar' : 'Mostrar'}</span>
            </button>
            <button
              type="button"
              class="btn-primary !px-2.5 !py-1 text-[11px] {copiedKey === `${entry.id}-prev-pass`
                ? '!border-emerald-300 !bg-emerald-400/90 !text-slate-950'
                : ''}"
              onclick={() => onCopy(entry.password, 'Contraseña', `${entry.id}-prev-pass`)}
            >
              <Icons name={copiedKey === `${entry.id}-prev-pass` ? 'check' : 'copy'} size={12} />
              <span>{copiedKey === `${entry.id}-prev-pass` ? 'Copiada' : 'Copiar'}</span>
            </button>
          </div>
        </div>

        <div class="rounded-xl border border-subtle bg-subtle px-3 py-2.5 font-mono text-sm break-all text-theme select-all">
          {#if showPassword}
            {entry.password}
          {:else}
            {'•'.repeat(Math.min(20, Math.max(8, entry.password.length)))}
          {/if}
        </div>

        {#if entry.password}
          <div class="space-y-1 pt-0.5">
            <div class="grid grid-cols-4 gap-1.5">
              {#each [1, 2, 3, 4] as step}
                <div
                  class="h-1 rounded-full transition-colors {strength.score >= step
                    ? strength.barClass
                    : 'bg-subtle'}"
                ></div>
              {/each}
            </div>
            <div class="flex items-center justify-between text-[10px]">
              <span class="text-faint">{entry.password.length} caracteres</span>
              <span class="font-medium {strength.textClass}">{strength.label}</span>
            </div>
          </div>
        {/if}
      </div>

      <!-- Tags -->
      {#if entry.tags && entry.tags.length > 0}
        <div class="flex flex-wrap items-center gap-1.5 px-0.5 pt-0.5">
          {#each entry.tags as tag}
            <span class="glass-pill inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium text-muted">
              <Icons name="tag" size={10} className="text-accent" />
              <span>{tag}</span>
            </span>
          {/each}
        </div>
      {/if}

      <!-- Bidirectional Linked Encrypted Files -->
      <div class="glass-card space-y-2 !p-3.5">
        <div class="flex items-center justify-between gap-2">
          <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-wider text-faint uppercase">
            <Icons name="paperclip" size={12} />
            <span>Archivos vinculados ({linkedFiles.length})</span>
          </span>
          {#if onAttachFile}
            <button
              type="button"
              class="text-[11px] font-semibold text-accent hover:underline"
              onclick={() => {
                onClose();
                onAttachFile?.(entry);
              }}
            >
              + Subir y vincular
            </button>
          {/if}
        </div>

        {#if linkedFiles.length === 0}
          <p class="text-[11px] text-faint">
            Sin archivos vinculados. Puedes enlazar archivos existentes al editar o subir uno nuevo.
          </p>
        {:else}
          <div class="flex flex-wrap gap-1.5">
            {#each linkedFiles as file (file.id)}
              <button
                type="button"
                class="btn-glass !px-2.5 !py-1 text-xs"
                onclick={() => {
                  onClose();
                  onOpenFile?.(file);
                }}
              >
                <Icons name={file.mime_type.startsWith('image/') ? 'image' : 'file'} size={12} className="text-accent" />
                <span class="max-w-[170px] truncate">{file.name}</span>
                <span class="font-mono text-[10px] text-faint">
                  {formatBytes(file.size_bytes) || `${file.size_bytes}B`}
                </span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Notes -->
      {#if entry.notes && entry.notes.trim()}
        <div class="glass-card space-y-1 !p-3.5">
          <div class="text-[11px] font-semibold tracking-wider text-faint uppercase">Notas</div>
          <p class="whitespace-pre-wrap break-words text-xs leading-relaxed text-muted select-text">
            {entry.notes}
          </p>
        </div>
      {/if}
    </div>

    <!-- Footer Metadata & Actions -->
    <div class="mt-5 flex flex-wrap items-center justify-between gap-2 border-t border-subtle pt-4">
      <span class="text-[11px] text-faint">
        Actualizada {formatRelativeTime(entry.updated_at)}
      </span>

      <div class="flex items-center gap-2">
        <button
          type="button"
          class="btn-danger-glass !px-3 !py-1.5 text-xs"
          onclick={() => {
            onClose();
            onDelete(entry);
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
            onEdit(entry);
          }}
        >
          <Icons name="edit" size={13} />
          <span>Editar</span>
        </button>
      </div>
    </div>
  </div>
</div>
