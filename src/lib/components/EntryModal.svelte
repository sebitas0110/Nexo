<script lang="ts">
  import { api } from '../api';
  import type { VaultEntry } from '../types';

  interface Props {
    entry: VaultEntry | null;
    onClose: () => void;
    onSaved: () => void;
  }

  let { entry, onClose, onSaved }: Props = $props();

  let title = $state('');
  let url = $state('');
  let username = $state('');
  let password = $state('');
  let notes = $state('');
  let favorite = $state(false);
  let showPassword = $state(false);
  let saving = $state(false);
  let error = $state('');

  $effect(() => {
    title = entry?.title ?? '';
    url = entry?.url ?? '';
    username = entry?.username ?? '';
    password = entry?.password ?? '';
    notes = entry?.notes ?? '';
    favorite = entry?.favorite ?? false;
  });

  async function handleGenerate() {
    password = await api.generatePassword(20);
    showPassword = true;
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
        tags: entry?.tags ?? [],
        favorite,
      };
      if (entry) {
        await api.updateEntry({ id: entry.id, ...payload });
      } else {
        await api.createEntry(payload);
      }
      onSaved();
    } catch (err) {
      error = String(err);
    } finally {
      saving = false;
    }
  }
</script>

<div class="modal-backdrop" role="dialog" aria-modal="true">
  <div class="modal-card">
    <div class="modal-header">
      <h2>{entry ? 'Editar contraseña' : 'Nueva contraseña'}</h2>
      <button type="button" onclick={onClose}>✕</button>
    </div>

    {#if error}
      <div class="error-box">{error}</div>
    {/if}

    <form onsubmit={handleSave}>
      <div class="field">
        <label for="e-title">Sitio o aplicación</label>
        <input id="e-title" bind:value={title} placeholder="Ej. GitHub, Gmail, Banco..." required />
      </div>

      <div class="field">
        <label for="e-url">Página web (URL)</label>
        <input id="e-url" bind:value={url} placeholder="https://github.com" />
      </div>

      <div class="field">
        <label for="e-user">Usuario o correo</label>
        <input id="e-user" bind:value={username} placeholder="tu@correo.com" />
      </div>

      <div class="field">
        <label for="e-pass">Contraseña</label>
        <div class="pass-row">
          <input
            id="e-pass"
            type={showPassword ? 'text' : 'password'}
            bind:value={password}
            placeholder="Contraseña"
            required
          />
          <button type="button" onclick={() => (showPassword = !showPassword)}>
            {showPassword ? 'Ocultar' : 'Ver'}
          </button>
          <button type="button" onclick={handleGenerate} title="Generar contraseña segura">
            Generar
          </button>
        </div>
      </div>

      <div class="field">
        <label for="e-notes">Notas</label>
        <textarea id="e-notes" rows="2" bind:value={notes} placeholder="Notas opcionales..."></textarea>
      </div>

      <label class="fav-check">
        <input type="checkbox" bind:checked={favorite} />
        Marcar como favorita
      </label>

      <div class="actions">
        <button type="button" onclick={onClose}>Cancelar</button>
        <button class="primary" type="submit" disabled={saving}>
          {saving ? 'Guardando...' : 'Guardar'}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
  .pass-row {
    display: flex;
    gap: 6px;
  }

  .fav-check {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text);
    font-size: 13px;
    margin: 10px 0 16px;
    cursor: pointer;
  }

  .fav-check input {
    width: auto;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
