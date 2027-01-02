<script lang="ts">
  import { api } from '../api';
  import { evaluatePasswordStrength } from '../utils';
  import { updateManager } from '../updater.svelte';
  import NexoLogo from './NexoLogo.svelte';
  import Icons from './Icons.svelte';

  interface Props {
    initialized: boolean;
    onUnlocked: () => Promise<void> | void;
    onOpenUrl: (url: string) => void;
  }

  let { initialized, onUnlocked, onOpenUrl }: Props = $props();

  let updateInfo = $derived(updateManager.updateInfo);
  let showUpdateBanner = $derived(updateManager.showBanner);
  let updateInstalling = $derived(updateManager.installing);
  let updateStage = $derived(updateManager.installStage);
  let updatePercent = $derived(updateManager.installPercent);
  let updateMessage = $derived(updateManager.installMessage);
  let updateError = $derived(updateManager.installError);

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
  <div class="nexo-wallpaper-layer" aria-hidden="true"></div>
  <div class="nexo-wallpaper-scrim" aria-hidden="true"></div>
  <div class="nexo-backdrop-layer" aria-hidden="true"></div>
  <div class="nexo-grain-layer" aria-hidden="true"></div>

  <!-- Subtle luminous halo behind the vault card -->
  <div
    class="pointer-events-none absolute top-1/2 left-1/2 h-[380px] w-[380px] -translate-x-1/2 -translate-y-1/2 rounded-full blur-3xl"
    style="background: radial-gradient(circle, rgba(var(--bg-glow-rgb), 0.24) 0%, rgba(var(--accent-2-rgb), 0.1) 50%, transparent 75%); opacity: var(--glow-intensity);"
    aria-hidden="true"
  ></div>

  <div class="relative z-10 w-full max-w-[432px] space-y-3">
    {#if showUpdateBanner && updateInfo}
      <div
        class="glass-panel animate-modal-in space-y-2 px-3.5 py-2.5 text-xs"
        style="border-color: rgba(var(--accent-rgb), 0.45);"
      >
        <div class="flex items-center justify-between gap-2.5">
          <div class="flex min-w-0 items-center gap-2">
            <Icons name={updateInstalling ? 'sync' : 'bell'} size={14} className="text-accent {updateInstalling ? 'animate-spin' : ''}" />
            <span class="truncate text-muted">
              {#if updateInstalling || updateStage === 'ready' || updateStage === 'done'}
                {updateMessage}
              {:else}
                Nueva versión <strong class="text-theme">v{updateInfo.latestVersion}</strong>
              {/if}
            </span>
          </div>
          <div class="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              class="btn-primary !px-2.5 !py-1 text-[11px]"
              disabled={updateInstalling}
              onclick={() => updateManager.installUpdateNow(onOpenUrl)}
            >
              {updateInstalling ? `${updatePercent}%` : 'Actualizar'}
            </button>
            {#if !updateInstalling}
              <button
                type="button"
                class="rounded-md p-1 text-faint hover:bg-subtle hover:text-theme"
                onclick={() => updateManager.dismissBanner()}
                aria-label="Ocultar aviso"
              >
                <Icons name="x" size={13} />
              </button>
            {/if}
          </div>
        </div>
        {#if updateInstalling}
          <div class="h-1.5 w-full overflow-hidden rounded-full border border-subtle bg-black/25">
            <div
              class="h-full rounded-full bg-[var(--accent)] transition-all duration-200"
              style="width: {updatePercent}%;"
            ></div>
          </div>
        {/if}
        {#if updateError}
          <div class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-rose-400/35 bg-rose-500/12 px-2.5 py-1.5 text-[11px] text-rose-300">
            <span class="min-w-0 flex-1">{updateError}</span>
            <button
              type="button"
              class="shrink-0 font-semibold text-accent underline"
              onclick={() => updateInfo && onOpenUrl(updateInfo.downloadUrl)}
            >
              Descargar APK
            </button>
          </div>
        {/if}
      </div>
    {/if}

    <div class="glass-panel animate-modal-in w-full p-6 sm:p-7">
    <!-- Brand Hero -->
    <div class="mb-6 flex flex-col items-center text-center">
      <div class="relative mb-3.5">
        <NexoLogo size={66} glow={true} />
      </div>
      <div class="flex items-center gap-2">
        <h1 class="nexo-heading text-2xl font-bold">Nexo</h1>
        <span class="accent-chip rounded-full px-2 py-0.5 text-[10px] font-semibold tracking-wider uppercase">
          Open Source
        </span>
      </div>
      <p class="mt-1 text-xs text-muted">
        Bóveda P2P cifrada de extremo a extremo · 100% sin servidores
      </p>
    </div>

    <!-- Mode Switcher (first setup only) -->
    {#if !initialized}
      <div class="mb-5 grid grid-cols-2 gap-1.5 rounded-xl border border-subtle bg-subtle p-1">
        <button
          type="button"
          class="flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-all {mode === 'normal'
            ? 'nav-item-active'
            : 'nav-item-idle'}"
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
            ? 'nav-item-active'
            : 'nav-item-idle'}"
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
        class="mb-4 flex items-start gap-2.5 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3.5 py-2.5 text-xs text-rose-300"
      >
        <span class="mt-0.5 h-2 w-2 shrink-0 rounded-full bg-rose-400"></span>
        <span>{error}</span>
      </div>
    {/if}

    <form onsubmit={handleSubmit} class="space-y-4">
      {#if mode === 'bootstrap'}
        <div>
          <label for="ticket" class="mb-1.5 block text-xs font-medium text-muted">
            Código de emparejamiento <span class="font-mono text-accent">(nx1:...)</span>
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
        <label for="master-pass" class="mb-1.5 block text-xs font-medium text-muted">
          Contraseña maestra
        </label>
        <div class="relative">
          <span class="pointer-events-none absolute top-1/2 left-4 z-10 -translate-y-1/2 text-faint">
            <Icons name="key" size={15} />
          </span>
          <input
            id="master-pass"
            type={showPassword ? 'text' : 'password'}
            bind:value={password}
            class="glass-input !pl-11 !pr-11"
            placeholder={initialized ? 'Ingresa tu contraseña maestra' : 'Mínimo 8 caracteres'}
            autocomplete={initialized ? 'current-password' : 'new-password'}
            required
          />
          <button
            type="button"
            class="absolute top-1/2 right-3 z-10 -translate-y-1/2 rounded-full p-1.5 text-faint transition-colors hover:bg-subtle hover:text-theme"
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
                    : 'bg-subtle'}"
                ></div>
              {/each}
            </div>
            <div class="flex items-center justify-between text-[11px]">
              <span class="text-faint">Fortaleza de la clave maestra</span>
              <span class="font-medium {strength.textClass}">{strength.label}</span>
            </div>
          </div>
        {/if}
      </div>

      {#if !initialized && mode === 'normal'}
        <div>
          <label for="confirm-pass" class="mb-1.5 block text-xs font-medium text-muted">
            Confirmar contraseña maestra
          </label>
          <div class="relative">
            <span class="pointer-events-none absolute top-1/2 left-4 z-10 -translate-y-1/2 text-faint">
              <Icons name="shield" size={15} />
            </span>
            <input
              id="confirm-pass"
              type={showPassword ? 'text' : 'password'}
              bind:value={confirmPassword}
              class="glass-input !pl-11 {passwordsMismatch ? '!border-rose-400/60' : ''}"
              placeholder="Repite tu contraseña maestra"
              autocomplete="new-password"
              required
            />
          </div>
          {#if passwordsMismatch}
            <p class="mt-1 text-[11px] text-rose-400">Las contraseñas aún no coinciden.</p>
          {/if}
        </div>
      {/if}

      <button class="btn-primary mt-2 w-full py-2.5 text-sm" type="submit" disabled={loading}>
        {#if loading}
          <span class="h-4 w-4 animate-spin rounded-full border-2 border-current/30 border-t-current"></span>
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
    <div class="mt-6 border-t border-subtle pt-4">
      <div class="flex flex-wrap items-center justify-center gap-1.5 text-[10px] font-medium">
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-muted">Argon2id</span>
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-muted">XChaCha20</span>
        <span class="glass-pill rounded-full px-2.5 py-0.5 text-muted">CRDT Offline</span>
        <span class="accent-chip rounded-full px-2.5 py-0.5">QUIC P2P</span>
      </div>
    </div>
  </div>
  </div>
</main>
