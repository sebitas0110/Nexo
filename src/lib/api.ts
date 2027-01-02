import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  DriveCloudConfig,
  NewEntry,
  PairingPayload,
  SyncResult,
  TrustedPeer,
  UpdateEntry,
  UpdateFileMeta,
  VaultEntry,
  VaultFile,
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

let previewDriveConfig: DriveCloudConfig = {
  enabled: false,
  client_id: '',
  client_secret: '',
  access_token: '',
  refresh_token: '',
  account_email: '',
  auto_upload: false,
};

function utf8ToBase64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = '';
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin);
}

const previewFileBlobs = new Map<string, string>([
  [
    'file-demo-1',
    utf8ToBase64(
      'NEXO RECOVERY CODES (DEMO)\n==========================\n1. NX94-K2LP-88QM\n2. VR71-ZP3C-44WT\n3. HD62-BM9X-15YV\n\nCifrado localmente con XChaCha20-Poly1305 (bloques 1 MiB).'
    ),
  ],
  [
    'file-demo-2',
    utf8ToBase64(
      '-----BEGIN OPENSSH PRIVATE KEY-----\nDEMO-KEY-CIFRADA-EN-BOVEDA-NEXO\nVinculada tanto a GitHub como a Panel Empresarial CRM.\n-----END OPENSSH PRIVATE KEY-----'
    ),
  ],
  [
    'file-demo-3',
    utf8ToBase64(
      `<svg xmlns="http://www.w3.org/2000/svg" width="420" height="240" viewBox="0 0 420 240"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#24272E"/><stop offset="100%" stop-color="#111216"/></linearGradient></defs><rect width="420" height="240" rx="20" fill="url(#g)" stroke="#F7C325" stroke-width="2"/><text x="28" y="54" fill="#F7C325" font-family="sans-serif" font-size="14" font-weight="bold">DOCUMENTO CIFRADO (DEMO)</text><text x="28" y="96" fill="#FFFFFF" font-family="sans-serif" font-size="22" font-weight="bold">Identidad Oficial</text><text x="28" y="132" fill="#D6D8DE" font-family="monospace" font-size="13">ID: NEXO-0048-9921</text><text x="28" y="164" fill="#8E929B" font-family="sans-serif" font-size="12">Previsualización segura en memoria · Sin copia en disco</text></svg>`
    ),
  ],
]);

