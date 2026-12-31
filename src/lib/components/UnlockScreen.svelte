<script lang="ts">
  import { api } from '../api';

  interface Props {
    initialized: boolean;
    onUnlocked: () => void;
  }

  let { initialized, onUnlocked }: Props = $props();

  let mode = $state<'normal' | 'bootstrap'>('normal');
  let password = $state('');
  let confirmPassword = $state('');
  let ticket = $state('');
  let loading = $state(false);
  let error = $state('');

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    error = '';

    if (mode === 'bootstrap') {
      if (!ticket.trim() || !password) {
        error = 'Ingresa el código de emparejamiento y tu contraseña maestra.';
        return;
      }
      loading = true;
      try {
        await api.bootstrapFromTicket(ticket.trim(), password);
        onUnlocked();
      } catch (err) {
        error = String(err);
      } finally {
        loading = false;
      }
      return;
    }

    if (!initialized && password !== confirmPassword) {
      error = 'Las contraseñas no coinciden.';
      return;
    }

    loading = true;
    try {
      if (initialized) {
        await api.unlockVault(password);
      } else {
        await api.createVault(password);
      }
      password = '';
      confirmPassword = '';
      onUnlocked();
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }
</script>

<main class="unlock-wrap">
  <div class="unlock-card">
    <div class="brand">
      <div class="logo">NX</div>
      <div>
        <h1>Nexo</h1>
        <p class="subtitle">Bóveda P2P cifrada · Sin VPS ni hosting</p>
      </div>
    </div>

    {#if !initialized}
      <div class="tabs">
        <button
          type="button"
          class={mode === 'normal' ? 'primary' : ''}
          onclick={() => {
            mode = 'normal';
            error = '';
          }}
        >
          Crear bóveda nueva
        </button>
        <button
          type="button"
          class={mode === 'bootstrap' ? 'primary' : ''}
          onclick={() => {
            mode = 'bootstrap';
            error = '';
          }}
        >
          Vincular dispositivo P2P
        </button>
      </div>
    {/if}

    {#if error}
      <div class="error-box">{error}</div>
    {/if}

    <form onsubmit={handleSubmit}>
      {#if mode === 'bootstrap'}
        <div class="field">
          <label for="ticket">Código de emparejamiento (nx1:...)</label>
          <textarea
            id="ticket"
            rows="3"
            bind:value={ticket}
            placeholder="Pega aquí el código generado en tu PC o celular..."
            required
          ></textarea>
        </div>
      {/if}

      <div class="field">
        <label for="master-pass">Contraseña maestra</label>
        <input
          id="master-pass"
          type="password"
          bind:value={password}
          placeholder={initialized ? 'Ingresa tu contraseña maestra' : 'Mínimo 8 caracteres'}
          autocomplete="current-password"
          required
        />
      </div>

      {#if !initialized && mode === 'normal'}
        <div class="field">
          <label for="confirm-pass">Confirmar contraseña maestra</label>
          <input
            id="confirm-pass"
            type="password"
            bind:value={confirmPassword}
            placeholder="Repite la contraseña maestra"
            required
          />
        </div>
      {/if}

      <button class="primary full-btn" type="submit" disabled={loading}>
        {#if loading}
          Derivando clave (Argon2id)...
        {:else if mode === 'bootstrap'}
          Sincronizar y desbloquear
        {:else if initialized}
          Desbloquear bóveda
        {:else}
          Crear bóveda cifrada
        {/if}
      </button>
    </form>

    <p class="footnote">
      Cifrado local XChaCha20-Poly1305 · CRDT sin conflictos · Sincronización directa QUIC
    </p>
  </div>
</main>

<style>
  .unlock-wrap {
    min-height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .unlock-card {
    width: 100%;
    max-width: 410px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 24px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 20px;
  }

  .logo {
    width: 42px;
    height: 42px;
    border-radius: 11px;
    background: linear-gradient(135deg, #38bdf8, #6366f1);
    color: #06131f;
    font-weight: 800;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
  }

  h1 {
    font-size: 20px;
    font-weight: 700;
  }

  .subtitle {
    color: var(--muted);
    font-size: 12px;
  }

  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-bottom: 16px;
  }

  .full-btn {
    width: 100%;
    padding: 10px;
    margin-top: 4px;
  }

  .footnote {
    margin-top: 16px;
    font-size: 11px;
    color: var(--muted);
    text-align: center;
  }
</style>
