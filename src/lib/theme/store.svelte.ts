import type {
  DaylightPeriod,
  ThemeConfig,
  ThemeGlass,
  ThemePreset,
} from './types';
import {
  BUILTIN_PRESETS,
  DEFAULT_PRESET,
  NEXO_LOGO_COLORS,
  cloneThemeConfig,
} from './presets';
import {
  hexToRgbTriplet,
  hslToHex,
  isLightHex,
  mixHex,
  pickReadableInk,
  resolveFontFamily,
} from './cssCodec';

const STORAGE_KEY = 'nexo.theme.config.v2';
const LEGACY_STORAGE_KEY = 'nexo.theme.config.v1';
const CUSTOM_THEMES_KEY = 'nexo.theme.customPresets.v1';
const CUSTOM_CSS_STYLE_ID = 'nexo-user-custom-css';

// Daylight sky schedule inspired by Mystify's daylight.css
const DAYLIGHT_SKY: Array<[number, string, string, string]> = [
  [0, '#090D1F', '#151A36', '#A9B8FF'],
  [5, '#12183A', '#3B2B56', '#C9B4FF'],
  [7, '#2A4373', '#A6596C', '#FFB48A'],
  [10, '#1D4F85', '#2F6E96', '#FFE07A'],
  [15, '#1B4A80', '#33698A', '#F7C325'],
  [18, '#34305F', '#A1504D', '#FFB07A'],
  [20, '#1C1D46', '#5A3360', '#F3A6C8'],
  [24, '#090D1F', '#151A36', '#A9B8FF'],
];

const PERIOD_HOURS: Record<Exclude<DaylightPeriod, 'clock'>, number> = {
  morning: 7.5,
  day: 12.5,
  evening: 18.2,
  night: 23,
};

function ensureLiquidGlassOptics(glass: ThemeGlass, light: boolean): ThemeGlass {
  const next = { ...glass, liquidGlass: true };
  if (next.surfaceMode === 'solid') {
    next.surfaceMode = 'glass';
  }
  if (next.blur < 10) {
    next.blur = 26;
  }
  if (next.panelOpacity > 0.82) {
    next.panelOpacity = light ? 0.64 : 0.56;
  }
  if (next.cardOpacity > 0.78) {
    next.cardOpacity = light ? 0.56 : 0.46;
  }
  if (next.saturation < 130) {
    next.saturation = 175;
  }
  if (next.rimOpacity < 0.45) {
    next.rimOpacity = 0.84;
  }
  if (next.glowIntensity < 0.3) {
    next.glowIntensity = 0.6;
  }
  if (next.backdropStyle === 'solid') {
    next.backdropStyle = 'mesh';
  }
  return next;
}

function mergeConfig(saved: Partial<ThemeConfig> | null): ThemeConfig {
  const base = cloneThemeConfig(DEFAULT_PRESET);
  if (!saved || typeof saved !== 'object') return base;
  const colors = { ...base.colors, ...(saved.colors ?? {}) };
  const rawGlass = { ...base.glass, ...(saved.glass ?? {}) };
  const inferredLiquidGlass =
    typeof saved.glass?.liquidGlass === 'boolean'
      ? saved.glass.liquidGlass
      : saved.glass?.surfaceMode !== 'solid';
  const glass = inferredLiquidGlass
    ? ensureLiquidGlassOptics(rawGlass, isLightHex(colors.bgTop))
    : { ...rawGlass, liquidGlass: false };

  return {
    activePresetId: typeof saved.activePresetId === 'string' ? saved.activePresetId : base.activePresetId,
    colors,
    glass,
    geometry: { ...base.geometry, ...(saved.geometry ?? {}) },
    layout: { ...base.layout, ...(saved.layout ?? {}) },
    typography: { ...base.typography, ...(saved.typography ?? {}) },
    dynamic: { ...base.dynamic, ...(saved.dynamic ?? {}) },
    customCss: typeof saved.customCss === 'string' ? saved.customCss : '',
  };
}

function readStorage<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return null;
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

function writeStorage(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Ignore storage quota errors (e.g. overly large wallpaper)
  }
}

