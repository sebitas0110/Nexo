export interface VaultSummary {
  vault_id: string;
  entry_count: number;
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
