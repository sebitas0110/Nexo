import type { ThemeConfig, ThemePreset } from './types';
import { DEFAULT_PRESET, cloneThemeConfig } from './presets';

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export function normalizeHex(input: string, fallback = '#16171B'): string {
  const clean = input.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(clean)) return clean.toUpperCase();
  if (/^#[0-9a-fA-F]{8}$/.test(clean)) return clean.slice(0, 7).toUpperCase();
  if (/^#[0-9a-fA-F]{3}$/.test(clean)) {
    const [, r, g, b] = clean;
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return fallback;
}

export function hexToRgb(hex: string): Rgb {
  const norm = normalizeHex(hex);
  return {
    r: parseInt(norm.slice(1, 3), 16),
    g: parseInt(norm.slice(3, 5), 16),
    b: parseInt(norm.slice(5, 7), 16),
  };
}

export function rgbToHex({ r, g, b }: Rgb): string {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0');
  return `#${c(r)}${c(g)}${c(b)}`.toUpperCase();
}

export function hexToRgbTriplet(hex: string): string {
  const { r, g, b } = hexToRgb(hex);
  return `${r}, ${g}, ${b}`;
}

export function relativeLuminance(hex: string): number {
  const { r, g, b } = hexToRgb(hex);
  const toLinear = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

/**
 * Mirrors Mystify's automatic light-theme detection (luma > 0.5).
 */
export function isLightHex(hex: string): boolean {
  return relativeLuminance(hex) > 0.42;
}

export function pickReadableInk(accentHex: string): string {
  return relativeLuminance(accentHex) > 0.34 ? '#141519' : '#FFFFFF';
}

export function mixHex(a: string, b: string, t: number): string {
  const clamped = Math.max(0, Math.min(1, t));
  const ca = hexToRgb(a);
  const cb = hexToRgb(b);
  return rgbToHex({
    r: ca.r + (cb.r - ca.r) * clamped,
    g: ca.g + (cb.g - ca.g) * clamped,
    b: ca.b + (cb.b - ca.b) * clamped,
  });
}

export function hslToHex(h: number, s: number, l: number): string {
  const hue = ((h % 360) + 360) % 360;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = l - c / 2;
  let r = 0;
  let g = 0;
  let b = 0;
  if (hue < 60) {
    r = c;
    g = x;
  } else if (hue < 120) {
    r = x;
    g = c;
  } else if (hue < 180) {
    g = c;
    b = x;
  } else if (hue < 240) {
    g = x;
    b = c;
  } else if (hue < 300) {
    r = x;
    b = c;
  } else {
    r = c;
    b = x;
  }
  return rgbToHex({ r: (r + m) * 255, g: (g + m) * 255, b: (b + m) * 255 });
}

export function resolveFontFamily(preset: ThemeConfig['typography']['fontPreset'], custom: string): string {
  switch (preset) {
    case 'geometric':
      return "'Plus Jakarta Sans', 'Outfit', 'Century Gothic', 'Segoe UI Variable', sans-serif";
    case 'editorial':
      return "Georgia, 'Iowan Old Style', 'Palatino Linotype', 'Times New Roman', serif";
    case 'mono':
      return "'Cascadia Code', 'JetBrains Mono', 'Fira Code', Consolas, ui-monospace, monospace";
    case 'humanist':
      return "'Trebuchet MS', 'Segoe UI', 'Gill Sans', system-ui, sans-serif";
    case 'custom':
      return custom.trim()
        ? `${custom.trim()}, 'Segoe UI Variable', system-ui, sans-serif`
        : "'Segoe UI Variable', 'Inter', system-ui, sans-serif";
    case 'system':
    default:
      return "'Segoe UI Variable', 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif";
  }
}

/**
 * Generates a Mystify-compatible single-file .css theme from any Nexo ThemeConfig.
 */
export function exportThemeToCss(
  config: ThemeConfig,
  meta: { name: string; author?: string; about?: string }
): string {
  const layoutTag = config.glass.liquidGlass ? 'glass' : 'spotify';
  const lines = [
    '/*',
    ` * @name ${meta.name || 'Tema Nexo'}`,
    ` * @author ${meta.author || 'Usuario Nexo'}`,
    ` * @layout ${layoutTag}`,
    ` * @about ${meta.about || 'Tema personalizado exportado desde Nexo.'}`,
    ' */',
    '',
    ':root {',
    `  --bg-top: ${config.colors.bgTop};`,
    `  --bg-bottom: ${config.colors.bgBottom};`,
    `  --bg-glow: ${config.colors.bgGlow};`,
    `  --panel: ${config.colors.panel};`,
    `  --panel-border: ${config.colors.panelBorder};`,
    `  --raised: ${config.colors.raised};`,
    `  --hover: ${config.colors.hover};`,
    `  --popup: ${config.colors.popup};`,
    `  --text: ${config.colors.text};`,
    `  --muted: ${config.colors.muted};`,
    `  --faint: ${config.colors.faint};`,
    `  --accent: ${config.colors.accent};`,
    `  --accent-2: ${config.colors.accent2};`,
    `  --ink: ${config.colors.ink};`,
    '',
    `  --panel-radius: ${config.geometry.panelRadius}px;`,
    `  --card-radius: ${config.geometry.cardRadius}px;`,
    `  --button-radius: ${config.geometry.buttonRadius}px;`,
    `  --input-radius: ${config.geometry.inputRadius}px;`,
    `  --cover-radius: ${config.geometry.avatarRadius}px;`,
    `  --gap: ${config.geometry.gap}px;`,
    `  --blur: ${config.glass.blur}px;`,
    `  --glass-opacity: ${config.glass.panelOpacity.toFixed(2)};`,
    `  --surface-opacity: ${config.glass.cardOpacity.toFixed(2)};`,
    `  --glass-saturation: ${config.glass.saturation}%;`,
    `  --glass-rim: ${config.glass.rimOpacity.toFixed(2)};`,
    '',
    `  --liquid-glass: ${config.glass.liquidGlass ? 'on' : 'off'};`,
    `  --surface-mode: ${config.glass.liquidGlass ? config.glass.surfaceMode : 'solid'};`,
    `  --glass-material: ${config.glass.material};`,
    `  --backdrop-style: ${config.glass.backdropStyle};`,
    `  --library: ${config.layout.sidebarPosition};`,
    `  --entries-layout: ${config.layout.entriesLayout};`,
    `  --lists: ${config.layout.listStyle};`,
    `  --panel-titles: ${config.layout.panelTitles ? 'on' : 'off'};`,
    `  --title-case: ${config.typography.titleCase};`,
    `  --font-scale: ${config.typography.fontScale};`,
  ];

  if (config.typography.fontPreset === 'custom' && config.typography.customFont.trim()) {
    lines.push(`  --font: "${config.typography.customFont.trim()}";`);
  } else if (config.typography.fontPreset !== 'system') {
    lines.push(`  --font-preset: ${config.typography.fontPreset};`);
  }

  if (config.typography.titleFontPreset === 'custom' && config.typography.customTitleFont.trim()) {
    lines.push(`  --title-font: "${config.typography.customTitleFont.trim()}";`);
  } else if (config.typography.titleFontPreset !== 'system') {
    lines.push(`  --title-font-preset: ${config.typography.titleFontPreset};`);
  }

  lines.push('}');

  if (config.customCss.trim()) {
    lines.push('', '/* Custom CSS */', config.customCss.trim());
  }

  return lines.join('\n') + '\n';
}

function parsePx(raw: string | undefined, min: number, max: number): number | null {
  if (!raw) return null;
  const n = parseFloat(raw);
  if (Number.isNaN(n)) return null;
  return Math.max(min, Math.min(max, n));
}

function parseUnitRatio(raw: string | undefined, min: number, max: number): number | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  let n = parseFloat(trimmed);
  if (Number.isNaN(n)) return null;
  if (trimmed.endsWith('%')) n = n / 100;
  return Math.max(min, Math.min(max, n));
}

/**
 * Parses a Mystify or Nexo .css theme file into a ready-to-save ThemePreset.
 */
export function importThemeFromCss(cssText: string): ThemePreset {
  const base = cloneThemeConfig(DEFAULT_PRESET);

  const metaTag = (key: string) => {
    const match = cssText.match(new RegExp(`@${key}\\s+([^\\r\\n*]+)`, 'i'));
    return match ? match[1].trim() : '';
  };

  const name = metaTag('name') || 'Tema Importado';
  const author = metaTag('author') || 'Comunidad';
  const about = metaTag('about') || 'Importado desde archivo .css compatible con Mystify/Nexo.';
  const layoutHint = metaTag('layout').toLowerCase();

  // Strip <script> blocks safely (never execute untrusted script from pasted themes)
  const safeCss = cssText.replace(/<script[\s\S]*?<\/script>/gi, '');

  const vars = new Map<string, string>();
  const varRegex = /--([a-z0-9-]+)\s*:\s*([^;}\n]+)/gi;
  let m: RegExpExecArray | null;
  while ((m = varRegex.exec(safeCss)) !== null) {
    vars.set(m[1].toLowerCase(), m[2].trim().replace(/^["']|["']$/g, ''));
  }

  const pickColor = (key: string, current: string) => {
    const val = vars.get(key);
    if (!val || val === 'transparent') return current;
    if (val.startsWith('#')) return normalizeHex(val, current);
    return current;
  };

  base.colors.bgTop = pickColor('bg-top', base.colors.bgTop);
  base.colors.bgBottom = pickColor('bg-bottom', base.colors.bgBottom);
  base.colors.bgGlow = pickColor('bg-glow', base.colors.accent);
  base.colors.accent = pickColor('accent', base.colors.accent);
  base.colors.accent2 = pickColor('accent-2', mixHex(base.colors.accent, '#FFFFFF', 0.25));
  base.colors.text = pickColor('text', base.colors.text);
  base.colors.muted = pickColor('muted', base.colors.muted);
  base.colors.faint = pickColor('faint', mixHex(base.colors.muted, base.colors.bgBottom, 0.35));
  base.colors.panel = pickColor('panel', base.colors.panel);
  base.colors.panelBorder = pickColor('panel-border', base.colors.panelBorder);
  base.colors.raised = pickColor('raised', base.colors.raised);
  base.colors.hover = pickColor('hover', base.colors.hover);
  base.colors.popup = pickColor('popup', base.colors.raised);
  base.colors.ink = vars.has('ink')
    ? pickColor('ink', base.colors.ink)
    : pickReadableInk(base.colors.accent);

  if (vars.get('bg-glow') === 'transparent') {
    base.glass.glowIntensity = 0;
  }

  const liquidGlassVar = vars.get('liquid-glass');
  const surfaceMode = vars.get('surface-mode');
  if (surfaceMode === 'glass' || surfaceMode === 'solid' || surfaceMode === 'neon') {
    base.glass.surfaceMode = surfaceMode;
  } else if (layoutHint === 'glass' || vars.has('blur') || vars.has('glass-blur')) {
    base.glass.surfaceMode = 'glass';
  } else if (layoutHint === 'spotify') {
    base.glass.surfaceMode = 'solid';
  }

  if (liquidGlassVar === 'on' || liquidGlassVar === 'true') {
    base.glass.liquidGlass = true;
  } else if (liquidGlassVar === 'off' || liquidGlassVar === 'false') {
    base.glass.liquidGlass = false;
  } else {
    base.glass.liquidGlass = base.glass.surfaceMode !== 'solid';
  }

  const mat = vars.get('glass-material');
  if (mat === 'regular' || mat === 'clear' || mat === 'thick' || mat === 'crystal') {
    base.glass.material = mat;
  }

  const blur = parsePx(vars.get('blur') ?? vars.get('glass-blur'), 0, 48);
  if (blur !== null) base.glass.blur = blur;

  const gOp = parseUnitRatio(vars.get('glass-opacity'), 0.08, 0.96);
  if (gOp !== null) base.glass.panelOpacity = gOp;

  const cOp = parseUnitRatio(vars.get('surface-opacity'), 0.06, 0.96);
  if (cOp !== null) base.glass.cardOpacity = cOp;

  const sat = parsePx(vars.get('glass-saturation'), 100, 240);
  if (sat !== null) base.glass.saturation = sat;

  const rim = parseUnitRatio(vars.get('glass-rim'), 0, 1);
  if (rim !== null) base.glass.rimOpacity = rim;

  const pRad = parsePx(vars.get('panel-radius'), 0, 40);
  if (pRad !== null) base.geometry.panelRadius = pRad;

  const cRad = parsePx(vars.get('card-radius'), 0, 32);
  if (cRad !== null) base.geometry.cardRadius = cRad;

  const bRad = parsePx(vars.get('button-radius'), 0, 30);
  if (bRad !== null) base.geometry.buttonRadius = bRad;

  const iRad = parsePx(vars.get('input-radius'), 0, 24);
  if (iRad !== null) base.geometry.inputRadius = iRad;

  const aRad = parsePx(vars.get('cover-radius'), 0, 24);
  if (aRad !== null) base.geometry.avatarRadius = aRad;

  const gap = parsePx(vars.get('gap'), 4, 24);
  if (gap !== null) base.geometry.gap = gap;

  const lib = vars.get('library');
  if (lib === 'left' || lib === 'right' || lib === 'hidden') {
    base.layout.sidebarPosition = lib;
  }

  const entriesLayout = vars.get('entries-layout');
  if (
    entriesLayout === 'list' ||
    entriesLayout === 'grid-2' ||
    entriesLayout === 'grid-3' ||
    entriesLayout === 'compact'
  ) {
    base.layout.entriesLayout = entriesLayout;
  }

  const lists = vars.get('lists');
  if (lists === 'cards' || lists === 'lines' || lists === 'stripes') {
    base.layout.listStyle = lists;
  } else if (lists === 'plain') {
    base.layout.listStyle = 'cards';
  }

  if (vars.get('panel-titles') === 'on') base.layout.panelTitles = true;
  if (vars.get('panel-titles') === 'off') base.layout.panelTitles = false;

  const titleCase = vars.get('title-case');
  if (titleCase === 'normal' || titleCase === 'upper' || titleCase === 'lower') {
    base.typography.titleCase = titleCase;
  }

  const fontPreset = vars.get('font-preset');
  if (
    fontPreset === 'system' ||
    fontPreset === 'geometric' ||
    fontPreset === 'editorial' ||
    fontPreset === 'mono' ||
    fontPreset === 'humanist'
  ) {
    base.typography.fontPreset = fontPreset;
  } else if (vars.get('font')) {
    const f = vars.get('font')!;
    if (/consolas|mono|jetbrains|cascadia|fira/i.test(f)) {
      base.typography.fontPreset = 'mono';
    } else if (/georgia|serif|garamond|times/i.test(f)) {
      base.typography.fontPreset = 'editorial';
    } else {
      base.typography.fontPreset = 'custom';
      base.typography.customFont = f;
    }
  }

  const titleFont = vars.get('title-font');
  if (titleFont) {
    if (/georgia|serif|garamond|times/i.test(titleFont)) {
      base.typography.titleFontPreset = 'editorial';
    } else if (/consolas|mono|jetbrains|cascadia/i.test(titleFont)) {
      base.typography.titleFontPreset = 'mono';
    } else {
      base.typography.titleFontPreset = 'custom';
      base.typography.customTitleFont = titleFont;
    }
  }

  const scale = parsePx(vars.get('font-scale'), 0.85, 1.2);
  if (scale !== null) base.typography.fontScale = scale;

  const backdrop = vars.get('backdrop-style');
  if (
    backdrop === 'mesh' ||
    backdrop === 'orbs' ||
    backdrop === 'aurora' ||
    backdrop === 'grid' ||
    backdrop === 'gradient' ||
    backdrop === 'solid'
  ) {
    base.glass.backdropStyle = backdrop;
  }

  const extraCss = safeCss
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/:root\s*\{[\s\S]*?\}/gi, '')
    .trim();

  const id = `custom-${Date.now().toString(36)}`;
  return {
    id,
    name,
    author,
    about,
    category: 'custom',
    badge: 'CSS',
    isUserTheme: true,
    config: {
      colors: base.colors,
      glass: base.glass,
      geometry: base.geometry,
      layout: base.layout,
      typography: base.typography,
      dynamic: base.dynamic,
      customCss: extraCss,
    },
  };
}
