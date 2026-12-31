<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../api';
  import type { PairingPayload, TrustedPeer } from '../types';

  interface Props {
    onClose: () => void;
    onSynced: () => void;
  }

  let { onClose, onSynced }: Props = $props();

  let pairing = $state<PairingPayload | null>(null);
  let peers = $state<TrustedPeer[]>([]);
  let remoteTicket = $state('');
  let loadingPairing = $state(true);
  let syncing = $state(false);
  let copied = $state(false);
  let message = $state('');
  let error = $state('');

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
      message = `Sincronizado con ${res.peer_name} (recibidos: ${res.bytes_received} B, enviados: ${res.bytes_sent} B)`;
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

<div class="modal-backdrop" role="dialog" aria-modal="true">
  <div class="modal-card">
    <div class="modal-header">
      <h2>Sincronización P2P (QUIC)</h2>
      <button type="button" onclick={onClose}>✕</button>
    </div>

    {#if error}
      <div class="error-box">{error}</div>
    {/if}
    {#if message}
      <div class="success-box">{message}</div>
    {/if}

    <section class="sync-section">
      <h3>Tu código de este dispositivo</h3>
      <p class="hint">
        Escanea el QR o copia el código en tu otro dispositivo (PC o celular) para sincronizar directo sin servidores.
      </p>

      {#if loadingPairing}
        <p class="hint">Iniciando nodo P2P (Iroh QUIC)...</p>
      {:else if pairing}
        <div class="qr-box">
          {@html pairing.qr_svg}
        </div>
        <div class="ticket-row">
          <input readonly value={pairing.ticket} />
          <button type="button" onclick={copyTicket}>
            {copied ? 'Copiado' : 'Copiar'}
          </button>
        </div>
      {/if}
    </section>

    <section class="sync-section">
      <h3>Conectar con otro dispositivo</h3>
      <form onsubmit={handleSync}>
        <div class="field">
          <textarea
            rows="2"
            bind:value={remoteTicket}
            placeholder="Pega el código nx1:... de tu otro dispositivo"
          ></textarea>
        </div>
        <button class="primary full-btn" type="submit" disabled={syncing || !remoteTicket.trim()}>
          {syncing ? 'Sincronizando deltas cifrados...' : 'Sincronizar ahora'}
        </button>
      </form>
    </section>

    {#if peers.length > 0}
      <section class="sync-section">
        <div class="peer-header">
          <h3>Dispositivos vinculados ({peers.length})</h3>
          <button type="button" onclick={handleSyncTrusted} disabled={syncing}>
            {syncing ? 'Sincronizando...' : 'Sincronizar todos'}
          </button>
        </div>
        <ul class="peer-list">
          {#each peers as peer}
            <li>
              <strong>{peer.name}</strong>
              <span class="peer-id">{peer.node_id.slice(0, 16)}…</span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>

<style>
  .sync-section {
    margin-bottom: 18px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
  }

  .sync-section:last-child {
    border-bottom: none;
    margin-bottom: 0;
    padding-bottom: 0;
  }

  h3 {
    font-size: 14px;
    margin-bottom: 6px;
  }

  .hint {
    font-size: 12px;
    color: var(--muted);
    margin-bottom: 10px;
  }

  .qr-box {
    display: flex;
    justify-content: center;
    background: #ffffff;
    padding: 10px;
    border-radius: 10px;
    width: fit-content;
    margin: 0 auto 10px;
  }

  .ticket-row {
    display: flex;
    gap: 6px;
  }

  .full-btn {
    width: 100%;
  }

  .peer-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .peer-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .peer-list li {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    background: #0d1322;
    padding: 8px 10px;
    border-radius: 8px;
  }

  .peer-id {
    color: var(--muted);
    font-family: monospace;
  }
</style>
