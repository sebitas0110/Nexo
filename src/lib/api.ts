import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  NewEntry,
  PairingPayload,
  SyncResult,
  TrustedPeer,
  UpdateEntry,
  VaultEntry,
  VaultStateInfo,
  VaultSummary,
} from './types';

function detectTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const isWebPreview = !detectTauriRuntime();

export interface UpdateProgressPayload {
  stage: 'downloading' | 'installing' | 'ready' | 'done' | 'error';
  percent: number;
  downloaded: number;
  total: number;
  message: string;
}

export interface InstallUpdateOutcome {
  action: 'restarting' | 'android_install' | 'downloaded' | 'simulated';
  file_path: string;
  message: string;
}

const previewUpdateListeners = new Set<(p: UpdateProgressPayload) => void>();

// ============================================================================
// Lightweight In-Memory Demo Backend (ONLY active in web browser previews)
// ============================================================================
const nowSec = () => Math.floor(Date.now() / 1000);

let previewUnlocked = true;
let previewEntries: VaultEntry[] = [
  {
    id: 'demo-1',
    title: 'GitHub',
    url: 'https://github.com',
    username: 'sebitas0110',
    password: 'Nx!9kP#4vR2@mQ8zL5wT',
    notes: 'Cuenta principal de repositorios Nexo',
    tags: ['Dev', 'OpenSource'],
    favorite: true,
    created_at: nowSec() - 86400 * 14,
    updated_at: nowSec() - 3600,
    deleted: false,
  },
  {
    id: 'demo-2',
    title: 'Correo Personal',
    url: 'https://mail.proton.me',
    username: 'usuario@proton.me',
    password: 'Tr#7pW!2xK9$nB4cV6mH',
    notes: '2FA habilitado con llave física',
    tags: ['Personal', 'Correo'],
    favorite: true,
    created_at: nowSec() - 86400 * 30,
    updated_at: nowSec() - 7200,
    deleted: false,
  },
  {
    id: 'demo-3',
    title: 'Panel Empresarial CRM',
    url: 'https://crm.ejemplo.pe',
    username: 'admin@ejemplo.pe',
    password: 'Zp@5mL!8qR3#yD6wS2kF',
    notes: 'Acceso administrativo',
    tags: ['Trabajo'],
    favorite: false,
    created_at: nowSec() - 86400 * 7,
    updated_at: nowSec() - 1800,
    deleted: false,
  },
  {
    id: 'demo-4',
    title: 'Banca Digital',
    url: 'https://banco.ejemplo.com',
    username: 'cliente_8842',
    password: 'Qm$4vN!9xP2#bK7rT5wL',
    notes: 'Token móvil activo',
    tags: ['Finanzas'],
    favorite: false,
    created_at: nowSec() - 86400 * 21,
    updated_at: nowSec() - 86400,
    deleted: false,
  },
  {
    id: 'demo-5',
    title: 'Figma Design',
    url: 'https://figma.com',
    username: 'design@nexo.dev',
    password: 'Hk!6cR#3vM8$pT2zW9nQ',
    notes: 'Librería de iconos y marca Nexo',
    tags: ['Diseño', 'Trabajo'],
    favorite: false,
    created_at: nowSec() - 86400 * 5,
    updated_at: nowSec() - 12000,
    deleted: false,
  },
];

let previewPeers: TrustedPeer[] = [
  {
    node_id: 'nexo8f3a9c21d4e7b5a190c42e8f1b73d2a6',
    name: 'Pixel / Android (Demo)',
    added_at: nowSec() - 86400 * 4,
    last_sync_at: nowSec() - 180,
  },
  {
    node_id: 'nexo4d1b7e89a3f2c60184d5e9a2c7b1f0e3',
    name: 'Laptop Windows (Demo)',
    added_at: nowSec() - 86400 * 10,
    last_sync_at: nowSec() - 3600,
  },
];