function loadInitialConfig(): ThemeConfig {
  const v2 = readStorage<Partial<ThemeConfig>>(STORAGE_KEY);
  if (v2) return mergeConfig(v2);

  const v1 = readStorage<Partial<ThemeConfig>>(LEGACY_STORAGE_KEY);
  if (!v1) return cloneThemeConfig(DEFAULT_PRESET);

  const migrated = mergeConfig(v1);
  // Upgrade legacy v1 12px box inputs/buttons to Mystify capsule defaults unless using a sharp preset
  const matchingPreset = BUILTIN_PRESETS.find((p) => p.id === migrated.activePresetId);
  if (
    migrated.geometry.inputRadius === 12 &&
    migrated.geometry.buttonRadius === 12 &&
    matchingPreset
  ) {
    migrated.geometry = { ...matchingPreset.config.geometry };
  }
  writeStorage(STORAGE_KEY, migrated);
  return migrated;
}

class ThemeEngine {
  config = $state<ThemeConfig>(loadInitialConfig());
  userPresets = $state<ThemePreset[]>(readStorage<ThemePreset[]>(CUSTOM_THEMES_KEY) ?? []);
  private dynamicTimer: ReturnType<typeof setInterval> | null = null;
  private spectrumHue = 42; // starts near Nexo gold

  get allPresets(): ThemePreset[] {
    return [...BUILTIN_PRESETS, ...this.userPresets];
  }

  get isLight(): boolean {
    return isLightHex(this.config.colors.bgTop);
  }

  init(): void {
    this.applyToDom();
    this.syncDynamicTimer();
  }

  private persist(): void {
    writeStorage(STORAGE_KEY, this.config);
    this.applyToDom();
    this.syncDynamicTimer();
  }

  applyPreset(preset: ThemePreset): void {
    const keepLiquidGlass = this.config.glass.liquidGlass;
    const next = cloneThemeConfig(preset);
    if (keepLiquidGlass) {
      next.glass = ensureLiquidGlassOptics(next.glass, isLightHex(next.colors.bgTop));
    } else {
      next.glass.liquidGlass = false;
    }
    this.config = next;
    this.persist();
  }

  setLiquidGlass(enabled: boolean): void {
    if (enabled) {
      this.config.glass = ensureLiquidGlassOptics(this.config.glass, this.isLight);
    } else {
      this.config.glass = {
        ...this.config.glass,
        liquidGlass: false,
      };
    }
    this.persist();
  }

  toggleLiquidGlass(): boolean {
    const next = !this.config.glass.liquidGlass;
    this.setLiquidGlass(next);
    return next;
  }

  applyLogoIdentityColors(): void {
    this.config.colors = {
      ...this.config.colors,
      bgTop: '#24272E',
      bgBottom: '#111216',
      bgGlow: NEXO_LOGO_COLORS.goldPrimary,
      accent: NEXO_LOGO_COLORS.goldPrimary,
      accent2: NEXO_LOGO_COLORS.goldLight,
      ink: NEXO_LOGO_COLORS.obsidianBottom,
      text: NEXO_LOGO_COLORS.platinumTop,
      muted: NEXO_LOGO_COLORS.platinumDim,
      faint: '#8E929B',
      panel: '#1C1E24',
      panelBorder: NEXO_LOGO_COLORS.rimLight,
      raised: '#262931',
      hover: '#323640',
      popup: '#1A1C22',
    };
    this.config.dynamic.mode = 'none';
    this.persist();
  }

  updateColors(patch: Partial<ThemeConfig['colors']>): void {
    this.config.colors = { ...this.config.colors, ...patch };
    if (patch.accent && !patch.ink) {
      this.config.colors.ink = pickReadableInk(patch.accent);
    }
    this.persist();
  }

  updateGlass(patch: Partial<ThemeConfig['glass']>): void {
    let merged: ThemeGlass = { ...this.config.glass, ...patch };
    if (patch.liquidGlass === true) {
      merged = ensureLiquidGlassOptics(merged, this.isLight);
    } else if (patch.liquidGlass === false) {
      merged.liquidGlass = false;
    } else if (patch.surfaceMode === 'solid') {
      merged.liquidGlass = false;
    } else if (
      patch.surfaceMode === 'glass' ||
      (!this.config.glass.liquidGlass && typeof patch.blur === 'number' && patch.blur > 0)
    ) {
      merged = ensureLiquidGlassOptics(merged, this.isLight);
    }
    this.config.glass = merged;
    this.persist();
  }

  updateGeometry(patch: Partial<ThemeConfig['geometry']>): void {
    this.config.geometry = { ...this.config.geometry, ...patch };
    this.persist();
  }

  updateLayout(patch: Partial<ThemeConfig['layout']>): void {
    this.config.layout = { ...this.config.layout, ...patch };
    this.persist();
  }