let previewFiles: VaultFile[] = [
  {
    id: 'file-demo-1',
    name: 'Codigos_Recuperacion_2FA.txt',
    mime_type: 'text/plain',
    size_bytes: 178,
    blob_hash: '7c9e2a41b8d3f05e12c4a6b9e0d3f1a8c2e5b7d9f0a1c3e5b7d9f1a3c5e7b9d1',
    linked_entry_ids: ['demo-1', 'demo-2'],
    tags: ['Dev', 'Seguridad'],
    notes: 'Códigos de respaldo compartidos entre GitHub y Correo.',
    favorite: true,
    storage_mode: 'p2p',
    drive_synced: false,
    has_local_blob: true,
    created_at: nowSec() - 86400 * 6,
    updated_at: nowSec() - 3600,
    deleted: false,
  },
  {
    id: 'file-demo-2',
    name: 'Llave_SSH_Produccion.pem',
    mime_type: 'text/plain',
    size_bytes: 146,
    blob_hash: 'a4f19c8e2b7d03a6c9e1f4b2d8a0c5e7f9b1d3a5c7e9f1b3d5a7c9e1f3b5d7a9',
    linked_entry_ids: ['demo-1', 'demo-3'],
    tags: ['Dev', 'Trabajo'],
    notes: 'Usada en despliegues de GitHub y servidor CRM.',
    favorite: false,
    storage_mode: 'p2p+drive',
    drive_synced: true,
    has_local_blob: true,
    created_at: nowSec() - 86400 * 12,
    updated_at: nowSec() - 7200,
    deleted: false,
  },
  {
    id: 'file-demo-3',
    name: 'Documento_Identidad_Demo.svg',
    mime_type: 'image/svg+xml',
    size_bytes: 584,
    blob_hash: 'e1d2c3b4a5968778695a4b3c2d1e0f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e',
    linked_entry_ids: ['demo-4'],
    tags: ['Personal', 'Finanzas'],
    notes: 'Escaneo cifrado reutilizable en bancos y trámites.',
    favorite: false,
    storage_mode: 'p2p',
    drive_synced: false,
    has_local_blob: true,
    created_at: nowSec() - 86400 * 3,
    updated_at: nowSec() - 1800,
    deleted: false,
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
    file_count: previewFiles.length,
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
    // Detach deleted entry from linked files without deleting those files
    previewFiles = previewFiles.map((f) => ({
      ...f,
      linked_entry_ids: f.linked_entry_ids.filter((eid) => eid !== id),
    }));
  },
  generatePassword: async (length = 20): Promise<string> => generateDemoPassword(length),

  // Encrypted Files Library (Web Preview Demo)
  listFiles: async (): Promise<VaultFile[]> =>
    previewFiles.map((f) => ({
      ...f,
      linked_entry_ids: [...f.linked_entry_ids],
      tags: [...f.tags],
    })),
  uploadFileBase64: async (args: {
    name: string;
    mimeType: string;
    dataBase64: string;
    linkedEntryIds: string[];
    tags: string[];
    notes: string;
    storageMode: string;
  }): Promise<VaultFile> => {
    const ts = nowSec();
    const rawLen = Math.floor((args.dataBase64.length * 3) / 4);
    const hash = Array.from(args.name + rawLen + ts)
      .reduce((acc, ch) => ((acc * 31 + ch.charCodeAt(0)) >>> 0), 7)
      .toString(16)
      .padStart(16, 'a')
      .repeat(4)
      .slice(0, 64);
    const created: VaultFile = {
      id: `file-${Date.now().toString(36)}`,
      name: args.name,
      mime_type: args.mimeType || 'application/octet-stream',
      size_bytes: rawLen,
      blob_hash: hash,
      linked_entry_ids: [...new Set(args.linkedEntryIds)],
      tags: [...new Set(args.tags)],
      notes: args.notes,
      favorite: false,
      storage_mode: args.storageMode === 'p2p+drive' ? 'p2p+drive' : 'p2p',
      drive_synced: previewDriveConfig.enabled && (args.storageMode === 'p2p+drive' || previewDriveConfig.auto_upload),
      has_local_blob: true,
      created_at: ts,
      updated_at: ts,
      deleted: false,
    };
    previewFileBlobs.set(created.id, args.dataBase64);
    previewFiles = [created, ...previewFiles];
    return { ...created };
  },
  updateFileMeta: async (input: UpdateFileMeta): Promise<VaultFile> => {
    const ts = nowSec();
    const idx = previewFiles.findIndex((f) => f.id === input.id);
    if (idx === -1) throw new Error('Archivo no encontrado');
    const updated: VaultFile = {
      ...previewFiles[idx],
      ...input,
      linked_entry_ids: [...new Set(input.linked_entry_ids)],
      tags: [...new Set(input.tags)],
      updated_at: ts,
    };
    previewFiles = previewFiles.map((f, i) => (i === idx ? updated : f));
    return { ...updated };
  },
  setEntryLinkedFiles: async (entryId: string, fileIds: string[]): Promise<void> => {
    const desired = new Set(fileIds);
    previewFiles = previewFiles.map((f) => {
      const has = f.linked_entry_ids.includes(entryId);
      const want = desired.has(f.id);
      if (want && !has) {
        return { ...f, linked_entry_ids: [...f.linked_entry_ids, entryId], updated_at: nowSec() };
      }
      if (!want && has) {
        return {
          ...f,
          linked_entry_ids: f.linked_entry_ids.filter((id) => id !== entryId),
          updated_at: nowSec(),
        };
      }
      return f;
    });
  },
  deleteFile: async (id: string): Promise<void> => {
    previewFiles = previewFiles.filter((f) => f.id !== id);
    previewFileBlobs.delete(id);
  },
  fetchFileBlob: async (id: string): Promise<VaultFile> => {
    await new Promise((r) => setTimeout(r, 380));
    const idx = previewFiles.findIndex((f) => f.id === id);
    if (idx === -1) throw new Error('Archivo no encontrado');
    const updated = { ...previewFiles[idx], has_local_blob: true };
    previewFiles = previewFiles.map((f, i) => (i === idx ? updated : f));
    return { ...updated };
  },
  readFileBytesBase64: async (id: string): Promise<string> => {
    const existing = previewFileBlobs.get(id);
    if (existing) return existing;
    return btoa('Archivo cifrado de demostración en Nexo Vista Previa Web.');
  },
  getDriveConfig: async (): Promise<DriveCloudConfig> => ({ ...previewDriveConfig }),
  saveDriveConfig: async (config: DriveCloudConfig): Promise<void> => {
    previewDriveConfig = { ...config };
  },
  testDriveConnection: async (): Promise<number> => {
    await new Promise((r) => setTimeout(r, 420));
    if (!previewDriveConfig.enabled) {
      throw new Error('Activa primero el conector de Google Drive cifrado.');
    }
    return previewFiles.filter((f) => f.drive_synced).length;
  },
  syncFileToDrive: async (id: string): Promise<VaultFile> => {
    if (!previewDriveConfig.enabled) {
      throw new Error('Activa Google Drive cifrado en Configuración → Nube Drive primero.');
    }
    await new Promise((r) => setTimeout(r, 420));
    const idx = previewFiles.findIndex((f) => f.id === id);
    if (idx === -1) throw new Error('Archivo no encontrado');
    const updated = { ...previewFiles[idx], drive_synced: true, storage_mode: 'p2p+drive' };
    previewFiles = previewFiles.map((f, i) => (i === idx ? updated : f));
    return { ...updated };
  },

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
  installAppUpdate: async (
    _downloadUrl: string,
    version: string,
    _expectedSize?: number | null
  ): Promise<InstallUpdateOutcome> => {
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

  listFiles: () => invoke<VaultFile[]>('list_files'),
  uploadFileBase64: (args: {
    name: string;
    mimeType: string;
    dataBase64: string;
    linkedEntryIds: string[];
    tags: string[];
    notes: string;
    storageMode: string;
  }) =>
    invoke<VaultFile>('upload_file_base64', {
      name: args.name,
      mimeType: args.mimeType,
      dataBase64: args.dataBase64,
      linkedEntryIds: args.linkedEntryIds,
      tags: args.tags,
      notes: args.notes,
      storageMode: args.storageMode,
    }),
  updateFileMeta: (input: UpdateFileMeta) => invoke<VaultFile>('update_file_meta', { input }),
  setEntryLinkedFiles: (entryId: string, fileIds: string[]) =>
    invoke<void>('set_entry_linked_files', { entryId, fileIds }),
  deleteFile: (id: string) => invoke<void>('delete_file', { id }),
  fetchFileBlob: (id: string) => invoke<VaultFile>('fetch_file_blob', { id }),
  readFileBytesBase64: (id: string) => invoke<string>('read_file_bytes_base64', { id }),
  getDriveConfig: () => invoke<DriveCloudConfig>('get_drive_config'),
  saveDriveConfig: (config: DriveCloudConfig) => invoke<void>('save_drive_config', { config }),
  testDriveConnection: () => invoke<number>('test_drive_connection'),
  syncFileToDrive: (id: string) => invoke<VaultFile>('sync_file_to_drive', { id }),

  onVaultSynced: (cb: () => void): Promise<UnlistenFn> =>
    listen('vault-synced', () => cb()),
  onUpdateProgress: (cb: (p: UpdateProgressPayload) => void): Promise<UnlistenFn> =>
    listen<UpdateProgressPayload>('update-progress', (ev) => cb(ev.payload)),
  installAppUpdate: (downloadUrl: string, version: string, expectedSize?: number | null) =>
    invoke<InstallUpdateOutcome>('install_app_update', {
      downloadUrl,
      version,
      expectedSize: typeof expectedSize === 'number' && expectedSize > 0 ? expectedSize : null,
    }),
};

export const api = isWebPreview ? previewApi : tauriApi;