const DEMO_QR_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 21" shape-rendering="crispEdges"><rect width="21" height="21" fill="#ffffff"/><path fill="#16171B" d="M1 1h7v7H1zM2 2v5h5V2zM3 3h3v3H3zM13 1h7v7h-7zM14 2v5h5V2zM15 3h3v3h-3zM1 13h7v7H1zM2 14v5h5v-5zM3 15h3v3H3zM9 2h2v2H9zM10 5h2v2h-2zM9 9h3v3H9zM13 10h2v2h-2zM16 9h3v2h-3zM10 13h2v3h-2zM14 14h2v2h-2zM17 13h2v4h-2zM13 18h5v2h-5zM9 18h2v2H9zM2 9h2v2H2zM5 10h3v2H5z"/></svg>`;

function generateDemoPassword(length: number): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*?';
  let out = '';
  for (let i = 0; i < length; i++) {
    out += chars[Math.floor(Math.random() * chars.length)];
  }
  return out;
}

function previewSummary(): VaultSummary {
  return {
    vault_id: 'nexo-web-preview',
    entry_count: previewEntries.length,
    peer_count: previewPeers.length,
  };
}

const previewApi = {
  getVaultState: async (): Promise<VaultStateInfo> => ({
    initialized: true,
    unlocked: previewUnlocked,
    summary: previewUnlocked ? previewSummary() : null,
  }),
  createVault: async (_masterPassword: string): Promise<VaultSummary> => {
    previewUnlocked = true;
    return previewSummary();
  },
  unlockVault: async (_masterPassword: string): Promise<VaultSummary> => {
    previewUnlocked = true;
    return previewSummary();
  },
  lockVault: async (): Promise<void> => {
    previewUnlocked = false;
  },

  listEntries: async (): Promise<VaultEntry[]> => previewEntries.map((e) => ({ ...e })),
  createEntry: async (entry: NewEntry): Promise<VaultEntry> => {
    const ts = nowSec();
    const created: VaultEntry = {
      ...entry,
      id: `demo-${Date.now().toString(36)}`,
      created_at: ts,
      updated_at: ts,
      deleted: false,
    };
    previewEntries = [created, ...previewEntries];
    return { ...created };
  },
  updateEntry: async (entry: UpdateEntry): Promise<VaultEntry> => {
    const ts = nowSec();
    const idx = previewEntries.findIndex((item) => item.id === entry.id);
    if (idx === -1) throw new Error('Entrada no encontrada en vista previa');
    const updated: VaultEntry = { ...previewEntries[idx], ...entry, updated_at: ts };
    previewEntries = previewEntries.map((item, i) => (i === idx ? updated : item));
    return { ...updated };
  },
  deleteEntry: async (id: string): Promise<void> => {
    previewEntries = previewEntries.filter((e) => e.id !== id);
  },
  generatePassword: async (length = 20): Promise<string> => generateDemoPassword(length),

  getPairingPayload: async (): Promise<PairingPayload> => ({
    ticket: 'nx1:preview-demo-ticket-p2p-quic-no-real-keys',
    qr_svg: DEMO_QR_SVG,
    node_id: 'nexo9a7c3f10e5b8d2147a9c6e2f8b04d1a3',
    device_name: 'Vista Previa Web (Demo)',
  }),
  syncWithTicket: async (_ticketRaw: string): Promise<SyncResult> => ({
    peer_node_id: previewPeers[0].node_id,
    peer_name: previewPeers[0].name,
    bytes_received: 512,
    bytes_sent: 384,
  }),
  syncTrustedPeers: async (): Promise<number> => previewPeers.length,
  bootstrapFromTicket: async (_ticketRaw: string, _masterPassword: string): Promise<SyncResult> => {
    previewUnlocked = true;
    return {
      peer_node_id: previewPeers[0].node_id,
      peer_name: previewPeers[0].name,
      bytes_received: 1024,
      bytes_sent: 256,
    };
  },
  listPeers: async (): Promise<TrustedPeer[]> => previewPeers.map((p) => ({ ...p })),
  removePeer: async (nodeId: string): Promise<void> => {
    previewPeers = previewPeers.filter((p) => p.node_id !== nodeId);
  },

  onVaultSynced: async (_cb: () => void): Promise<UnlistenFn> => () => {},
  onUpdateProgress: async (cb: (p: UpdateProgressPayload) => void): Promise<UnlistenFn> => {
    previewUpdateListeners.add(cb);
    return () => {
      previewUpdateListeners.delete(cb);
    };
  },
  installAppUpdate: async (_downloadUrl: string, version: string): Promise<InstallUpdateOutcome> => {
    const total = 4_500_000;
    const emit = (p: UpdateProgressPayload) => {
      for (const listener of previewUpdateListeners) listener(p);
    };
    const steps = [8, 19, 34, 51, 68, 84, 96, 100];
    for (const pct of steps) {
      await new Promise((r) => setTimeout(r, 240));
      emit({
        stage: 'downloading',
        percent: pct,
        downloaded: Math.round((total * pct) / 100),
        total,
        message: `Descargando Nexo v${version}...`,
      });
    }
    emit({
      stage: 'installing',
      percent: 100,
      downloaded: total,
      total,
      message: `Instalando Nexo v${version} y reiniciando...`,
    });
    await new Promise((r) => setTimeout(r, 900));
    emit({
      stage: 'done',
      percent: 100,
      downloaded: total,
      total,
      message: `Vista previa: Nexo v${version} se instalaría automáticamente aquí.`,
    });
    return {
      action: 'simulated',
      file_path: '',
      message: `Simulación completada para v${version}`,
    };
  },
};

