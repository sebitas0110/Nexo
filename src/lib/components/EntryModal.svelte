<script lang="ts">
  import { api } from '../api';
  import type { VaultEntry, VaultFile } from '../types';
  import { evaluatePasswordStrength } from '../utils';
  import { tagManager } from '../tags.svelte';
  import Icons from './Icons.svelte';

  interface Props {
    entry: VaultEntry | null;
    allEntries: VaultEntry[];
    allFiles?: VaultFile[];
    onClose: () => void;
    onSaved: () => void;
    onManageTags: () => void;
  }

  let { entry, allEntries, allFiles = [], onClose, onSaved, onManageTags }: Props = $props();

  let title = $state('');
  let url = $state('');
  let username = $state('');
  let password = $state('');
  let selectedTags = $state<string[]>([]);
  let selectedFileIds = $state<string[]>([]);
  let notes = $state('');
  let favorite = $state(false);
  let showPassword = $state(false);
  let copiedPass = $state(false);
  let saving = $state(false);
  let error = $state('');

  $effect(() => {
    title = entry?.title ?? '';
    url = entry?.url ?? '';
    username = entry?.username ?? '';
    password = entry?.password ?? '';
    selectedTags = entry?.tags ? [...entry.tags] : [];
    selectedFileIds = entry
      ? allFiles.filter((f) => f.linked_entry_ids?.includes(entry.id)).map((f) => f.id)
      : [];
    notes = entry?.notes ?? '';
    favorite = entry?.favorite ?? false;
  });

  function toggleLinkedFile(fileId: string) {
    if (selectedFileIds.includes(fileId)) {
      selectedFileIds = selectedFileIds.filter((id) => id !== fileId);
    } else {
      selectedFileIds = [...selectedFileIds, fileId];
    }
  }

  let availableTags = $derived.by(() => {
    const base = tagManager.getAvailableTags(allEntries);
    const merged = new Map<string, string>();
    for (const t of base) merged.set(t.toLowerCase(), t);
    for (const t of selectedTags) {
      if (!merged.has(t.toLowerCase())) merged.set(t.toLowerCase(), t);
    }
    return Array.from(merged.values()).sort((a, b) => a.localeCompare(b, 'es'));
  });

  let strength = $derived(evaluatePasswordStrength(password));

  function isTagSelected(tag: string): boolean {
    return selectedTags.some((t) => t.toLowerCase() === tag.toLowerCase());
  }

  function toggleTag(tag: string) {
    if (isTagSelected(tag)) {
      selectedTags = selectedTags.filter((t) => t.toLowerCase() !== tag.toLowerCase());
    } else {
      selectedTags = [...selectedTags, tag];
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  async function handleGenerate() {
    password = await api.generatePassword(20);
    showPassword = true;
  }

  async function copyGenerated() {
    if (!password) return;
    await navigator.clipboard.writeText(password);
    copiedPass = true;
    setTimeout(() => (copiedPass = false), 1500);
  }

  async function handleSave(e: SubmitEvent) {
    e.preventDefault();
    if (!title.trim()) {
      error = 'El título es obligatorio.';
      return;
    }
    saving = true;
    error = '';
    try {
      const payload = {
        title: title.trim(),
        url: url.trim(),
        username: username.trim(),
        password,
        notes: notes.trim(),
        tags: Array.from(new Set(selectedTags)),
        favorite,
      };
      const savedEntry = entry
        ? await api.updateEntry({ id: entry.id, ...payload })
        : await api.createEntry(payload);

      if (allFiles.length > 0) {
        await api.setEntryLinkedFiles(savedEntry.id, selectedFileIds);
      }
      onSaved();
    } catch (err) {
      error = String(err);
    } finally {
      saving = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="entry-modal-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[500px] overflow-y-auto p-6">
    <!-- Header -->
    <div class="mb-5 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <div class="accent-chip flex h-9 w-9 items-center justify-center rounded-xl">
          <Icons name="key" size={17} />
        </div>
        <div>
          <h2 id="entry-modal-title" class="nexo-heading text-base font-semibold">
            {entry ? 'Editar credencial' : 'Nueva credencial'}
          </h2>
          <p class="text-[11px] text-faint">
            Se cifra localmente antes de guardarse en tu bóveda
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

    <form onsubmit={handleSave} class="space-y-3.5">
      <div>
        <label for="e-title" class="mb-1.5 block text-xs font-medium text-muted">
          Sitio o aplicación
        </label>
        <input
          id="e-title"
          class="glass-input"
          bind:value={title}
          placeholder="Ej. GitHub, Gmail, Banco..."
          required
        />
      </div>

      <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
        <div>
          <label for="e-user" class="mb-1.5 block text-xs font-medium text-muted">
            Usuario o correo
          </label>
          <div class="relative">
            <span class="pointer-events-none absolute top-1/2 left-3.5 z-10 -translate-y-1/2 text-faint">
              <Icons name="user" size={14} />
            </span>
            <input
              id="e-user"
              class="glass-input !pl-10"
              bind:value={username}
              placeholder="tu@correo.com"
            />
          </div>
        </div>

        <div>
          <label for="e-url" class="mb-1.5 block text-xs font-medium text-muted">
            Página web (URL)
          </label>
          <div class="relative">
            <span class="pointer-events-none absolute top-1/2 left-3.5 z-10 -translate-y-1/2 text-faint">
              <Icons name="globe" size={14} />
            </span>
            <input
              id="e-url"
              class="glass-input !pl-10"
              bind:value={url}
              placeholder="https://github.com"
            />
          </div>
        </div>
      </div>

      <div>
        <div class="mb-1.5 flex items-center justify-between">
          <label for="e-pass" class="text-xs font-medium text-muted">Contraseña</label>
          <button
            type="button"
            class="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium text-accent transition-colors hover:bg-subtle"
            onclick={handleGenerate}
            title="Generar contraseña aleatoria segura de 20 caracteres"
          >
            <Icons name="sparkles" size={12} />
            <span>Generar segura</span>
          </button>
        </div>

        <div class="flex gap-2">
          <div class="relative flex-1">
            <input
              id="e-pass"
              type={showPassword ? 'text' : 'password'}
              bind:value={password}
              class="glass-input !pr-20 font-mono text-[13px]"
              placeholder="Contraseña"
              required
            />
            <div class="absolute top-1/2 right-2.5 z-10 flex -translate-y-1/2 items-center gap-0.5">
              <button
                type="button"
                class="rounded-md p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
                onclick={() => (showPassword = !showPassword)}
                aria-label={showPassword ? 'Ocultar contraseña' : 'Ver contraseña'}
                title={showPassword ? 'Ocultar' : 'Mostrar'}
              >
                <Icons name={showPassword ? 'eye-off' : 'eye'} size={14} />
              </button>
              {#if password}
                <button
                  type="button"
                  class="rounded-md p-1.5 text-faint transition-colors hover:bg-subtle hover:text-emerald-400"
                  onclick={copyGenerated}
                  aria-label="Copiar contraseña"
                  title="Copiar"
                >
                  <Icons name={copiedPass ? 'check' : 'copy'} size={14} />
                </button>
              {/if}
            </div>
          </div>
        </div>

        {#if password}
          <div class="mt-2 space-y-1">
            <div class="grid grid-cols-4 gap-1.5">
              {#each [1, 2, 3, 4] as step}
                <div
                  class="h-1 rounded-full transition-colors {strength.score >= step
                    ? strength.barClass
                    : 'bg-subtle'}"
                ></div>
              {/each}
            </div>
            <div class="flex items-center justify-between text-[11px]">
              <span class="text-faint">{password.length} caracteres</span>
              <span class="font-medium {strength.textClass}">{strength.label}</span>
            </div>
          </div>
        {/if}
      </div>

      <!-- Tag List Picker (replaces free-text input) -->
      <div>
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted">
            Etiquetas
            {#if selectedTags.length > 0}
              <span class="ml-1 font-mono text-[10px] text-accent">
                ({selectedTags.length} {selectedTags.length === 1 ? 'seleccionada' : 'seleccionadas'})
              </span>
            {/if}
          </span>
          <button
            type="button"
            class="inline-flex items-center gap-1 text-[11px] font-medium text-accent hover:underline"
            onclick={onManageTags}
          >
            <Icons name="settings" size={11} />
            <span>Editar etiquetas</span>
          </button>
        </div>

        {#if availableTags.length === 0}
          <div class="rounded-xl border border-dashed border-subtle bg-subtle px-3 py-3 text-center text-[11px] text-faint">
            No tienes etiquetas creadas. Pulsa <strong>Editar etiquetas</strong> para crear tu lista en Configuración.
          </div>
        {:else}
          <div class="flex max-h-32 flex-wrap gap-1.5 overflow-y-auto rounded-xl border border-subtle bg-subtle p-2.5">
            {#each availableTags as tag (tag)}
              {@const active = isTagSelected(tag)}
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium transition-all {active
                  ? 'nav-item-active'
                  : 'glass-pill text-muted hover:text-theme'}"
                onclick={() => toggleTag(tag)}
              >
                <Icons name={active ? 'check' : 'tag'} size={11} className={active ? 'text-accent' : 'text-faint'} />
                <span>{tag}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      {#if allFiles.length > 0}
        <div>
          <div class="mb-1.5 flex items-center justify-between gap-2">
            <span class="text-xs font-medium text-muted">
              Archivos vinculados ({selectedFileIds.length})
            </span>
            <span class="text-[10px] text-faint">Reutiliza archivos sin duplicarlos</span>
          </div>
          <div class="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto rounded-xl border border-subtle bg-subtle p-2.5">
            {#each allFiles as file (file.id)}
              {@const linked = selectedFileIds.includes(file.id)}
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium transition-all {linked
                  ? 'nav-item-active'
                  : 'glass-pill text-muted hover:text-theme'}"
                onclick={() => toggleLinkedFile(file.id)}
              >
                <Icons name={linked ? 'check' : 'paperclip'} size={10} className={linked ? 'text-accent' : ''} />
                <span class="max-w-[160px] truncate">{file.name}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div>
        <label for="e-notes" class="mb-1.5 block text-xs font-medium text-muted">
          Notas <span class="text-faint">(opcional)</span>
        </label>
        <textarea
          id="e-notes"
          rows="2"
          class="glass-input resize-none"
          bind:value={notes}
          placeholder="Códigos de recuperación, preguntas de seguridad..."
        ></textarea>
      </div>

      <div class="flex items-center justify-between pt-1">
        <button
          type="button"
          class="inline-flex items-center gap-2 rounded-xl px-3 py-2 text-xs font-medium transition-all {favorite
            ? 'nav-item-active'
            : 'glass-pill text-muted hover:text-theme'}"
          onclick={() => (favorite = !favorite)}
        >
          <Icons name={favorite ? 'star-filled' : 'star'} size={14} className={favorite ? 'text-accent' : ''} />
          <span>{favorite ? 'En favoritas' : 'Marcar favorita'}</span>
        </button>

        <div class="flex items-center gap-2">
          <button type="button" class="btn-glass text-xs" onclick={onClose}>
            Cancelar
          </button>
          <button class="btn-primary text-xs" type="submit" disabled={saving}>
            {#if saving}
              <span class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-current/30 border-t-current"></span>
              <span>Guardando...</span>
            {:else}
              <Icons name="check" size={14} />
              <span>Guardar</span>
            {/if}
          </button>
        </div>
      </div>
    </form>
  </div>
</div>
