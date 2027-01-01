import { api } from './api';
import type { VaultEntry } from './types';

const TAGS_STORAGE_KEY = 'nexo.tags.catalog.v1';

const DEFAULT_TAGS = [
  'Personal',
  'Trabajo',
  'Correo',
  'Finanzas',
  'Dev',
  'Redes',
  'Streaming',
  'Compras',
];

function cleanTag(raw: string): string {
  return raw.trim().replace(/^#+/, '').replace(/\s+/g, ' ');
}

function loadCatalog(): string[] {
  try {
    const raw = localStorage.getItem(TAGS_STORAGE_KEY);
    if (!raw) return [...DEFAULT_TAGS];
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      const cleaned = parsed
        .map((t) => cleanTag(String(t)))
        .filter(Boolean);
      return Array.from(new Set(cleaned));
    }
    return [...DEFAULT_TAGS];
  } catch {
    return [...DEFAULT_TAGS];
  }
}

function saveCatalog(list: string[]): void {
  try {
    localStorage.setItem(TAGS_STORAGE_KEY, JSON.stringify(list));
  } catch {
    // Ignore storage errors
  }
}

class TagManager {
  catalog = $state<string[]>(loadCatalog());

  getAvailableTags(entries: VaultEntry[]): string[] {
    const byLower = new Map<string, string>();
    for (const tag of this.catalog) {
      const c = cleanTag(tag);
      if (c && !byLower.has(c.toLowerCase())) {
        byLower.set(c.toLowerCase(), c);
      }
    }
    for (const entry of entries) {
      for (const tag of entry.tags ?? []) {
        const c = cleanTag(tag);
        if (c && !byLower.has(c.toLowerCase())) {
          byLower.set(c.toLowerCase(), c);
        }
      }
    }
    return Array.from(byLower.values()).sort((a, b) => a.localeCompare(b, 'es'));
  }

  addTag(rawName: string): { ok: boolean; name?: string; error?: string } {
    const name = cleanTag(rawName);
    if (!name) return { ok: false, error: 'Escribe un nombre para la etiqueta.' };
    if (name.length > 32) return { ok: false, error: 'Máximo 32 caracteres por etiqueta.' };
    const exists = this.catalog.some((t) => t.toLowerCase() === name.toLowerCase());
    if (exists) return { ok: false, error: `La etiqueta «${name}» ya existe.` };
    this.catalog = [...this.catalog, name].sort((a, b) => a.localeCompare(b, 'es'));
    saveCatalog(this.catalog);
    return { ok: true, name };
  }

  async renameTag(
    oldName: string,
    rawNewName: string,
    entries: VaultEntry[],
    unlocked: boolean
  ): Promise<{ ok: boolean; updatedEntries: number; newName?: string; error?: string }> {
    const newName = cleanTag(rawNewName);
    if (!newName) return { ok: false, updatedEntries: 0, error: 'El nombre no puede estar vacío.' };
    if (newName.length > 32) {
      return { ok: false, updatedEntries: 0, error: 'Máximo 32 caracteres por etiqueta.' };
    }

    const oldLower = oldName.toLowerCase();
    const nextCatalog: string[] = [];
    let replaced = false;
    for (const t of this.catalog) {
      if (t.toLowerCase() === oldLower) {
        if (!nextCatalog.some((x) => x.toLowerCase() === newName.toLowerCase())) {
          nextCatalog.push(newName);
        }
        replaced = true;
      } else if (!nextCatalog.some((x) => x.toLowerCase() === t.toLowerCase())) {
        nextCatalog.push(t);
      }
    }
    if (!replaced && !nextCatalog.some((x) => x.toLowerCase() === newName.toLowerCase())) {
      nextCatalog.push(newName);
    }
    this.catalog = nextCatalog.sort((a, b) => a.localeCompare(b, 'es'));
    saveCatalog(this.catalog);

    let updatedEntries = 0;
    if (unlocked) {
      for (const entry of entries) {
        const hasOld = entry.tags?.some((t) => t.toLowerCase() === oldLower);
        if (!hasOld) continue;
        const nextTags = Array.from(
          new Set(
            (entry.tags ?? []).map((t) => (t.toLowerCase() === oldLower ? newName : t))
          )
        );
        await api.updateEntry({
          id: entry.id,
          title: entry.title,
          url: entry.url,
          username: entry.username,
          password: entry.password,
          notes: entry.notes,
          tags: nextTags,
          favorite: entry.favorite,
        });
        updatedEntries += 1;
      }
    }

    return { ok: true, updatedEntries, newName };
  }

  async deleteTag(
    tagName: string,
    entries: VaultEntry[],
    unlocked: boolean
  ): Promise<{ updatedEntries: number }> {
    const lower = tagName.toLowerCase();
    this.catalog = this.catalog.filter((t) => t.toLowerCase() !== lower);
    saveCatalog(this.catalog);

    let updatedEntries = 0;
    if (unlocked) {
      for (const entry of entries) {
        const hasTag = entry.tags?.some((t) => t.toLowerCase() === lower);
        if (!hasTag) continue;
        const nextTags = (entry.tags ?? []).filter((t) => t.toLowerCase() !== lower);
        await api.updateEntry({
          id: entry.id,
          title: entry.title,
          url: entry.url,
          username: entry.username,
          password: entry.password,
          notes: entry.notes,
          tags: nextTags,
          favorite: entry.favorite,
        });
        updatedEntries += 1;
      }
    }
    return { updatedEntries };
  }

  resetDefaults(): void {
    this.catalog = [...DEFAULT_TAGS];
    saveCatalog(this.catalog);
  }
}

export const tagManager = new TagManager();