  updateTypography(patch: Partial<ThemeConfig['typography']>): void {
    this.config.typography = { ...this.config.typography, ...patch };
    this.persist();
  }

  updateDynamic(patch: Partial<ThemeConfig['dynamic']>): void {
    this.config.dynamic = { ...this.config.dynamic, ...patch };
    this.persist();
  }

  updateCustomCss(css: string): void {
    this.config.customCss = css;
    this.persist();
  }

  saveAsUserPreset(name: string, about = 'Tema personalizado creado en Nexo.'): ThemePreset {
    const cleanName = name.trim() || `Mi Tema ${this.userPresets.length + 1}`;
    const preset: ThemePreset = {
      id: `user-${Date.now().toString(36)}`,
      name: cleanName,
      author: 'Tú',
      about: about.trim() || 'Tema personalizado creado en Nexo.',
      category: 'custom',
      badge: 'Tuyo',
      isUserTheme: true,
      config: {
        colors: { ...this.config.colors },
        glass: { ...this.config.glass },
        geometry: { ...this.config.geometry },
        layout: { ...this.config.layout },
        typography: { ...this.config.typography },
        dynamic: { ...this.config.dynamic },
        customCss: this.config.customCss,
      },
    };
    this.userPresets = [preset, ...this.userPresets];
    this.config.activePresetId = preset.id;
    writeStorage(CUSTOM_THEMES_KEY, this.userPresets);
    this.persist();
    return preset;
  }

  addAndApplyPreset(preset: ThemePreset): void {
    this.userPresets = [preset, ...this.userPresets.filter((p) => p.id !== preset.id)];
    writeStorage(CUSTOM_THEMES_KEY, this.userPresets);
    this.applyPreset(preset);
  }

  deleteUserPreset(id: string): void {
    this.userPresets = this.userPresets.filter((p) => p.id !== id);
    writeStorage(CUSTOM_THEMES_KEY, this.userPresets);
  }

  importFullJson(jsonRaw: string): void {
    const parsed = JSON.parse(jsonRaw) as Partial<ThemeConfig>;
    this.config = mergeConfig(parsed);
    this.persist();
  }

  exportFullJson(): string {
    return JSON.stringify(this.config, null, 2);
  }

  resetAll(): void {
    this.config = cloneThemeConfig(DEFAULT_PRESET);
    this.persist();
  }

  private computeDynamicOverrides(): Partial<ThemeConfig['colors']> | null {
    const { mode, daylightPeriod } = this.config.dynamic;
    if (mode === 'daylight') {
      const now = new Date();
      const hour =
        daylightPeriod === 'clock'
          ? now.getHours() + now.getMinutes() / 60
          : PERIOD_HOURS[daylightPeriod];
      const nextIdx = DAYLIGHT_SKY.findIndex((s) => s[0] > hour);
      const safeNext = nextIdx <= 0 ? 1 : nextIdx;
      const from = DAYLIGHT_SKY[safeNext - 1];
      const to = DAYLIGHT_SKY[safeNext];
      const t = (hour - from[0]) / Math.max(0.01, to[0] - from[0]);
      const bgTop = mixHex(from[1], to[1], t);
      const bgBottom = mixHex(from[2], to[2], t);
      const accent = mixHex(from[3], to[3], t);
      return {
        bgTop,
        bgBottom,
        bgGlow: accent,
        accent,
        accent2: mixHex(accent, '#FFFFFF', 0.3),
        ink: pickReadableInk(accent),
      };
    }

    if (mode === 'spectrum') {
      const accent = hslToHex(this.spectrumHue, 0.92, 0.64);
      const accent2 = hslToHex(this.spectrumHue + 38, 0.92, 0.66);
      return {
        accent,
        accent2,
        bgGlow: accent,
        panelBorder: accent,
        ink: pickReadableInk(accent),
      };
    }

    return null;
  }

  private syncDynamicTimer(): void {
    if (this.dynamicTimer !== null) {
      clearInterval(this.dynamicTimer);
      this.dynamicTimer = null;
    }

    if (this.config.dynamic.mode === 'daylight') {
      this.dynamicTimer = setInterval(() => this.applyToDom(), 60_000);
    } else if (this.config.dynamic.mode === 'spectrum') {
      this.dynamicTimer = setInterval(() => {
        this.spectrumHue = (this.spectrumHue + this.config.dynamic.spectrumSpeed * 3.5) % 360;
        this.applyToDom();
      }, 1800);
    }
  }

