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

export const api = {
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

  onVaultSynced: (cb: () => void): Promise<UnlistenFn> =>
    listen('vault-synced', () => cb()),
};
