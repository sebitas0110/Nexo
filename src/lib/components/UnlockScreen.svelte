<script lang="ts">
  import { api } from '../api';
  import { evaluatePasswordStrength } from '../utils';
  import NexoLogo from './NexoLogo.svelte';
  import Icons from './Icons.svelte';

  interface Props {
    initialized: boolean;
    onUnlocked: () => Promise<void> | void;
  }

  let { initialized, onUnlocked }: Props = $props();

  let mode = $state<'normal' | 'bootstrap'>('normal');
  let password = $state('');
  let confirmPassword = $state('');
  let ticket = $state('');
  let showPassword = $state(false);
  let loading = $state(false);
  let error = $state('');

  let strength = $derived(evaluatePasswordStrength(password));
  let showStrength = $derived(!initialized && mode === 'normal' && password.length > 0);
  let passwordsMismatch = $derived(
    !initialized && mode === 'normal' && confirmPassword.length > 0 && password !== confirmPassword
  );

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
        await onUnlocked();
      } catch (err) {
        error = String(err);
      } finally {
        loading = false;
      }
      return;
    }

    if (!initialized && password.length < 8) {
      error = 'La contraseña maestra debe tener al menos 8 caracteres.';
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
      await onUnlocked();
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }
</script>

<main class="nexo-canvas safe-screen relative flex min-h-full items-center justify-center px-4">
  <!-- Subtle luminous halo behind the vault card -->
  <div
    class="pointer-events-none absolute top-1/2 left-1/2 h-[360px] w-[360px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-gradient-to-tr from-sky-500/18 via-cyan-400/10 to-indigo-500/20 blur-3xl"
    aria-hidden="true"
  ></div>

  <div class="glass-panel animate-modal-in relative z-10 w-full max-w-[430px] rounded-3xl p-6 sm:p-7">
    <!-- Brand Hero -->
    <div class="mb-6 flex flex-col items-center text-center">
      <div class="relative mb-3.5">
        <NexoLogo size={64} glow={true} />
      </div>
      <div class="flex items-center gap-2">
        <h1 class="text-2xl font-bold tracking-tight text-white">Nexo</h1>
        <span class="glass-pill rounded-full px-2 py-0.5 text-[10px] font-semibold tracking-wider text-sky-300 uppercase">
          Open Source
        </span>
      </div>
      <p class="mt-1 text-xs text-slate-400">
        Bóveda P2P cifrada de extremo a extremo · 100% sin servidores
      </p>
    </div>

    <!-- Mode Switcher (first setup only) -->
    {#if !initialized}
      <div class="mb-5 grid grid-cols-2 gap-1.5 rounded-xl border border-white/10 bg-slate-950/50 p-1">
        <button
          type="button"
          class="flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-all {mode === 'normal'
            ? 'bg-gradient-to-r from-sky-400/25 to-indigo-500/25 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] ring-1 ring-sky-400/35'
            : 'text-slate-400 hover:text-slate-200'}"
          onclick={() => {
            mode = 'normal';
            error = '';
          }}
        >
          <Icons name="shield" size={14} />
          <span>Nueva bóveda</span>
        </button>
        <button
          type="button"
          class="flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-all {mode === 'bootstrap'
            ? 'bg-gradient-to-r from-sky-400/25 to-indigo-500/25 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] ring-1 ring-sky-400/35'
            : 'text-slate-400 hover:text-slate-200'}"
          onclick={() => {
            mode = 'bootstrap';
            error = '';
          }}
        >
          <Icons name="link" size={14} />
          <span>Vincular P2P</span>
        </button>
      </div>
    {/if}

    {#if error}
      <div
        role="alert"
        class="mb-4 flex items-start gap-2.5 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3.5 py-2.5 text-xs text-rose-200"
      >
        <span class="mt-0.5 h-2 w-2 shrink-0 rounded-full bg-rose-400"></span>
        <span>{error}</span>
      </div>
    {/if}

    <form onsubmit={handleSubmit} class="space-y-4">
      {#if mode === 'bootstrap'}
        <div>
          <label for="ticket" class="mb-1.5 block text-xs font-medium text-slate-300">
            Código de emparejamiento <span class="font-mono text-sky-300/90">(nx1:...)</span>
          </label>
          <textarea
            id="ticket"
            rows="3"
            bind:value={ticket}
            class="glass-input resize-none font-mono text-xs"
            placeholder="Pega aquí el código generado en tu PC o celular..."
            required
          ></textarea>
        </div>
      {/if}

      <div>
        <label for="master-pass" class="mb-1.5 block text-xs font-medium text-slate-300">
          Contraseña maestra
        </label>
        <div class="relative">
          <span class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-slate-400">
            <Icons name="key" size={15} />
          </span>
          <input
            id="master-pass"
            type={showPassword ? 'text' : 'password'}
            bind:value={password}
            class="glass-input !pl-10 !pr-11"
            placeholder={initialized ? 'Ingresa tu contraseña maestra' : 'Mínimo 8 caracteres'}
            autocomplete={initialized ? 'current-password' : 'new-password'}
            required
          />
          <button
            type="button"
            class="absolute top-1/2 right-2 -translate-y-1/2 rounded-lg p-1.5 text-slate-400 transition-colors hover:bg-white/8 hover:text-slate-100"
            onclick={() => (showPassword = !showPassword)}
            aria-label={showPassword ? 'Ocultar contraseña' : 'Mostrar contraseña'}
          >
            <Icons name={showPassword ? 'eye-off' : 'eye'} size={15} />
          </button>
        </div>

        {#if showStrength}
          <div class="mt-2 space-y-1">
            <div class="grid grid-cols-4 gap-1.5">
              {#each [1, 2, 3, 4] as step}
                <div
                  class="h-1 rounded-full transition-colors {strength.score >= step
                    ? strength.barClass
                    : 'bg-white/10'}"
                ></div>
              {/each}
            </div>
            <div class="flex items-center justify-between text-[11px]">
              <span class="text-slate-400">Fortaleza de la clave maestra</span>
              <span class="font-medium {strength.textClass}">{strength.label}</span>
            </div>
          </div>
        {/if}
      </div>

      {#if !initialized && mode === 'normal'}
        <div>
          <label for="confirm-pass" class="mb-1.5 block text-xs font-medium text-slate-300">
            Confirmar contraseña maestra
          </label>
          <div class="relative">
            <span class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-slate-400">
              <Icons name="shield" size={15} />
            </span>
            <input
              id="confirm-pass"
              type={showPassword ? 'text' : 'password'}
              bind:value={confirmPassword}
              class="glass-input !pl-10 {passwordsMismatch ? '!border-rose-400/60' : ''}"
              placeholder="Repite tu contraseña maestra"
              autocomplete="new-password"
              required
            />
          </div>
          {#if passwordsMismatch}
            <p class="mt-1 text-[11px] text-rose-300">Las contraseñas aún no coinciden.</p>
          {/if}
        </div>
      {/if}

      <button class="btn-primary mt-2 w-full py-2.5 text-sm" type="submit" disabled={loading}>
        {#if loading}
          <span class="h-4 w-4 animate-spin rounded-full border-2 border-slate-900/30 border-t-slate-950"></span>
          <span>Derivando clave (Argon2id)...</span>
        {:else if mode === 'bootstrap'}
          <Icons name="sync" size={16} />
          <span>Sincronizar y desbloquear</span>
        {:else if initialized}
          <Icons name="unlock" size={16} />
          <span>Desbloquear bóveda</span>
        {:else}
          <Icons name="shield" size={16} />
          <span>Crear bóveda cifrada</span>
        {/if}
      </button>
    </form>

    <!-- Cryptographic Trust Badges -->
    <div class="mt-6 border-t border-white/8 pt-4">
      <div class="flex flex-wrap items-center justify-center gap-1.5 text-[10px] font-medium text-slate-400">
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-slate-300">Argon2id</span>
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-slate-300">XChaCha20</span>
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-slate-300">CRDT Offline</span>
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-sky-300/90">QUIC P2P</span>
      </div>
    </div>
  </div>
</main>
