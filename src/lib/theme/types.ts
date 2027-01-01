export type SurfaceMode = 'glass' | 'solid' | 'neon';
export type GlassMaterial = 'regular' | 'clear' | 'thick' | 'crystal';
export type BackdropStyle = 'mesh' | 'orbs' | 'aurora' | 'grid' | 'gradient' | 'solid';
export type GridOverlay = 'none' | 'subtle' | 'technical';
export type SidebarPosition = 'left' | 'right' | 'hidden';
export type EntriesLayout = 'list' | 'grid-2' | 'grid-3' | 'compact';
export type ListStyle = 'cards' | 'lines' | 'stripes';
export type TitleCase = 'normal' | 'upper' | 'lower';
export type DensityMode = 'compact' | 'normal' | 'cozy' | 'spacious';
export type ContainerWidth = 'narrow' | 'normal' | 'wide' | 'full';
export type MotionMode = 'fluid' | 'subtle' | 'none';
export type DynamicMode = 'none' | 'daylight' | 'spectrum';
export type DaylightPeriod = 'clock' | 'morning' | 'day' | 'evening' | 'night';
export type FontPreset = 'system' | 'geometric' | 'editorial' | 'mono' | 'humanist' | 'custom';
export type ThemeCategory = 'nexo' | 'glass' | 'dark' | 'light' | 'special' | 'custom';

export interface ThemeColors {
  bgTop: string;
  bgBottom: string;
  bgGlow: string;
  accent: string;
  accent2: string;
  ink: string;
  text: string;
  muted: string;
  faint: string;
  panel: string;
  panelBorder: string;
  raised: string;
  hover: string;
  popup: string;
}

export interface ThemeGlass {
  liquidGlass: boolean;  // Master ON/OFF switch for Liquid Glass across all themes
  surfaceMode: SurfaceMode;
  material: GlassMaterial;
  blur: number;          // 0 - 48 px
  panelOpacity: number;  // 0.08 - 0.96
  cardOpacity: number;   // 0.06 - 0.96
  saturation: number;    // 100 - 240 %
  rimOpacity: number;    // 0 - 1
  glowIntensity: number; // 0 - 1
  frostGrain: boolean;
  backdropStyle: BackdropStyle;
  movingBackdrop: boolean;
  gridOverlay: GridOverlay;
  wallpaperDataUrl: string;
  wallpaperOpacity: number; // 0 - 1
  wallpaperDim: number;     // 0 - 0.9
  wallpaperBlur: number;    // 0 - 32 px
}

export interface ThemeGeometry {
  panelRadius: number;   // 0 - 40 px
  cardRadius: number;    // 0 - 32 px
  buttonRadius: number;  // 0 - 30 px
  inputRadius: number;   // 0 - 24 px
  avatarRadius: number;  // 0 - 24 px (24 = full circle feel)
  gap: number;           // 4 - 24 px
  sidebarWidth: number;  // 220 - 320 px
  density: DensityMode;
  containerWidth: ContainerWidth;
}

export interface ThemeLayout {
  sidebarPosition: SidebarPosition;
  entriesLayout: EntriesLayout;
  listStyle: ListStyle;
  panelTitles: boolean;
  showAvatars: boolean;
  showDomains: boolean;
  showTags: boolean;
  adaptiveLogo: boolean;
  motion: MotionMode;
}

export interface ThemeTypography {
  fontPreset: FontPreset;
  titleFontPreset: FontPreset;
  customFont: string;
  customTitleFont: string;
  titleCase: TitleCase;
  fontScale: number; // 0.85 - 1.2
}

export interface ThemeDynamic {
  mode: DynamicMode;
  daylightPeriod: DaylightPeriod;
  spectrumSpeed: number; // 1 - 10
}

export interface ThemeConfig {
  activePresetId: string;
  colors: ThemeColors;
  glass: ThemeGlass;
  geometry: ThemeGeometry;
  layout: ThemeLayout;
  typography: ThemeTypography;
  dynamic: ThemeDynamic;
  customCss: string;
}

export interface ThemePreset {
  id: string;
  name: string;
  author: string;
  about: string;
  category: ThemeCategory;
  badge?: string;
  isUserTheme?: boolean;
  config: Omit<ThemeConfig, 'activePresetId' | 'customCss'> & { customCss?: string };
}
