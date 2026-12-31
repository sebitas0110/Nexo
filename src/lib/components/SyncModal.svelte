<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../api';
  import type { PairingPayload, TrustedPeer } from '../types';
  import { formatRelativeTime } from '../utils';
  import Icons from './Icons.svelte';

  interface Props {
    onClose: () => void;
    onSynced: () => void;
  }

  let { onClose, onSynced }: Props = $props();

  let activeTab = $state<'qr' | 'connect'>('qr');
  let pairing = $state<PairingPayload | null>(null);
  let peers = $state<TrustedPeer[]>([]);
  let remoteTicket = $state('');
  let loadingPairing = $state(true);
  let syncing = $state(false);
  let copied = $state(false);
  let message = $state('');
  let error = $state('');

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  onMount(async () => {
    try {
      const [p, list] = await Promise.all([api.getPairingPayload(), api.listPeers()]);
      pairing = p;
      peers = list;
    } catch (err) {
      error = String(err);
    } finally {
      loadingPairing = false;
    }
  });

  async function copyTicket() {
    if (!pairing) return;
    await navigator.clipboard.writeText(pairing.ticket);
    copied = true;
    setTimeout(() => (copied = false), 1800);
  }

  async function handleSyncTrusted() {
    syncing = true;
    error = '';
    message = '';
    try {
      const count = await api.syncTrustedPeers();
      message =
        count > 0
          ? `Sincronizado automáticamente con ${count} dispositivo(s).`
          : 'No se encontró ningún dispositivo vinculado en línea en este momento.';
      peers = await api.listPeers();
      onSynced();
    } catch (err) {
      error = String(err);
    } finally {
      syncing = false;
    }
  }

  async function handleSync(e: SubmitEvent) {
    e.preventDefault();
    if (!remoteTicket.trim()) return;
    syncing = true;
    error = '';
    message = '';
    try {
      const res = await api.syncWithTicket(remoteTicket.trim());
      message = `Sincronizado con ${res.peer_name} (recibidos: ${res.bytes_received} B · enviados: ${res.bytes_sent} B)`;
      remoteTicket = '';
      peers = await api.listPeers();
      onSynced();
    } catch (err) {
      error = String(err);
    } finally {
      syncing = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="glass-backdrop fixed inset-0 z-50 flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="sync-modal-title"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="glass-modal animate-modal-in max-h-[90vh] w-full max-w-[510px] overflow-y-auto rounded-2xl p-6">
    <!-- Header -->
    <div class="mb-4 flex items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl border border-indigo-400/30 bg-indigo-500/15 text-indigo-300">
          <Icons name="sync" size={17} />
        </div>
        <div>
          <h2 id="sync-modal-title" class="text-base font-semibold text-white">
            Sincronización P2P directa
          </h2>
          <p class="text-[11px] text-slate-400">
            QUIC + TLS 1.3 + CRDT · Sin servidores intermedios
          </p>
        </div>
      </div>
      <button
        type="button"
        class="rounded-lg p-1.5 text-slate-400 transition-colors hover:bg-white/10 hover:text-white"
        onclick={onClose}
        aria-label="Cerrar"
      >
        <Icons name="x" size={18} />
      </button>
    </div>

    <!-- Segmented Tabs -->
    <div class="mb-5 grid grid-cols-2 gap-1.5 rounded-xl border border-white/10 bg-slate-950/50 p-1">
      <button
        type="button"
        class="flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-all {activeTab === 'qr'
          ? 'bg-gradient-to-r from-sky-400/25 to-indigo-500/25 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] ring-1 ring-sky-400/35'
          : 'text-slate-400 hover:text-slate-200'}"
        onclick={() => (activeTab = 'qr')}
      >
        <Icons name="qr" size={14} />
        <span>Este dispositivo</span>
      </button>
      <button
        type="button"
        class="flex items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-semibold transition-all {activeTab === 'connect'
          ? 'bg-gradient-to-r from-sky-400/25 to-indigo-500/25 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] ring-1 ring-sky-400/35'
          : 'text-slate-400 hover:text-slate-200'}"
        onclick={() => (activeTab = 'connect')}
      >
        <Icons name="device" size={14} />
        <span>Vincular</span>
        {#if peers.length > 0}
          <span class="rounded-full bg-sky-400/20 px-1.5 py-0.2 text-[10px] text-sky-300">
            {peers.length}
          </span>
        {/if}
      </button>
    </div>

    {#if error}
      <div
        role="alert"
        class="mb-4 rounded-xl border border-rose-400/35 bg-rose-500/12 px-3.5 py-2.5 text-xs text-rose-200"
      >
        {error}
      </div>
    {/if}
    {#if message}
      <div
        class="mb-4 flex items-center gap-2 rounded-xl border border-emerald-400/35 bg-emerald-500/12 px-3.5 py-2.5 text-xs text-emerald-200"
      >
        <Icons name="check" size={14} className="text-emerald-300" />
        <span>{message}</span>
      </div>
    {/if}

    {#if activeTab === 'qr'}
      <section class="space-y-4">
        <p class="text-xs text-slate-300">
          Escanea este QR o copia el ticket en tu otro dispositivo (PC o celular) para sincronizar deltas cifrados directamente.
        </p>

        {#if loadingPairing}
          <div class="flex flex-col items-center justify-center gap-3 rounded-2xl border border-white/10 bg-white/[0.03] py-12 text-xs text-slate-400">
            <span class="h-6 w-6 animate-spin rounded-full border-2 border-sky-400/25 border-t-sky-400"></span>
            <span>Iniciando nodo P2P (Iroh QUIC)...</span>
          </div>
        {:else if pairing}
          <!-- Luminous Glass QR Frame -->
          <div class="flex flex-col items-center rounded-2xl border border-white/10 bg-white/[0.04] p-5">
            <div class="rounded-2xl bg-white p-3 shadow-[0_0_32px_rgba(56,189,248,0.22)]">
              <div class="qr-svg-wrap">{@html pairing.qr_svg}</div>
            </div>
            <div class="mt-3.5 flex flex-wrap items-center justify-center gap-2 text-[11px]">
              <span class="glass-pill inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-slate-200">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]"></span>
                {pairing.device_name}
              </span>
              <span class="glass-pill rounded-full px-2.5 py-1 font-mono text-slate-400">
                {pairing.node_id.slice(0, 14)}…
              </span>
            </div>
          </div>

          <!-- Ticket Copy Box -->
          <div>
            <label for="local-ticket" class="mb-1.5 block text-xs font-medium text-slate-300">
              Ticket de emparejamiento
            </label>
            <div class="flex gap-2">
              <input
                id="local-ticket"
                readonly
                value={pairing.ticket}
                class="glass-input font-mono text-xs text-sky-200/90"
              />
              <button
                type="button"
                class="btn-glass shrink-0 text-xs {copied ? '!border-emerald-400/45 !bg-emerald-500/15 !text-emerald-200' : ''}"
                onclick={copyTicket}
              >
                <Icons name={copied ? 'check' : 'copy'} size={14} />
                <span>{copied ? 'Copiado' : 'Copiar'}</span>
              </button>
            </div>
          </div>
        {/if}
      </section>
    {:else}
      <div class="space-y-5">
        <!-- Connect to Remote Peer -->
        <section>
          <h3 class="mb-1.5 text-xs font-semibold tracking-wide text-slate-200 uppercase">
            Emparejar con otro dispositivo
          </h3>
          <p class="mb-3 text-xs text-slate-400">
            Pega el código <span class="font-mono text-sky-300">nx1:...</span> generado en tu PC o celular.
          </p>
          <form onsubmit={handleSync} class="space-y-3">
            <textarea
              rows="2"
              bind:value={remoteTicket}
              class="glass-input resize-none font-mono text-xs"
              placeholder="nx1:..."
            ></textarea>
            <button
              class="btn-primary w-full py-2.5 text-xs"
              type="submit"
              disabled={syncing || !remoteTicket.trim()}
            >
              {#if syncing}
                <span class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-slate-900/30 border-t-slate-950"></span>
                <span>Sincronizando deltas cifrados...</span>
              {:else}
                <Icons name="sync" size={14} />
                <span>Conectar y sincronizar ahora</span>
              {/if}
            </button>
          </form>
        </section>

        <!-- Trusted Peers List -->
        <section class="border-t border-white/10 pt-4">
          <div class="mb-3 flex items-center justify-between gap-2">
            <h3 class="text-xs font-semibold tracking-wide text-slate-200 uppercase">
              Dispositivos vinculados ({peers.length})
            </h3>
            {#if peers.length > 0}
              <button
                type="button"
                class="btn-glass !px-2.5 !py-1.5 text-[11px]"
                onclick={handleSyncTrusted}
                disabled={syncing}
              >
                <Icons name="sync" size={12} className={syncing ? 'animate-spin' : ''} />
                <span>{syncing ? 'Sincronizando...' : 'Sincronizar todos'}</span>
              </button>
            {/if}
          </div>

          {#if peers.length === 0}
            <div class="rounded-xl border border-dashed border-white/12 bg-white/[0.02] px-4 py-6 text-center text-xs text-slate-400">
              Aún no has vinculado otros dispositivos. Empareja tu celular o PC usando un código QR o ticket.
            </div>
          {:else}
            <ul class="space-y-2">
              {#each peers as peer (peer.node_id)}
                <li class="flex items-center justify-between gap-3 rounded-xl border border-white/10 bg-slate-950/45 px-3.5 py-2.5">
                  <div class="flex min-w-0 items-center gap-2.5">
                    <div class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-sky-400/20 bg-sky-400/10 text-sky-300">
                      <Icons name="device" size={15} />
                    </div>
                    <div class="min-w-0">
                      <div class="truncate text-xs font-semibold text-slate-100">{peer.name}</div>
                      <div class="font-mono text-[11px] text-slate-400">
                        {peer.node_id.slice(0, 18)}…
                      </div>
                    </div>
                  </div>
                  <span class="shrink-0 rounded-full border border-white/8 bg-white/5 px-2 py-0.5 text-[10px] text-slate-300">
                    {formatRelativeTime(peer.last_sync_at)}
                  </span>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      </div>
    {/if}
  </div>
</div>

<style>
  .qr-svg-wrap :global(svg) {
    display: block;
    width: 184px;
    height: 184px;
  }
</style>
