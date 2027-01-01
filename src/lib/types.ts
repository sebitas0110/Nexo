export interface VaultSummary {
  vault_id: string;
  entry_count: number;
  file_count?: number;
  peer_count: number;
}

export interface VaultStateInfo {
  initialized: boolean;
  unlocked: boolean;
  summary: VaultSummary | null;
}

export interface VaultEntry {
  id: string;
  title: string;
  url: string;
  username: string;
  password: string;
  notes: string;
  tags: string[];
  favorite: boolean;
  created_at: number;
  updated_at: number;
  deleted: boolean;
}

export interface NewEntry {
  title: string;
  url: string;
  username: string;
  password: string;
  notes: string;
  tags: string[];
  favorite: boolean;
}

export interface UpdateEntry extends NewEntry {
  id: string;
}

export interface PairingPayload {
  ticket: string;
  qr_svg: string;
  node_id: string;
  device_name: string;
}

export interface SyncResult {
  peer_node_id: string;
  peer_name: string;
  bytes_received: number;
  bytes_sent: number;
}

export interface TrustedPeer {
  node_id: string;
  name: string;
  added_at: number;
  last_sync_at: number | null;
}

export type FileStorageMode = 'p2p' | 'p2p+drive';

export interface VaultFile {
  id: string;
  name: string;
  mime_type: string;
  size_bytes: number;
  blob_hash: string;
  linked_entry_ids: string[];
  tags: string[];
  notes: string;
  favorite: boolean;
  storage_mode: FileStorageMode | string;
  drive_synced: boolean;
  has_local_blob: boolean;
  created_at: number;
  updated_at: number;
  deleted: boolean;
}

export interface UpdateFileMeta {
  id: string;
  name: string;
  linked_entry_ids: string[];
  tags: string[];
  notes: string;
  favorite: boolean;
  storage_mode: FileStorageMode | string;
}

export interface DriveCloudConfig {
  enabled: boolean;
  client_id: string;
  client_secret: string;
  access_token: string;
  refresh_token: string;
  account_email: string;
  auto_upload: boolean;
}