  applyToDom(): void {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    const dyn = this.computeDynamicOverrides();
    const colors = dyn ? { ...this.config.colors, ...dyn } : this.config.colors;
    const { glass, geometry, layout, typography } = this.config;

    const light = isLightHex(colors.bgTop);

    // Core color tokens + RGB triplets for alpha composition
    const set = (name: string, value: string) => root.style.setProperty(name, value);
    set('--bg-top', colors.bgTop);
    set('--bg-bottom', colors.bgBottom);
    set('--bg-glow', colors.bgGlow);
    set('--bg-glow-rgb', hexToRgbTriplet(colors.bgGlow));
    set('--accent', colors.accent);
    set('--accent-rgb', hexToRgbTriplet(colors.accent));
    set('--accent-2', colors.accent2);
    set('--accent-2-rgb', hexToRgbTriplet(colors.accent2));
    set('--ink', colors.ink);
    set('--text', colors.text);
    set('--text-rgb', hexToRgbTriplet(colors.text));
    set('--muted', colors.muted);
    set('--faint', colors.faint);
    set('--panel', colors.panel);
    set('--panel-rgb', hexToRgbTriplet(colors.panel));
    set('--panel-border', colors.panelBorder);
    set('--panel-border-rgb', hexToRgbTriplet(colors.panelBorder));
    set('--raised', colors.raised);
    set('--raised-rgb', hexToRgbTriplet(colors.raised));
    set('--hover', colors.hover);
    set('--hover-rgb', hexToRgbTriplet(colors.hover));
    set('--popup', colors.popup);
    set('--popup-rgb', hexToRgbTriplet(colors.popup));

    // Adaptive specular, refraction moat & contrast tokens (Mystify rust-glass meniscus)
    set('--specular-rgb', '255, 255, 255');
    set('--edge-rgb', light ? '15, 23, 42' : '255, 255, 255');
    set('--shadow-rgb', light ? '15, 23, 42' : '2, 4, 10');
    set('--glass-moat-rgb', light ? '15, 23, 42' : '0, 0, 0');
    set('--glass-moat-alpha', light ? '0.13' : '0.44');
    set('--input-bg', light ? 'rgba(255, 255, 255, 0.72)' : 'rgba(255, 255, 255, 0.075)');
    set('--input-bg-focus', light ? 'rgba(255, 255, 255, 0.9)' : 'rgba(255, 255, 255, 0.11)');
    set('--subtle-fill', light ? 'rgba(15, 23, 42, 0.055)' : 'rgba(255, 255, 255, 0.065)');
    set('--subtle-fill-hover', light ? 'rgba(15, 23, 42, 0.105)' : 'rgba(255, 255, 255, 0.115)');
    set('--subtle-border', light ? 'rgba(15, 23, 42, 0.14)' : 'rgba(255, 255, 255, 0.14)');

    // Glass optical tokens (inspired by rust-glass material.rs)
    const isGlass = glass.liquidGlass;
    const materialBoost =
      glass.material === 'clear'
        ? { blurMul: 0.75, opMul: 0.68, rimMul: 1.15 }
        : glass.material === 'thick'
          ? { blurMul: 1.25, opMul: 1.28, rimMul: 0.85 }
          : glass.material === 'crystal'
            ? { blurMul: 1.15, opMul: 0.82, rimMul: 1.35 }
            : { blurMul: 1, opMul: 1, rimMul: 1 };

    const effBlur = !isGlass ? 0 : Math.min(54, Math.round(glass.blur * materialBoost.blurMul));
    const effPanelOp = !isGlass
      ? 1
      : Math.min(0.95, Math.max(0.08, glass.panelOpacity * materialBoost.opMul));
    const effCardOp = !isGlass
      ? 1
      : Math.min(0.94, Math.max(0.06, glass.cardOpacity * materialBoost.opMul));
    const effRim = !isGlass ? 0 : Math.min(1, glass.rimOpacity * materialBoost.rimMul);
    const effGlow = !isGlass ? glass.glowIntensity * 0.22 : glass.glowIntensity;

    set('--glass-blur', `${effBlur}px`);
    set('--glass-panel-opacity', effPanelOp.toFixed(3));
    set('--glass-card-opacity', effCardOp.toFixed(3));
    set('--glass-saturation', isGlass ? `${glass.saturation}%` : '100%');
    set('--glass-rim-opacity', effRim.toFixed(3));
    set('--glow-intensity', effGlow.toFixed(3));

    // Wallpaper tokens
    if (glass.wallpaperDataUrl) {
      set('--wallpaper-image', `url("${glass.wallpaperDataUrl}")`);
      set('--wallpaper-opacity', glass.wallpaperOpacity.toFixed(3));
      set('--wallpaper-dim', glass.wallpaperDim.toFixed(3));
      set('--wallpaper-blur', `${glass.wallpaperBlur}px`);
    } else {
      set('--wallpaper-image', 'none');
      set('--wallpaper-opacity', '0');
      set('--wallpaper-dim', '0');
      set('--wallpaper-blur', '0px');
    }

    // Geometry & Spacing (capsule pill support when buttonRadius >= 24 or inputRadius >= 22)
    set('--panel-radius', `${geometry.panelRadius}px`);
    set('--card-radius', `${geometry.cardRadius}px`);
    set('--button-radius', geometry.buttonRadius >= 24 ? '9999px' : `${geometry.buttonRadius}px`);
    set('--input-radius', geometry.inputRadius >= 22 ? '9999px' : `${geometry.inputRadius}px`);
    set('--textarea-radius', `${Math.min(20, geometry.inputRadius)}px`);
    set('--avatar-radius', geometry.avatarRadius >= 24 ? '9999px' : `${geometry.avatarRadius}px`);
    set('--gap', `${geometry.gap}px`);
    set('--sidebar-width', `${geometry.sidebarWidth}px`);

    const containerMap = {
      narrow: '820px',
      normal: '960px',
      wide: '1220px',
      full: '100%',
    };
    set('--container-max', containerMap[geometry.containerWidth]);

    const densityMap = {
      compact: { padY: '8px', padX: '12px', avatar: '34px' },
      normal: { padY: '13px', padX: '16px', avatar: '44px' },
      cozy: { padY: '16px', padX: '20px', avatar: '48px' },
      spacious: { padY: '20px', padX: '24px', avatar: '52px' },
    };
    const d = densityMap[geometry.density];
    set('--card-pad-y', d.padY);
    set('--card-pad-x', d.padX);
    set('--avatar-size', d.avatar);

    // Typography
    const bodyFont = resolveFontFamily(typography.fontPreset, typography.customFont);
    const titleFont = resolveFontFamily(typography.titleFontPreset, typography.customTitleFont);
    set('--font-body', bodyFont);
    set('--font-display', titleFont);
    set('--font-scale', String(typography.fontScale));
    set(
      '--title-transform',
      typography.titleCase === 'upper'
        ? 'uppercase'
        : typography.titleCase === 'lower'
          ? 'lowercase'
          : 'none'
    );
    set('--title-tracking', typography.titleCase === 'upper' ? '0.07em' : '-0.02em');

    // Data attributes for structural CSS rules
    root.dataset.liquidGlass = isGlass ? 'on' : 'off';
    root.dataset.surface = !isGlass
      ? glass.surfaceMode === 'neon'
        ? 'neon'
        : 'solid'
      : glass.surfaceMode === 'solid'
        ? 'glass'
        : glass.surfaceMode;
    root.dataset.glassMaterial = glass.material;
    root.dataset.backdrop = glass.backdropStyle;
    root.dataset.movingBackdrop = glass.movingBackdrop ? 'on' : 'off';
    root.dataset.gridOverlay = glass.gridOverlay;
    root.dataset.frostGrain = glass.frostGrain ? 'on' : 'off';
    root.dataset.listStyle = layout.listStyle;
    root.dataset.panelTitles = layout.panelTitles ? 'on' : 'off';
    root.dataset.motion = layout.motion;
    root.dataset.themeMode = light ? 'light' : 'dark';
    root.style.colorScheme = light ? 'light' : 'dark';
    root.classList.toggle('dark', !light);

    // Update browser/Android theme-color meta tag
    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) {
      metaTheme.setAttribute('content', colors.bgTop);
    }

    // Inject live Custom CSS
    let styleEl = document.getElementById(CUSTOM_CSS_STYLE_ID) as HTMLStyleElement | null;
    if (!styleEl) {
      styleEl = document.createElement('style');
      styleEl.id = CUSTOM_CSS_STYLE_ID;
      document.head.appendChild(styleEl);
    }
    styleEl.textContent = this.config.customCss;
  }
}

export const themeEngine = new ThemeEngine();
