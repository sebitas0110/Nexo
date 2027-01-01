export interface PasswordStrength {
  score: 0 | 1 | 2 | 3 | 4;
  label: string;
  textClass: string;
  barClass: string;
}

export function evaluatePasswordStrength(password: string): PasswordStrength {
  if (!password) {
    return { score: 0, label: '', textClass: 'text-faint', barClass: 'bg-subtle' };
  }
  let points = 0;
  if (password.length >= 8) points += 1;
  if (password.length >= 12) points += 1;
  if (password.length >= 16) points += 1;
  if (/[a-z]/.test(password) && /[A-Z]/.test(password)) points += 1;
  if (/\d/.test(password)) points += 1;
  if (/[^a-zA-Z0-9]/.test(password)) points += 1;

  if (points <= 2) {
    return { score: 1, label: 'Débil', textClass: 'text-rose-400', barClass: 'bg-rose-400' };
  }
  if (points === 3) {
    return { score: 2, label: 'Aceptable', textClass: 'text-amber-400', barClass: 'bg-amber-400' };
  }
  if (points <= 5) {
    return { score: 3, label: 'Fuerte', textClass: 'text-accent', barClass: 'bg-[var(--accent)]' };
  }
  return { score: 4, label: 'Excelente', textClass: 'text-emerald-400', barClass: 'bg-emerald-400' };
}

export function formatDomain(url: string): string {
  const trimmed = url.trim();
  if (!trimmed) return '';
  try {
    const parsed = new URL(trimmed.includes('://') ? trimmed : `https://${trimmed}`);
    return parsed.hostname.replace(/^www\./, '');
  } catch {
    return trimmed;
  }
}

const AVATAR_STYLES = [
  'background: linear-gradient(135deg, rgba(var(--accent-rgb), 0.24), rgba(var(--accent-2-rgb), 0.14)); color: var(--accent); border-color: rgba(var(--accent-rgb), 0.36);',
  'background: linear-gradient(135deg, rgba(245, 158, 11, 0.22), rgba(217, 119, 6, 0.14)); color: #F59E0B; border-color: rgba(245, 158, 11, 0.34);',
  'background: linear-gradient(135deg, rgba(16, 185, 129, 0.22), rgba(20, 184, 166, 0.14)); color: #34D399; border-color: rgba(16, 185, 129, 0.34);',
  'background: linear-gradient(135deg, rgba(56, 189, 248, 0.22), rgba(99, 102, 241, 0.14)); color: #38BDF8; border-color: rgba(56, 189, 248, 0.34);',
  'background: linear-gradient(135deg, rgba(168, 85, 247, 0.22), rgba(236, 72, 153, 0.14)); color: #C084FC; border-color: rgba(168, 85, 247, 0.34);',
  'background: linear-gradient(135deg, rgba(244, 63, 94, 0.22), rgba(251, 146, 60, 0.14)); color: #FB7185; border-color: rgba(244, 63, 94, 0.34);',
  'background: linear-gradient(135deg, rgba(var(--panel-border-rgb), 0.28), rgba(var(--raised-rgb), 0.35)); color: var(--text); border-color: rgba(var(--panel-border-rgb), 0.45);',
];

export function getAvatarStyle(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  return AVATAR_STYLES[Math.abs(hash) % AVATAR_STYLES.length];
}

export function getInitials(title: string): string {
  const clean = title.trim();
  if (!clean) return '?';
  const words = clean.split(/\s+/).filter(Boolean);
  if (words.length >= 2) {
    return (words[0][0] + words[1][0]).toUpperCase();
  }
  return clean.slice(0, 2).toUpperCase();
}

export function formatRelativeTime(epochInput: number | null): string {
  if (!epochInput) return 'Nunca';
  // Backend stores milliseconds (now_ms); normalize both ms and seconds cleanly.
  const epochSeconds = epochInput > 1e12 ? Math.floor(epochInput / 1000) : epochInput;
  const diffSec = Math.max(0, Math.floor(Date.now() / 1000) - epochSeconds);
  if (diffSec < 60) return 'Hace instantes';
  if (diffSec < 3600) return `Hace ${Math.floor(diffSec / 60)} min`;
  if (diffSec < 86400) return `Hace ${Math.floor(diffSec / 3600)} h`;
  const days = Math.floor(diffSec / 86400);
  if (days === 1) return 'Ayer';
  if (days < 30) return `Hace ${days} días`;
  return new Date(epochSeconds * 1000).toLocaleDateString('es-ES', {
    day: '2-digit',
    month: 'short',
  });
}