const tauriApi = {
  getVaultState: () => invoke<VaultStateInfo>('get_vault_state'),
  createVault: (masterPassword: string) =>
    invoke<VaultSummary>('create_vault', { masterPassword }),
  unlockVault: (masterPassword: string) =>
    invoke<VaultSummary>('unlock_vault', { masterPassword }),
  lockVault: () => invoke<void>('lock_vault'),

  listEntries: () => invoke<VaultEntry[]>('list_entries'),
  createEntry: (entry: NewEntry) => invoke<VaultEntry>('create_entry', { entry }),
  updateEntry: (entry: UpdateEntry) => invoke<VaultEntry>('update_entry', { entry }),
  deleteEntry: (id: string) => invoke<void>('delete_entry', { id }),
  generatePassword: (length = 20) =>
    invoke<string>('generate_secure_password', {
      options: { length, lowercase: true, uppercase: true, digits: true, symbols: true },
    }),

  getPairingPayload: () => invoke<PairingPayload>('get_pairing_payload'),
  syncWithTicket: (ticketRaw: string) =>
    invoke<SyncResult>('sync_with_ticket', { ticketRaw }),
  syncTrustedPeers: () => invoke<number>('sync_trusted_peers'),
  bootstrapFromTicket: (ticketRaw: string, masterPassword: string) =>
    invoke<SyncResult>('bootstrap_from_ticket', { ticketRaw, masterPassword }),
  listPeers: () => invoke<TrustedPeer[]>('list_peers'),
  removePeer: (nodeId: string) => invoke<void>('remove_peer', { nodeId }),

  onVaultSynced: (cb: () => void): Promise<UnlistenFn> =>
    listen('vault-synced', () => cb()),
  onUpdateProgress: (cb: (p: UpdateProgressPayload) => void): Promise<UnlistenFn> =>
    listen<UpdateProgressPayload>('update-progress', (ev) => cb(ev.payload)),
  installAppUpdate: (downloadUrl: string, version: string) =>
    invoke<InstallUpdateOutcome>('install_app_update', { downloadUrl, version }),
};

export const api = isWebPreview ? previewApi : tauriApi;
