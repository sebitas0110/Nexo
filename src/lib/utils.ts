export interface PasswordStrength {
  score: 0 | 1 | 2 | 3 | 4;
  label: string;
  textClass: string;
  barClass: string;
}

export function evaluatePasswordStrength(password: string): PasswordStrength {
  if (!password) {
    return { score: 0, label: '', textClass: 'text-slate-400', barClass: 'bg-slate-600' };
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
    return { score: 3, label: 'Fuerte', textClass: 'text-sky-400', barClass: 'bg-sky-400' };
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

const AVATAR_GRADIENTS = [
  'from-sky-400/25 to-blue-600/25 text-sky-200 border-sky-400/30',
  'from-indigo-400/25 to-violet-600/25 text-indigo-200 border-indigo-400/30',
  'from-cyan-400/25 to-teal-600/25 text-cyan-200 border-cyan-400/30',
  'from-emerald-400/25 to-teal-600/25 text-emerald-200 border-emerald-400/30',
  'from-fuchsia-400/25 to-purple-600/25 text-fuchsia-200 border-fuchsia-400/30',
  'from-amber-400/25 to-orange-600/25 text-amber-200 border-amber-400/30',
  'from-rose-400/25 to-pink-600/25 text-rose-200 border-rose-400/30',
];

export function getAvatarGradient(seed: string): string {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) | 0;
  }
  return AVATAR_GRADIENTS[Math.abs(hash) % AVATAR_GRADIENTS.length];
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

export function formatRelativeTime(epochSeconds: number | null): string {
  if (!epochSeconds) return 'Nunca';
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
