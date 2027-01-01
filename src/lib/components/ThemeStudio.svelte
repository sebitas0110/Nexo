<script lang="ts">
  import { themeEngine } from '../theme/store.svelte';
  import { ACCENT_SWATCHES } from '../theme/presets';
  import { exportThemeToCss, importThemeFromCss } from '../theme/cssCodec';
  import type {
    BackdropStyle,
    ContainerWidth,
    DaylightPeriod,
    DensityMode,
    DynamicMode,
    EntriesLayout,
    FontPreset,
    GlassMaterial,
    GridOverlay,
    ListStyle,
    MotionMode,
    SidebarPosition,
    ThemeCategory,
    ThemeColors,
    TitleCase,
  } from '../theme/types';
  import Icons, { type IconName } from './Icons.svelte';

  interface Props {
    onClose: () => void;
    onNotify?: (msg: string) => void;
  }

  let { onClose, onNotify }: Props = $props();

  type StudioTab = 'gallery' | 'glass' | 'colors' | 'shapes' | 'layout' | 'code';

  let activeTab = $state<StudioTab>('gallery');
  let categoryFilter = $state<'all' | ThemeCategory>('all');
  let peeking = $state(false);

  // Save custom theme state
  let showSaveBox = $state(false);
  let newThemeName = $state('');
  let newThemeAbout = $state('');
  let showCustomGuide = $state(false);
  let copiedStarterCss = $state(false);

  // Code / Import state
  let importCssText = $state('');
  let codeFeedback = $state('');
  let codeError = $state('');

  let cfg = $derived(themeEngine.config);
  let allPresets = $derived(themeEngine.allPresets);
  let userPresetsCount = $derived(themeEngine.userPresets.length);

  let filteredPresets = $derived.by(() => {
    if (categoryFilter === 'all') return allPresets;
    return allPresets.filter((p) => p.category === categoryFilter);
  });

  let activePresetName = $derived.by(() => {
    const found = allPresets.find((p) => p.id === cfg.activePresetId);
    return found ? found.name : 'Personalizado';
  });

  const TABS: Array<{ id: StudioTab; label: string; icon: IconName }> = [
    { id: 'gallery', label: 'Temas', icon: 'palette' },
    { id: 'glass', label: 'Cristal', icon: 'droplet' },
    { id: 'colors', label: 'Colores', icon: 'wand' },
    { id: 'shapes', label: 'Formas', icon: 'sliders' },
    { id: 'layout', label: 'Diseño', icon: 'layout' },
    { id: 'code', label: 'CSS', icon: 'code' },
  ];

  const CATEGORY_FILTERS: Array<{ id: 'all' | ThemeCategory; label: string }> = [
    { id: 'all', label: 'Todos' },
    { id: 'nexo', label: 'Logo Nexo' },
    { id: 'glass', label: 'Atmósfera' },
    { id: 'dark', label: 'Oscuros' },
    { id: 'light', label: 'Claros' },
    { id: 'special', label: 'Especiales' },
    { id: 'custom', label: 'Mis temas' },
  ];

  const COLOR_FIELDS: Array<{ key: keyof ThemeColors; label: string; hint: string }> = [
    { key: 'bgTop', label: 'Fondo superior', hint: '--bg-top' },
    { key: 'bgBottom', label: 'Fondo inferior', hint: '--bg-bottom' },
    { key: 'bgGlow', label: 'Halo ambiental', hint: '--bg-glow' },
    { key: 'accent', label: 'Acento principal', hint: '--accent' },
    { key: 'accent2', label: 'Acento secundario', hint: '--accent-2' },
    { key: 'ink', label: 'Texto sobre acento', hint: '--ink' },
    { key: 'text', label: 'Texto principal', hint: '--text' },
    { key: 'muted', label: 'Texto secundario', hint: '--muted' },
    { key: 'faint', label: 'Texto tenue', hint: '--faint' },
    { key: 'panel', label: 'Paneles y sidebar', hint: '--panel' },
    { key: 'panelBorder', label: 'Borde de paneles', hint: '--panel-border' },
    { key: 'raised', label: 'Tarjetas', hint: '--raised' },
    { key: 'hover', label: 'Tarjetas (hover)', hint: '--hover' },
    { key: 'popup', label: 'Modales y menús', hint: '--popup' },
  ];

  const STARTER_THEME_CSS = `/*
 * @name Mi Tema Esmeralda
 * @author Tu Nombre
 * @layout glass
 * @about Mi primer tema personalizado para Nexo.
 */

:root {
  --bg-top: #102826;
  --bg-bottom: #081214;
  --bg-glow: #34D399;
  --accent: #34D399;
  --accent-2: #6EE7B7;
  --ink: #061A14;
  --text: #F0FDF9;
  --muted: #A7CFC4;
  --faint: #6A948A;
  --panel: #0F2022;
  --panel-border: #3B7A6E;
  --raised: #162D2F;
  --hover: #1F3D40;
  --popup: #112426;

  --liquid-glass: on;
  --glass-material: crystal;
  --backdrop-style: orbs;
  --blur: 28px;
  --glass-opacity: 0.52;
  --surface-opacity: 0.42;
  --panel-radius: 26px;
  --card-radius: 20px;
  --button-radius: 24px;
  --input-radius: 24px;
}`;

  async function copyStarterTemplate() {
    await navigator.clipboard.writeText(STARTER_THEME_CSS);
    copiedStarterCss = true;
    notify('Plantilla base .css copiada al portapapeles');
    setTimeout(() => {
      copiedStarterCss = false;
    }, 2000);
  }

  function openStarterInCodeTab() {
    importCssText = STARTER_THEME_CSS;
    codeError = '';
    codeFeedback = 'Plantilla cargada abajo. Edita los colores y pulsa «Importar y aplicar tema CSS».';
    activeTab = 'code';
  }

  function notify(msg: string) {
    onNotify?.(msg);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  function handleSavePreset() {
    const saved = themeEngine.saveAsUserPreset(newThemeName, newThemeAbout);
    newThemeName = '';
    newThemeAbout = '';
    showSaveBox = false;
    categoryFilter = 'custom';
    notify(`Tema «${saved.name}» guardado en tu galería`);
  }

  function handleWallpaperUpload(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const maxSide = 1440;
        const scale = Math.min(1, maxSide / Math.max(img.width, img.height));
        const w = Math.max(1, Math.round(img.width * scale));
        const h = Math.max(1, Math.round(img.height * scale));
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, w, h);
        const dataUrl = canvas.toDataURL('image/jpeg', 0.8);
        themeEngine.updateGlass({
          wallpaperDataUrl: dataUrl,
          wallpaperOpacity: Math.max(0.35, cfg.glass.wallpaperOpacity),
        });
        notify('Fondo de pantalla aplicado');
      };
      if (typeof reader.result === 'string') {
        img.src = reader.result;
      }
    };
    reader.readAsDataURL(file);
    input.value = '';
  }

  async function copyExportedCss() {
    const css = exportThemeToCss(cfg, {
      name: activePresetName,
      author: 'Usuario Nexo',
      about: 'Exportado desde el Estudio de Personalización de Nexo.',
    });
    await navigator.clipboard.writeText(css);
    codeError = '';
    codeFeedback = 'Código .css copiado al portapapeles (compatible con Mystify/Nexo).';
    notify('Tema .css copiado');
  }

  function downloadExportedCss() {
    const css = exportThemeToCss(cfg, {
      name: activePresetName,
      author: 'Usuario Nexo',
      about: 'Exportado desde Nexo.',
    });
    const slug = activePresetName.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'nexo-theme';
    const a = document.createElement('a');
    a.href = `data:text/css;charset=utf-8,${encodeURIComponent(css)}`;
    a.download = `${slug}.css`;
    a.click();
    codeError = '';
    codeFeedback = `Archivo ${slug}.css descargado.`;
  }

  function handleImportCssText() {
    codeError = '';
    codeFeedback = '';
    const trimmed = importCssText.trim();
    if (!trimmed) {
      codeError = 'Pega el contenido de un archivo .css de Mystify/Nexo o un respaldo .json.';
      return;
    }
    try {
      if (trimmed.startsWith('{')) {
        themeEngine.importFullJson(trimmed);
        importCssText = '';
        codeFeedback = 'Perfil JSON restaurado y aplicado.';
        notify('Perfil JSON importado');
      } else {
        const preset = importThemeFromCss(trimmed);
        themeEngine.addAndApplyPreset(preset);
        importCssText = '';
        codeFeedback = `Tema «${preset.name}» importado y aplicado.`;
        notify(`Tema «${preset.name}» importado`);
      }
    } catch (err) {
      codeError = `No se pudo importar: ${String(err)}`;
    }
  }

  function handleImportCssFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== 'string') return;
      try {
        if (file.name.endsWith('.json')) {
          themeEngine.importFullJson(reader.result);
          codeError = '';
          codeFeedback = 'Perfil JSON restaurado correctamente.';
          notify('Perfil JSON importado');
        } else {
          const preset = importThemeFromCss(reader.result);
          themeEngine.addAndApplyPreset(preset);
          codeError = '';
          codeFeedback = `Tema «${preset.name}» importado desde archivo .css.`;
          notify(`Tema «${preset.name}» importado`);
        }
      } catch (err) {
        codeError = `Archivo inválido: ${String(err)}`;
      }
    };
    reader.readAsText(file);
    input.value = '';
  }

  async function copyFullJson() {
    await navigator.clipboard.writeText(themeEngine.exportFullJson());
    codeError = '';
    codeFeedback = 'Perfil completo JSON copiado al portapapeles.';
    notify('Perfil JSON copiado');
  }

  function applyShapePreset(kind: 'squircle' | 'capsule' | 'sharp' | 'compact') {
    if (kind === 'squircle') {
      themeEngine.updateGeometry({
        panelRadius: 26,
        cardRadius: 20,
        buttonRadius: 24,
        inputRadius: 24,
        avatarRadius: 14,
        gap: 12,
        density: 'normal',
      });
    } else if (kind === 'capsule') {
      themeEngine.updateGeometry({
        panelRadius: 34,
        cardRadius: 24,
        buttonRadius: 30,
        inputRadius: 24,
        avatarRadius: 24,
        gap: 16,
        density: 'cozy',
      });
    } else if (kind === 'sharp') {
      themeEngine.updateGeometry({
        panelRadius: 0,
        cardRadius: 2,
        buttonRadius: 2,
        inputRadius: 2,
        avatarRadius: 2,
        gap: 8,
        density: 'normal',
      });
    } else {
      themeEngine.updateGeometry({
        panelRadius: 8,
        cardRadius: 6,
        buttonRadius: 6,
        inputRadius: 6,
        avatarRadius: 6,
        gap: 6,
        density: 'compact',
      });
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if peeking}
  <div class="fixed right-5 bottom-5 z-50 flex items-center gap-2">
    <button
      type="button"
      class="btn-primary shadow-xl text-xs"
      onclick={() => (peeking = false)}
    >
      <Icons name="palette" size={15} />
      <span>Volver al Estudio</span>
    </button>
    <button
      type="button"
      class="btn-glass !p-2"
      onclick={onClose}
      aria-label="Cerrar estudio de temas"
    >
      <Icons name="x" size={15} />
    </button>
  </div>
{:else}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="fixed inset-0 z-50 flex justify-end bg-black/58 backdrop-blur-sm sm:bg-black/38 sm:backdrop-blur-[3px]"
    role="dialog"
    aria-modal="true"
    aria-labelledby="studio-title"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <aside
      class="glass-studio-drawer animate-drawer-in flex h-full w-full max-w-[468px] flex-col sm:rounded-l-[var(--panel-radius)]"
    >
      <!-- Studio Header -->
      <div
        class="safe-top-header flex items-center justify-between gap-2 border-b px-5 pb-3.5"
        style="border-color: rgba(var(--panel-border-rgb), 0.32);"
      >
        <div class="flex min-w-0 items-center gap-2.5">
          <div class="accent-chip flex h-9 w-9 shrink-0 items-center justify-center rounded-xl">
            <Icons name="palette" size={17} />
          </div>
          <div class="min-w-0">
            <h2 id="studio-title" class="nexo-heading truncate text-sm font-bold">
              Estudio de Personalización
            </h2>
            <p class="truncate text-[11px] text-faint">
              Activo: <span class="text-muted font-medium">{activePresetName}</span>
            </p>
          </div>
        </div>

        <div class="flex items-center gap-1.5">
          <button
            type="button"
            class="btn-glass !px-2.5 !py-1.5 text-[11px]"
            onclick={() => (peeking = true)}
            title="Ocultar temporalmente para ver la bóveda completa"
          >
            <Icons name="eye" size={13} />
            <span class="hidden sm:inline">Ver app</span>
          </button>
          <button
            type="button"
            class="btn-glass !p-1.5"
            onclick={onClose}
            aria-label="Cerrar estudio"
          >
            <Icons name="x" size={16} />
          </button>
        </div>
      </div>

      <!-- Studio Navigation Tabs -->
      <div
        class="grid grid-cols-6 gap-1.5 border-b px-3 py-2.5"
        style="border-color: rgba(var(--panel-border-rgb), 0.32); background: rgba(var(--panel-rgb), 0.55);"
      >
        {#each TABS as tab}
          <button
            type="button"
            class="flex flex-col items-center justify-center gap-1 rounded-xl px-1 py-1.5 text-[10px] font-semibold transition-all {activeTab === tab.id
              ? 'nav-item-active'
              : 'nav-item-idle hover:border-[rgba(var(--panel-border-rgb),0.32)]'}"
            onclick={() => (activeTab = tab.id)}
          >
            <Icons name={tab.icon} size={14} />
            <span>{tab.label}</span>
          </button>
        {/each}
      </div>

      <!-- Tab Content Body -->
      <div class="safe-bottom min-h-0 flex-1 overflow-y-auto px-4 py-4 space-y-5">
        <!-- ============================================================== -->
        <!-- TAB 1: GALERÍA DE TEMAS                                         -->
        <!-- ============================================================== -->
        {#if activeTab === 'gallery'}
          <!-- Universal Liquid Glass Switch (applies to ALL themes) -->
          <section
            class="rounded-2xl border p-3.5 transition-all"
            style="border-color: {cfg.glass.liquidGlass ? 'rgba(var(--accent-rgb), 0.55)' : 'rgba(var(--panel-border-rgb), 0.36)'}; background: {cfg.glass.liquidGlass ? 'rgba(var(--accent-rgb), 0.09)' : 'rgba(var(--raised-rgb), 0.72)'};"
          >
            <div class="flex items-center justify-between gap-3">
              <div class="flex min-w-0 items-center gap-2.5">
                <span class="accent-chip flex h-8 w-8 shrink-0 items-center justify-center rounded-xl">
                  <Icons name="droplet" size={15} />
                </span>
                <div class="min-w-0">
                  <div class="flex items-center gap-1.5">
                    <span class="text-xs font-bold text-theme">Vidrio Líquido</span>
                    <span
                      class="rounded-full px-1.5 py-0.5 text-[9px] font-bold tracking-wider uppercase {cfg.glass.liquidGlass
                        ? 'accent-chip'
                        : 'glass-pill text-faint'}"
                    >
                      {cfg.glass.liquidGlass ? 'Activo' : 'Inactivo'}
                    </span>
                  </div>
                  <p class="truncate text-[11px] text-muted">
                    Funciona en todos los temas ({allPresets.length} disponibles)
                  </p>
                </div>
              </div>

              <button
                type="button"
                role="switch"
                aria-checked={cfg.glass.liquidGlass}
                aria-label="Activar o desactivar Vidrio Líquido en todos los temas"
                class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border p-0.5 transition-colors"
                style="background: {cfg.glass.liquidGlass ? 'var(--accent)' : 'rgba(var(--panel-rgb), 0.9)'}; border-color: {cfg.glass.liquidGlass ? 'var(--accent)' : 'rgba(var(--panel-border-rgb), 0.5)'};"
                onclick={() => {
                  const enabled = themeEngine.toggleLiquidGlass();
                  notify(
                    enabled
                      ? 'Vidrio Líquido activado para todos los temas'
                      : 'Vidrio Líquido desactivado (modo sólido)'
                  );
                }}
              >
                <span
                  class="h-5 w-5 rounded-full shadow-sm transition-transform"
                  style="background: {cfg.glass.liquidGlass ? 'var(--ink)' : 'var(--muted)'}; transform: translateX({cfg.glass.liquidGlass ? '20px' : '0px'});"
                ></span>
              </button>
            </div>

            {#if cfg.glass.liquidGlass}
              <div class="mt-3 flex flex-wrap items-center justify-between gap-1.5 border-t border-subtle pt-2.5">
                <div class="flex flex-wrap gap-1">
                  {#each [
                    { id: 'regular', label: 'Regular' },
                    { id: 'clear', label: 'Claro' },
                    { id: 'thick', label: 'Acrílico' },
                    { id: 'crystal', label: 'Prismático' },
                  ] as mat}
                    <button
                      type="button"
                      class="rounded-lg px-2 py-1 text-[10px] font-semibold transition-all {cfg.glass.material === mat.id
                        ? 'nav-item-active'
                        : 'glass-pill text-muted hover:text-theme'}"
                      onclick={() =>
                        themeEngine.updateGlass({ material: mat.id as GlassMaterial })}
                    >
                      {mat.label}
                    </button>
                  {/each}
                </div>
                <button
                  type="button"
                  class="text-[11px] font-semibold text-accent hover:underline"
                  onclick={() => (activeTab = 'glass')}
                >
                  Ajustar cristal →
                </button>
              </div>
            {/if}
          </section>

          <!-- Quick Identity Actions -->
          <div class="flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              class="btn-glass !px-2.5 !py-1.5 text-[11px]"
              onclick={() => {
                themeEngine.applyLogoIdentityColors();
                notify('Paleta oficial del logo Nexo aplicada');
              }}
              title="Aplica los colores oficiales del logo (Obsidiana + Titanio + Oro #F7C325) conservando tu cristal y diseño"
            >
              <Icons name="sparkles" size={13} className="text-accent" />
              <span>Colores del logo</span>
            </button>

            <button
              type="button"
              class="btn-primary !px-3 !py-1.5 text-[11px]"
              onclick={() => (showSaveBox = !showSaveBox)}
            >
              <Icons name="save" size={13} />
              <span>Guardar tema actual</span>
            </button>
          </div>

          {#if showSaveBox}
            <div class="glass-card space-y-2.5 !p-3.5">
              <div class="text-xs font-semibold text-theme">Guardar en Mis Temas</div>
              <input
                class="glass-input !py-2 text-xs"
                bind:value={newThemeName}
                placeholder="Nombre del tema (ej. Mi Nexo Dorado)"
              />
              <input
                class="glass-input !py-2 text-xs"
                bind:value={newThemeAbout}
                placeholder="Descripción breve (opcional)"
              />
              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  class="btn-glass !py-1.5 text-xs"
                  onclick={() => (showSaveBox = false)}
                >
                  Cancelar
                </button>
                <button type="button" class="btn-primary !py-1.5 text-xs" onclick={handleSavePreset}>
                  Guardar
                </button>
              </div>
            </div>
          {/if}

          <!-- Category Filter Pills -->
          <div class="flex flex-wrap gap-1.5">
            {#each CATEGORY_FILTERS as cat}
              <button
                type="button"
                class="rounded-full px-2.5 py-1 text-[11px] font-medium transition-all {categoryFilter === cat.id
                  ? 'nav-item-active'
                  : 'glass-pill text-muted hover:text-theme'}"
                onclick={() => (categoryFilter = cat.id)}
              >
                {cat.id === 'custom' && userPresetsCount > 0
                  ? `${cat.label} (${userPresetsCount})`
                  : cat.label}
              </button>
            {/each}
          </div>

          <!-- Interactive Theme Creation Guide inside "Mis temas" (collapsed by default) -->
          {#if categoryFilter === 'custom'}
            <section class="glass-card space-y-3 !p-3.5">
              <button
                type="button"
                class="flex w-full cursor-pointer items-center justify-between gap-2 text-left"
                aria-expanded={showCustomGuide}
                onclick={() => (showCustomGuide = !showCustomGuide)}
              >
                <div class="flex min-w-0 items-center gap-2">
                  <span class="accent-chip flex h-7 w-7 shrink-0 items-center justify-center rounded-lg">
                    <Icons name="wand" size={14} />
                  </span>
                  <div class="min-w-0">
                    <h3 class="truncate text-xs font-bold text-theme">
                      Cómo crear tus propios temas
                    </h3>
                    <p class="truncate text-[10px] text-faint">
                      Pulsa para ver el instructivo paso a paso o plantilla .css
                    </p>
                  </div>
                </div>
                <span
                  class="shrink-0 rounded-full px-2.5 py-1 text-[10px] font-semibold transition-colors glass-pill text-accent hover:text-theme"
                >
                  {showCustomGuide ? 'Ocultar guía' : 'Ver guía'}
                </span>
              </button>

              {#if showCustomGuide}
                <div class="space-y-3 border-t border-subtle pt-3 text-[11px] leading-relaxed text-muted">
                  <!-- Method 1: Visual Studio -->
                  <div class="space-y-2">
                    <div class="text-[10px] font-bold tracking-wider text-accent uppercase">
                      Opción 1 · Desde el editor visual (sin código)
                    </div>

                    <ol class="space-y-2">
                      <li class="flex items-start justify-between gap-2 rounded-xl border border-subtle bg-subtle px-2.5 py-2">
                        <div>
                          <strong class="text-theme">1. Paleta y contraste:</strong> elige cualquier tema como base y cambia acentos o los 14 colores (si <code class="text-accent">--bg-top</code> es claro, Nexo activa el modo claro solo).
                        </div>
                        <button
                          type="button"
                          class="btn-glass shrink-0 !px-2.5 !py-1 text-[10px]"
                          onclick={() => (activeTab = 'colors')}
                        >
                          Colores
                        </button>
                      </li>

                      <li class="flex items-start justify-between gap-2 rounded-xl border border-subtle bg-subtle px-2.5 py-2">
                        <div>
                          <strong class="text-theme">2. Vidrio Líquido y fondo:</strong> activa o apaga el cristal, elige acabado (<em>Regular, Claro, Acrílico, Prismático</em>) o sube una imagen de fondo.
                        </div>
                        <button
                          type="button"
                          class="btn-glass shrink-0 !px-2.5 !py-1 text-[10px]"
                          onclick={() => (activeTab = 'glass')}
                        >
                          Cristal
                        </button>
                      </li>

                      <li class="flex items-start justify-between gap-2 rounded-xl border border-subtle bg-subtle px-2.5 py-2">
                        <div>
                          <strong class="text-theme">3. Formas y diseño:</strong> ajusta cápsulas, esquinas, barra lateral, vista de tarjetas/líneas y tipografías.
                        </div>
                        <div class="flex shrink-0 flex-col gap-1">
                          <button
                            type="button"
                            class="btn-glass !px-2.5 !py-1 text-[10px]"
                            onclick={() => (activeTab = 'shapes')}
                          >
                            Formas
                          </button>
                          <button
                            type="button"
                            class="btn-glass !px-2.5 !py-1 text-[10px]"
                            onclick={() => (activeTab = 'layout')}
                          >
                            Diseño
                          </button>
                        </div>
                      </li>

                      <li class="flex items-center justify-between gap-2 rounded-xl border border-subtle bg-subtle px-2.5 py-2">
                        <div>
                          <strong class="text-theme">4. Guardar en tu galería:</strong> ponle nombre para conservarlo en <em>Mis temas</em> o exportarlo.
                        </div>
                        <button
                          type="button"
                          class="btn-primary shrink-0 !px-2.5 !py-1 text-[10px]"
                          onclick={() => (showSaveBox = true)}
                        >
                          Guardar
                        </button>
                      </li>
                    </ol>
                  </div>

                  <!-- Method 2: CSS Template -->
                  <div class="space-y-2 border-t border-subtle pt-2.5">
                    <div class="text-[10px] font-bold tracking-wider text-accent uppercase">
                      Opción 2 · Con código .css (compatible con Mystify)
                    </div>
                    <p class="text-[11px] text-muted">
                      Usa los comentarios <code class="text-theme">@name</code>, <code class="text-theme">@author</code> y <code class="text-theme">@about</code> junto con variables en <code class="text-theme">:root</code> (y reglas CSS extra opcionales al final):
                    </p>

                    <pre class="max-h-36 overflow-auto rounded-xl border border-subtle bg-black/30 p-2.5 font-mono text-[10px] leading-snug text-theme">{STARTER_THEME_CSS}</pre>

                    <div class="grid grid-cols-2 gap-2">
                      <button
                        type="button"
                        class="btn-glass !py-1.5 text-[11px]"
                        onclick={copyStarterTemplate}
                      >
                        <Icons name={copiedStarterCss ? 'check' : 'copy'} size={12} className="text-accent" />
                        <span>{copiedStarterCss ? 'Plantilla copiada' : 'Copiar plantilla'}</span>
                      </button>
                      <button
                        type="button"
                        class="btn-primary !py-1.5 text-[11px]"
                        onclick={openStarterInCodeTab}
                      >
                        <Icons name="code" size={12} />
                        <span>Editar e importar</span>
                      </button>
                    </div>
                  </div>
                </div>
              {/if}
            </section>
          {/if}

          <!-- Theme Preview Cards Grid -->
          {#if filteredPresets.length === 0}
            <div class="glass-card py-5 text-center text-xs text-muted">
              Aún no tienes temas guardados aquí. Abre la guía de arriba o pulsa
              <button
                type="button"
                class="font-semibold text-accent hover:underline"
                onclick={() => (showSaveBox = true)}
              >
                Guardar tema actual
              </button>
              para estrenar tu galería.
            </div>
          {:else}
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {#each filteredPresets as preset (preset.id)}
                {@const isActive = cfg.activePresetId === preset.id}
                {@const c = preset.config.colors}
                {@const g = preset.config.glass}
                <div
                  class="group relative flex flex-col overflow-hidden rounded-2xl transition-all {isActive
                    ? 'studio-card-active'
                    : 'studio-card'}"
                >
                  <button
                    type="button"
                    class="flex flex-1 flex-col text-left cursor-pointer"
                    onclick={() => {
                      themeEngine.applyPreset(preset);
                      notify(`Tema «${preset.name}» aplicado`);
                    }}
                  >
                    <!-- Live Miniature Theme Preview -->
                    <div
                      class="relative h-24 w-full overflow-hidden border-b p-2.5"
                      style="background: linear-gradient(150deg, {c.bgTop} 0%, {c.bgBottom} 100%); border-color: rgba(var(--panel-border-rgb), 0.28);"
                    >
                      <!-- Mini Ambient Glow -->
                      {#if cfg.glass.liquidGlass && Math.max(0.55, g.glowIntensity) > 0.1}
                        <div
                          class="pointer-events-none absolute -top-4 -right-4 h-16 w-16 rounded-full blur-xl"
                          style="background: {c.bgGlow}; opacity: {Math.max(0.55, g.glowIntensity) * 0.7};"
                        ></div>
                      {/if}

                      <!-- Mini Window Mockup -->
                      <div class="relative flex h-full gap-2">
                        <!-- Mini Sidebar -->
                        <div
                          class="flex w-10 flex-col gap-1.5 p-1.5"
                          style="background: {c.panel}; opacity: {cfg.glass.liquidGlass ? 0.72 : 1}; border-radius: {Math.min(10, preset.config.geometry.panelRadius / 2.5)}px; border: 1px solid {g.surfaceMode === 'neon' ? c.panelBorder : cfg.glass.liquidGlass ? 'rgba(255,255,255,0.22)' : 'rgba(255,255,255,0.12)'};"
                        >
                          <div class="h-2 w-full rounded-full" style="background: {c.accent};"></div>
                          <div class="h-1.5 w-3/4 rounded-full opacity-50" style="background: {c.text};"></div>
                          <div class="h-1.5 w-2/3 rounded-full opacity-30" style="background: {c.muted};"></div>
                        </div>
                        <!-- Mini Content -->
                        <div class="flex flex-1 flex-col justify-between gap-1.5">
                          <div class="flex items-center justify-between">
                            <div class="h-2 w-16 rounded-full" style="background: {c.text}; opacity: 0.85;"></div>
                            <div
                              class="h-3.5 w-9"
                              style="background: linear-gradient(135deg, {c.accent2}, {c.accent}); border-radius: {Math.min(8, preset.config.geometry.buttonRadius / 2)}px;"
                            ></div>
                          </div>
                          <div
                            class="flex-1 p-1.5"
                            style="background: {c.raised}; opacity: {cfg.glass.liquidGlass ? 0.68 : 1}; border-radius: {Math.min(9, preset.config.geometry.cardRadius / 2)}px; border: 1px solid {g.surfaceMode === 'neon' ? c.panelBorder : cfg.glass.liquidGlass ? 'rgba(255,255,255,0.22)' : 'rgba(255,255,255,0.12)'};"
                          >
                            <div class="mb-1 h-1.5 w-14 rounded-full" style="background: {c.text}; opacity: 0.85;"></div>
                            <div class="h-1.5 w-20 rounded-full" style="background: {c.muted}; opacity: 0.65;"></div>
                          </div>
                        </div>
                      </div>

                      {#if preset.badge}
                        <span
                          class="absolute top-1.5 right-1.5 rounded-full px-1.5 py-0.5 text-[9px] font-bold tracking-wide uppercase"
                          style="background: {c.accent}; color: {c.ink};"
                        >
                          {preset.badge}
                        </span>
                      {/if}
                    </div>

                    <!-- Card Metadata -->
                    <div class="flex flex-1 flex-col justify-between p-3">
                      <div>
                        <div class="flex items-center justify-between gap-1">
                          <span class="truncate text-xs font-semibold text-theme">{preset.name}</span>
                          {#if isActive}
                            <Icons name="check" size={14} className="text-accent" />
                          {/if}
                        </div>
                        <p class="mt-1 line-clamp-2 text-[11px] leading-snug text-muted">
                          {preset.about}
                        </p>
                      </div>
                    </div>
                  </button>

                  {#if preset.isUserTheme}
                    <button
                      type="button"
                      class="absolute top-1.5 left-1.5 rounded-lg bg-black/55 p-1 text-rose-300 opacity-85 hover:bg-rose-500/80 hover:text-white"
                      onclick={() => {
                        themeEngine.deleteUserPreset(preset.id);
                        notify(`Tema «${preset.name}» eliminado`);
                      }}
                      title="Eliminar tema guardado"
                      aria-label="Eliminar tema guardado"
                    >
                      <Icons name="trash" size={11} />
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}

        <!-- ============================================================== -->
        <!-- TAB 2: CRISTAL LÍQUIDO Y FONDO (MYSTIFY RUST-GLASS INSPIRED)   -->
        <!-- ============================================================== -->
        {:else if activeTab === 'glass'}
          <!-- Master Liquid Glass Toggle + Optional Neon Frame -->
          <section class="space-y-2.5">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Interfaz de superficie
            </h3>

            <button
              type="button"
              role="switch"
              aria-checked={cfg.glass.liquidGlass}
              class="flex w-full items-center justify-between gap-3 rounded-2xl p-3.5 text-left transition-all {cfg.glass.liquidGlass
                ? 'nav-item-active'
                : 'glass-pill text-muted'}"
              onclick={() => {
                const enabled = themeEngine.toggleLiquidGlass();
                notify(
                  enabled
                    ? 'Vidrio Líquido activado para todos los temas'
                    : 'Vidrio Líquido desactivado (modo sólido)'
                );
              }}
            >
              <div class="flex min-w-0 items-center gap-2.5">
                <span class="accent-chip flex h-8 w-8 shrink-0 items-center justify-center rounded-xl">
                  <Icons name="droplet" size={15} />
                </span>
                <div class="min-w-0">
                  <div class="text-xs font-bold text-theme">Vidrio Líquido (Liquid Glass)</div>
                  <div class="text-[11px] text-muted">
                    {cfg.glass.liquidGlass
                      ? 'Cristal translúcido activo en todos los temas'
                      : 'Desactivado · Superficies sólidas sin desenfoque'}
                  </div>
                </div>
              </div>
              <span
                class="shrink-0 rounded-full px-2.5 py-1 text-[10px] font-bold uppercase {cfg.glass.liquidGlass
                  ? 'accent-chip'
                  : 'glass-pill text-faint'}"
              >
                {cfg.glass.liquidGlass ? 'ON' : 'OFF'}
              </span>
            </button>

            <button
              type="button"
              class="flex w-full items-center justify-between gap-3 rounded-xl px-3.5 py-2.5 text-left text-xs font-medium transition-all {cfg.glass.surfaceMode === 'neon'
                ? 'nav-item-active'
                : 'glass-pill text-muted'}"
              onclick={() =>
                themeEngine.updateGlass({
                  surfaceMode: cfg.glass.surfaceMode === 'neon' ? 'glass' : 'neon',
                  liquidGlass: cfg.glass.liquidGlass,
                })}
            >
              <div>
                <div class="text-xs font-semibold text-theme">Marcos luminosos (Neón)</div>
                <div class="text-[10px] text-faint">
                  Combina bordes brillantes con Vidrio Líquido o modo sólido
                </div>
              </div>
              <span class="text-[10px] font-bold uppercase">
                {cfg.glass.surfaceMode === 'neon' ? 'ON' : 'OFF'}
              </span>
            </button>
          </section>

          <!-- Liquid Glass Optical Material -->
          {#if cfg.glass.liquidGlass}
            <section class="space-y-2.5">
              <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
                Material óptico del cristal
              </h3>
              <div class="grid grid-cols-2 gap-2">
                {#each [
                  { id: 'regular', label: 'Regular', desc: 'Equilibrio clásico' },
                  { id: 'clear', label: 'Transparente', desc: 'Gota líquida sutil' },
                  { id: 'thick', label: 'Acrílico grueso', desc: 'Más esmerilado' },
                  { id: 'crystal', label: 'Cristal prismático', desc: 'Bordes refractivos' },
                ] as mat}
                  <button
                    type="button"
                    class="rounded-xl px-3 py-2 text-left transition-all {cfg.glass.material === mat.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted hover:text-theme'}"
                    onclick={() =>
                      themeEngine.updateGlass({ material: mat.id as GlassMaterial })}
                  >
                    <div class="text-xs font-semibold text-theme">{mat.label}</div>
                    <div class="text-[10px] text-faint">{mat.desc}</div>
                  </button>
                {/each}
              </div>
            </section>
          {:else}
            <div class="glass-pill flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5 text-xs">
              <span class="text-muted">Activa Vidrio Líquido para usar los materiales y el desenfoque óptico.</span>
              <button
                type="button"
                class="shrink-0 font-semibold text-accent hover:underline"
                onclick={() => themeEngine.setLiquidGlass(true)}
              >
                Activar
              </button>
            </div>
          {/if}

          <!-- Optical Glass Sliders -->
          <section class="glass-card space-y-3.5 !p-4">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Parámetros ópticos en vivo
            </h3>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Desenfoque del cristal (Blur)</span>
                <span class="font-mono text-accent">{cfg.glass.blur}px</span>
              </div>
              <input
                type="range"
                min="0"
                max="48"
                step="1"
                value={cfg.glass.blur}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({ blur: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Opacidad de paneles</span>
                <span class="font-mono text-accent">{Math.round(cfg.glass.panelOpacity * 100)}%</span>
              </div>
              <input
                type="range"
                min="8"
                max="96"
                step="2"
                value={Math.round(cfg.glass.panelOpacity * 100)}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({
                    panelOpacity: Number(e.currentTarget.value) / 100,
                  })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Opacidad de tarjetas</span>
                <span class="font-mono text-accent">{Math.round(cfg.glass.cardOpacity * 100)}%</span>
              </div>
              <input
                type="range"
                min="6"
                max="96"
                step="2"
                value={Math.round(cfg.glass.cardOpacity * 100)}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({
                    cardOpacity: Number(e.currentTarget.value) / 100,
                  })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Saturación óptica</span>
                <span class="font-mono text-accent">{cfg.glass.saturation}%</span>
              </div>
              <input
                type="range"
                min="100"
                max="240"
                step="5"
                value={cfg.glass.saturation}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({ saturation: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Brillo de borde especular (Rim)</span>
                <span class="font-mono text-accent">{Math.round(cfg.glass.rimOpacity * 100)}%</span>
              </div>
              <input
                type="range"
                min="0"
                max="100"
                step="5"
                value={Math.round(cfg.glass.rimOpacity * 100)}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({
                    rimOpacity: Number(e.currentTarget.value) / 100,
                  })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Intensidad del halo luminoso</span>
                <span class="font-mono text-accent">{Math.round(cfg.glass.glowIntensity * 100)}%</span>
              </div>
              <input
                type="range"
                min="0"
                max="100"
                step="5"
                value={Math.round(cfg.glass.glowIntensity * 100)}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGlass({
                    glowIntensity: Number(e.currentTarget.value) / 100,
                  })}
              />
            </label>
          </section>

          <!-- Ambient Backdrop & Motion -->
          <section class="space-y-3">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Atmósfera y fondo dinámico
            </h3>

            <div class="grid grid-cols-3 gap-1.5">
              {#each [
                { id: 'mesh', label: 'Malla' },
                { id: 'orbs', label: 'Orbes' },
                { id: 'aurora', label: 'Aurora' },
                { id: 'grid', label: 'Plano' },
                { id: 'gradient', label: 'Degradado' },
                { id: 'solid', label: 'Limpio' },
              ] as b}
                <button
                  type="button"
                  class="rounded-xl px-2.5 py-2 text-xs font-medium transition-all {cfg.glass.backdropStyle === b.id
                    ? 'nav-item-active'
                    : 'glass-pill text-muted hover:text-theme'}"
                  onclick={() =>
                    themeEngine.updateGlass({ backdropStyle: b.id as BackdropStyle })}
                >
                  {b.label}
                </button>
              {/each}
            </div>

            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {cfg.glass.movingBackdrop
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateGlass({ movingBackdrop: !cfg.glass.movingBackdrop })}
              >
                <span>Fondo vivo</span>
                <span class="text-[10px] font-bold uppercase">
                  {cfg.glass.movingBackdrop ? 'ON' : 'OFF'}
                </span>
              </button>

              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium transition-all {cfg.glass.frostGrain
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateGlass({ frostGrain: !cfg.glass.frostGrain })}
              >
                <span>Grano cristal</span>
                <span class="text-[10px] font-bold uppercase">
                  {cfg.glass.frostGrain ? 'ON' : 'OFF'}
                </span>
              </button>
            </div>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Cuadrícula de fondo</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'none', label: 'Ninguna' },
                  { id: 'subtle', label: 'Sutil' },
                  { id: 'technical', label: 'Técnica' },
                ] as gOpt}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-xs font-medium {cfg.glass.gridOverlay === gOpt.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateGlass({ gridOverlay: gOpt.id as GridOverlay })}
                  >
                    {gOpt.label}
                  </button>
                {/each}
              </div>
            </div>
          </section>

          <!-- Reactive Theme Engine (Daylight / Spectrum) -->
          <section class="glass-card space-y-3 !p-4">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Reactividad en vivo (estilo Mystify)
            </h3>
            <div class="grid grid-cols-3 gap-1.5">
              {#each [
                { id: 'none', label: 'Estático' },
                { id: 'daylight', label: 'Reloj solar' },
                { id: 'spectrum', label: 'Espectro' },
              ] as dyn}
                <button
                  type="button"
                  class="rounded-xl py-1.5 text-xs font-medium {cfg.dynamic.mode === dyn.id
                    ? 'nav-item-active'
                    : 'glass-pill text-muted'}"
                  onclick={() =>
                    themeEngine.updateDynamic({ mode: dyn.id as DynamicMode })}
                >
                  {dyn.label}
                </button>
              {/each}
            </div>

            {#if cfg.dynamic.mode === 'daylight'}
              <div class="space-y-1.5">
                <div class="text-[11px] text-muted">Momento del cielo</div>
                <div class="grid grid-cols-3 gap-1.5">
                  {#each [
                    { id: 'clock', label: 'Reloj real' },
                    { id: 'morning', label: 'Amanecer' },
                    { id: 'day', label: 'Mediodía' },
                    { id: 'evening', label: 'Atardecer' },
                    { id: 'night', label: 'Noche' },
                  ] as p}
                    <button
                      type="button"
                      class="rounded-lg py-1 text-[11px] font-medium {cfg.dynamic.daylightPeriod === p.id
                        ? 'nav-item-active'
                        : 'glass-pill text-muted'}"
                      onclick={() =>
                        themeEngine.updateDynamic({
                          daylightPeriod: p.id as DaylightPeriod,
                        })}
                    >
                      {p.label}
                    </button>
                  {/each}
                </div>
              </div>
            {:else if cfg.dynamic.mode === 'spectrum'}
              <label class="block space-y-1">
                <div class="flex justify-between text-xs">
                  <span class="text-muted">Velocidad cromática</span>
                  <span class="font-mono text-accent">{cfg.dynamic.spectrumSpeed}x</span>
                </div>
                <input
                  type="range"
                  min="1"
                  max="10"
                  step="1"
                  value={cfg.dynamic.spectrumSpeed}
                  class="nexo-slider"
                  oninput={(e) =>
                    themeEngine.updateDynamic({
                      spectrumSpeed: Number(e.currentTarget.value),
                    })}
                />
              </label>
            {/if}
          </section>

          <!-- Custom Wallpaper Upload -->
          <section class="glass-card space-y-3 !p-4">
            <div class="flex items-center justify-between">
              <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
                Imagen de fondo (detrás del cristal)
              </h3>
              {#if cfg.glass.wallpaperDataUrl}
                <button
                  type="button"
                  class="text-[11px] font-medium text-rose-400 hover:underline"
                  onclick={() => themeEngine.updateGlass({ wallpaperDataUrl: '' })}
                >
                  Quitar imagen
                </button>
              {/if}
            </div>

            <label class="btn-glass flex w-full cursor-pointer items-center justify-center gap-2 text-xs">
              <Icons name="image" size={14} className="text-accent" />
              <span>{cfg.glass.wallpaperDataUrl ? 'Cambiar imagen de fondo' : 'Subir imagen (JPG / PNG / WebP)'}</span>
              <input
                type="file"
                accept="image/*"
                class="hidden"
                onchange={handleWallpaperUpload}
              />
            </label>

            {#if cfg.glass.wallpaperDataUrl}
              <label class="block space-y-1">
                <div class="flex justify-between text-xs">
                  <span class="text-muted">Visibilidad de imagen</span>
                  <span class="font-mono text-accent">{Math.round(cfg.glass.wallpaperOpacity * 100)}%</span>
                </div>
                <input
                  type="range"
                  min="5"
                  max="100"
                  step="5"
                  value={Math.round(cfg.glass.wallpaperOpacity * 100)}
                  class="nexo-slider"
                  oninput={(e) =>
                    themeEngine.updateGlass({
                      wallpaperOpacity: Number(e.currentTarget.value) / 100,
                    })}
                />
              </label>

              <label class="block space-y-1">
                <div class="flex justify-between text-xs">
                  <span class="text-muted">Oscurecimiento (Dim)</span>
                  <span class="font-mono text-accent">{Math.round(cfg.glass.wallpaperDim * 100)}%</span>
                </div>
                <input
                  type="range"
                  min="0"
                  max="85"
                  step="5"
                  value={Math.round(cfg.glass.wallpaperDim * 100)}
                  class="nexo-slider"
                  oninput={(e) =>
                    themeEngine.updateGlass({
                      wallpaperDim: Number(e.currentTarget.value) / 100,
                    })}
                />
              </label>

              <label class="block space-y-1">
                <div class="flex justify-between text-xs">
                  <span class="text-muted">Desenfoque del fondo</span>
                  <span class="font-mono text-accent">{cfg.glass.wallpaperBlur}px</span>
                </div>
                <input
                  type="range"
                  min="0"
                  max="32"
                  step="1"
                  value={cfg.glass.wallpaperBlur}
                  class="nexo-slider"
                  oninput={(e) =>
                    themeEngine.updateGlass({
                      wallpaperBlur: Number(e.currentTarget.value),
                    })}
                />
              </label>
            {/if}
          </section>

        <!-- ============================================================== -->
        <!-- TAB 3: PALETA DE COLORES COMPLETA                              -->
        <!-- ============================================================== -->
        {:else if activeTab === 'colors'}
          <!-- Logo Identity Shortcut & Swatches -->
          <section class="space-y-3">
            <div class="flex items-center justify-between">
              <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
                Acentos rápidos
              </h3>
              <button
                type="button"
                class="text-[11px] font-semibold text-accent hover:underline"
                onclick={() => {
                  themeEngine.applyLogoIdentityColors();
                  notify('Colores oficiales del logo restaurados');
                }}
              >
                Restaurar paleta del logo
              </button>
            </div>

            <div class="grid grid-cols-5 gap-2">
              {#each ACCENT_SWATCHES as sw}
                <button
                  type="button"
                  class="group flex flex-col items-center gap-1 rounded-xl p-1.5 transition-all hover:bg-[var(--subtle-fill)]"
                  onclick={() =>
                    themeEngine.updateColors({
                      accent: sw.accent,
                      accent2: sw.accent2,
                      bgGlow: sw.accent,
                      ink: sw.ink,
                    })}
                  title={sw.name}
                >
                  <span
                    class="h-7 w-7 rounded-full border-2 shadow-sm transition-transform group-hover:scale-110"
                    style="background: linear-gradient(135deg, {sw.accent2}, {sw.accent}); border-color: {cfg.colors.accent.toUpperCase() === sw.accent.toUpperCase() ? 'var(--text)' : 'transparent'};"
                  ></span>
                  <span class="max-w-full truncate text-[9px] text-faint">{sw.name.split(' ')[0]}</span>
                </button>
              {/each}
            </div>

            <button
              type="button"
              class="flex w-full items-center justify-between rounded-xl px-3.5 py-2.5 text-xs font-medium transition-all {cfg.layout.adaptiveLogo
                ? 'nav-item-active'
                : 'glass-pill text-muted'}"
              onclick={() =>
                themeEngine.updateLayout({ adaptiveLogo: !cfg.layout.adaptiveLogo })}
            >
              <span>Sincronizar rayo del logo con el acento activo</span>
              <span class="text-[10px] font-bold uppercase">
                {cfg.layout.adaptiveLogo ? 'ON' : 'OFF'}
              </span>
            </button>
          </section>

          <!-- Full 14-Token Color Matrix -->
          <section class="space-y-2">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Editor visual de los 14 tokens de color
            </h3>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
              {#each COLOR_FIELDS as field}
                <div class="glass-pill flex items-center justify-between gap-2 rounded-xl px-2.5 py-2">
                  <div class="min-w-0">
                    <div class="truncate text-xs font-medium text-theme">{field.label}</div>
                    <div class="font-mono text-[10px] text-faint">{field.hint}</div>
                  </div>
                  <div class="flex shrink-0 items-center gap-1.5">
                    <span class="font-mono text-[10px] text-muted uppercase">
                      {cfg.colors[field.key]}
                    </span>
                    <input
                      type="color"
                      value={cfg.colors[field.key]}
                      aria-label={field.label}
                      class="h-7 w-7 cursor-pointer rounded-lg border border-subtle bg-transparent p-0"
                      oninput={(e) =>
                        themeEngine.updateColors({
                          [field.key]: e.currentTarget.value.toUpperCase(),
                        })}
                    />
                  </div>
                </div>
              {/each}
            </div>
          </section>

        <!-- ============================================================== -->
        <!-- TAB 4: FORMAS, ESQUINAS Y GEOMETRÍA                            -->
        <!-- ============================================================== -->
        {:else if activeTab === 'shapes'}
          <section class="space-y-2.5">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Perfiles geométricos rápidos
            </h3>
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                class="btn-glass text-xs"
                onclick={() => applyShapePreset('squircle')}
              >
                Nexo Squircle
              </button>
              <button
                type="button"
                class="btn-glass text-xs"
                onclick={() => applyShapePreset('capsule')}
              >
                Cápsula Suave
              </button>
              <button
                type="button"
                class="btn-glass text-xs"
                onclick={() => applyShapePreset('sharp')}
              >
                Filo Técnico (0px)
              </button>
              <button
                type="button"
                class="btn-glass text-xs"
                onclick={() => applyShapePreset('compact')}
              >
                Ultra Compacto
              </button>
            </div>
          </section>

          <section class="glass-card space-y-3.5 !p-4">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Curvatura y proporciones
            </h3>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Esquinas de paneles y modales</span>
                <span class="font-mono text-accent">{cfg.geometry.panelRadius}px</span>
              </div>
              <input
                type="range"
                min="0"
                max="40"
                value={cfg.geometry.panelRadius}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ panelRadius: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Esquinas de tarjetas</span>
                <span class="font-mono text-accent">{cfg.geometry.cardRadius}px</span>
              </div>
              <input
                type="range"
                min="0"
                max="32"
                value={cfg.geometry.cardRadius}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ cardRadius: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Esquinas de botones</span>
                <span class="font-mono text-accent">
                  {cfg.geometry.buttonRadius >= 24 ? 'Cápsula' : `${cfg.geometry.buttonRadius}px`}
                </span>
              </div>
              <input
                type="range"
                min="0"
                max="30"
                value={cfg.geometry.buttonRadius}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ buttonRadius: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Esquinas de campos de texto</span>
                <span class="font-mono text-accent">
                  {cfg.geometry.inputRadius >= 22 ? 'Cápsula' : `${cfg.geometry.inputRadius}px`}
                </span>
              </div>
              <input
                type="range"
                min="0"
                max="24"
                value={cfg.geometry.inputRadius}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ inputRadius: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Forma de avatares</span>
                <span class="font-mono text-accent">
                  {cfg.geometry.avatarRadius >= 24 ? 'Círculo' : `${cfg.geometry.avatarRadius}px`}
                </span>
              </div>
              <input
                type="range"
                min="0"
                max="24"
                value={cfg.geometry.avatarRadius}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ avatarRadius: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Separación entre tarjetas (Gap)</span>
                <span class="font-mono text-accent">{cfg.geometry.gap}px</span>
              </div>
              <input
                type="range"
                min="4"
                max="24"
                value={cfg.geometry.gap}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ gap: Number(e.currentTarget.value) })}
              />
            </label>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Ancho barra lateral (Escritorio)</span>
                <span class="font-mono text-accent">{cfg.geometry.sidebarWidth}px</span>
              </div>
              <input
                type="range"
                min="220"
                max="320"
                step="4"
                value={cfg.geometry.sidebarWidth}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateGeometry({ sidebarWidth: Number(e.currentTarget.value) })}
              />
            </label>
          </section>

          <section class="space-y-3">
            <div class="space-y-1.5">
              <div class="text-xs font-semibold text-muted">Densidad de filas</div>
              <div class="grid grid-cols-4 gap-1.5">
                {#each [
                  { id: 'compact', label: 'Compacta' },
                  { id: 'normal', label: 'Normal' },
                  { id: 'cozy', label: 'Cómoda' },
                  { id: 'spacious', label: 'Amplia' },
                ] as d}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-[11px] font-medium {cfg.geometry.density === d.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateGeometry({ density: d.id as DensityMode })}
                  >
                    {d.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="space-y-1.5">
              <div class="text-xs font-semibold text-muted">Ancho máximo de la bóveda</div>
              <div class="grid grid-cols-4 gap-1.5">
                {#each [
                  { id: 'narrow', label: 'Estrecho' },
                  { id: 'normal', label: 'Normal' },
                  { id: 'wide', label: 'Amplio' },
                  { id: 'full', label: '100%' },
                ] as w}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-[11px] font-medium {cfg.geometry.containerWidth === w.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateGeometry({ containerWidth: w.id as ContainerWidth })}
                  >
                    {w.label}
                  </button>
                {/each}
              </div>
            </div>
          </section>

        <!-- ============================================================== -->
        <!-- TAB 5: DISPOSICIÓN Y TIPOGRAFÍA                                -->
        <!-- ============================================================== -->
        {:else if activeTab === 'layout'}
          <section class="space-y-3">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Disposición del espacio
            </h3>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Posición de la barra lateral</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'left', label: 'Izquierda' },
                  { id: 'right', label: 'Derecha' },
                  { id: 'hidden', label: 'Oculta' },
                ] as pos}
                  <button
                    type="button"
                    class="rounded-xl py-2 text-xs font-medium {cfg.layout.sidebarPosition === pos.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateLayout({ sidebarPosition: pos.id as SidebarPosition })}
                  >
                    {pos.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Vista de credenciales</div>
              <div class="grid grid-cols-2 gap-1.5">
                {#each [
                  { id: 'list', label: 'Lista completa' },
                  { id: 'compact', label: 'Lista compacta' },
                  { id: 'grid-2', label: 'Cuadrícula 2 col' },
                  { id: 'grid-3', label: 'Cuadrícula 3 col' },
                ] as view}
                  <button
                    type="button"
                    class="rounded-xl py-2 text-xs font-medium {cfg.layout.entriesLayout === view.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateLayout({ entriesLayout: view.id as EntriesLayout })}
                  >
                    {view.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Estilo de lista (Mystify --lists)</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'cards', label: 'Tarjetas' },
                  { id: 'lines', label: 'Líneas' },
                  { id: 'stripes', label: 'Rayas' },
                ] as ls}
                  <button
                    type="button"
                    class="rounded-xl py-2 text-xs font-medium {cfg.layout.listStyle === ls.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateLayout({ listStyle: ls.id as ListStyle })}
                  >
                    {ls.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium {cfg.layout.panelTitles
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateLayout({ panelTitles: !cfg.layout.panelTitles })}
              >
                <span>Etiquetas panel</span>
                <span class="text-[10px] font-bold">{cfg.layout.panelTitles ? 'ON' : 'OFF'}</span>
              </button>
              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium {cfg.layout.showAvatars
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateLayout({ showAvatars: !cfg.layout.showAvatars })}
              >
                <span>Avatares</span>
                <span class="text-[10px] font-bold">{cfg.layout.showAvatars ? 'ON' : 'OFF'}</span>
              </button>
              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium {cfg.layout.showDomains
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateLayout({ showDomains: !cfg.layout.showDomains })}
              >
                <span>Dominios URL</span>
                <span class="text-[10px] font-bold">{cfg.layout.showDomains ? 'ON' : 'OFF'}</span>
              </button>
              <button
                type="button"
                class="flex items-center justify-between rounded-xl px-3 py-2 text-xs font-medium {cfg.layout.showTags
                  ? 'nav-item-active'
                  : 'glass-pill text-muted'}"
                onclick={() =>
                  themeEngine.updateLayout({ showTags: !cfg.layout.showTags })}
              >
                <span>Etiquetas #tag</span>
                <span class="text-[10px] font-bold">{cfg.layout.showTags ? 'ON' : 'OFF'}</span>
              </button>
            </div>
          </section>

          <section class="glass-card space-y-3.5 !p-4">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Tipografía y movimiento
            </h3>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Fuente principal</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'system', label: 'Sistema' },
                  { id: 'geometric', label: 'Geométrica' },
                  { id: 'editorial', label: 'Editorial' },
                  { id: 'mono', label: 'Monospace' },
                  { id: 'humanist', label: 'Humanista' },
                  { id: 'custom', label: 'Otra...' },
                ] as f}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-[11px] font-medium {cfg.typography.fontPreset === f.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateTypography({ fontPreset: f.id as FontPreset })}
                  >
                    {f.label}
                  </button>
                {/each}
              </div>
              {#if cfg.typography.fontPreset === 'custom'}
                <input
                  class="glass-input !py-1.5 text-xs"
                  value={cfg.typography.customFont}
                  placeholder="Ej. Segoe UI, JetBrains Mono, Georgia..."
                  oninput={(e) =>
                    themeEngine.updateTypography({ customFont: e.currentTarget.value })}
                />
              {/if}
            </div>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Fuente de títulos</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'system', label: 'Sistema' },
                  { id: 'geometric', label: 'Geométrica' },
                  { id: 'editorial', label: 'Serif' },
                  { id: 'mono', label: 'Monospace' },
                  { id: 'humanist', label: 'Humanista' },
                  { id: 'custom', label: 'Otra...' },
                ] as tf}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-[11px] font-medium {cfg.typography.titleFontPreset === tf.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateTypography({ titleFontPreset: tf.id as FontPreset })}
                  >
                    {tf.label}
                  </button>
                {/each}
              </div>
              {#if cfg.typography.titleFontPreset === 'custom'}
                <input
                  class="glass-input !py-1.5 text-xs"
                  value={cfg.typography.customTitleFont}
                  placeholder="Nombre exacto de fuente instalada..."
                  oninput={(e) =>
                    themeEngine.updateTypography({ customTitleFont: e.currentTarget.value })}
                />
              {/if}
            </div>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Estilo de títulos</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'normal', label: 'Normal' },
                  { id: 'upper', label: 'MAYÚSCULAS' },
                  { id: 'lower', label: 'minúsculas' },
                ] as tc}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-xs font-medium {cfg.typography.titleCase === tc.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateTypography({ titleCase: tc.id as TitleCase })}
                  >
                    {tc.label}
                  </button>
                {/each}
              </div>
            </div>

            <label class="block space-y-1">
              <div class="flex justify-between text-xs">
                <span class="text-muted">Escala de texto</span>
                <span class="font-mono text-accent">{Math.round(cfg.typography.fontScale * 100)}%</span>
              </div>
              <input
                type="range"
                min="85"
                max="120"
                step="5"
                value={Math.round(cfg.typography.fontScale * 100)}
                class="nexo-slider"
                oninput={(e) =>
                  themeEngine.updateTypography({
                    fontScale: Number(e.currentTarget.value) / 100,
                  })}
              />
            </label>

            <div class="space-y-1.5">
              <div class="text-xs text-muted">Animaciones</div>
              <div class="grid grid-cols-3 gap-1.5">
                {#each [
                  { id: 'fluid', label: 'Fluidas' },
                  { id: 'subtle', label: 'Sutiles' },
                  { id: 'none', label: 'Ninguna' },
                ] as m}
                  <button
                    type="button"
                    class="rounded-xl py-1.5 text-xs font-medium {cfg.layout.motion === m.id
                      ? 'nav-item-active'
                      : 'glass-pill text-muted'}"
                    onclick={() =>
                      themeEngine.updateLayout({ motion: m.id as MotionMode })}
                  >
                    {m.label}
                  </button>
                {/each}
              </div>
            </div>
          </section>

        <!-- ============================================================== -->
        <!-- TAB 6: CSS EN VIVO + IMPORT / EXPORT (MYSTIFY COMPATIBLE)      -->
        <!-- ============================================================== -->
        {:else if activeTab === 'code'}
          {#if codeFeedback}
            <div class="rounded-xl border border-emerald-400/35 bg-emerald-500/12 px-3.5 py-2.5 text-xs text-emerald-300">
              {codeFeedback}
            </div>
          {/if}
          {#if codeError}
            <div class="rounded-xl border border-rose-400/35 bg-rose-500/12 px-3.5 py-2.5 text-xs text-rose-300">
              {codeError}
            </div>
          {/if}

          <!-- Live Custom CSS Editor -->
          <section class="space-y-2">
            <div class="flex items-center justify-between">
              <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
                CSS personalizado en vivo (Hot-Reload)
              </h3>
              {#if cfg.customCss.trim()}
                <button
                  type="button"
                  class="text-[11px] text-rose-400 hover:underline"
                  onclick={() => themeEngine.updateCustomCss('')}
                >
                  Limpiar
                </button>
              {/if}
            </div>
            <p class="text-[11px] text-faint">
              Sobrescribe cualquier variable <code class="text-accent">--accent</code>,
              <code class="text-accent">--glass-blur</code> o clase CSS en tiempo real.
            </p>
            <textarea
              rows="6"
              value={cfg.customCss}
              class="glass-input resize-y font-mono text-[11px] leading-relaxed"
              placeholder={`:root {\n  --accent: #FFE873;\n  --glass-blur: 32px;\n}\n.glass-card {\n  border-width: 1.5px;\n}`}
              oninput={(e) => themeEngine.updateCustomCss(e.currentTarget.value)}
            ></textarea>
          </section>

          <!-- Export Theme -->
          <section class="glass-card space-y-2.5 !p-4">
            <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
              Exportar tema (.css compatible con Mystify)
            </h3>
            <div class="grid grid-cols-2 gap-2">
              <button type="button" class="btn-glass text-xs" onclick={copyExportedCss}>
                <Icons name="copy" size={13} />
                <span>Copiar .css</span>
              </button>
              <button type="button" class="btn-glass text-xs" onclick={downloadExportedCss}>
                <Icons name="download" size={13} />
                <span>Descargar .css</span>
              </button>
            </div>
            <button type="button" class="btn-glass w-full text-xs" onclick={copyFullJson}>
              <Icons name="code" size={13} />
              <span>Copiar respaldo completo JSON</span>
            </button>
          </section>

          <!-- Import Mystify/Nexo .css or .json -->
          <section class="glass-card space-y-2.5 !p-4">
            <div class="flex items-center justify-between gap-2">
              <h3 class="text-[11px] font-bold tracking-wider text-faint uppercase">
                Importar tema .css o .json
              </h3>
              <label class="cursor-pointer text-[11px] font-semibold text-accent hover:underline">
                Subir archivo
                <input
                  type="file"
                  accept=".css,.json,text/css,application/json"
                  class="hidden"
                  onchange={handleImportCssFile}
                />
              </label>
            </div>
            <textarea
              rows="4"
              bind:value={importCssText}
              class="glass-input resize-y font-mono text-[11px]"
              placeholder="Pega aquí un tema .css de Mystify o Nexo..."
            ></textarea>
            <button
              type="button"
              class="btn-primary w-full text-xs"
              onclick={handleImportCssText}
            >
              <Icons name="upload" size={13} />
              <span>Importar y aplicar tema CSS</span>
            </button>
          </section>

          <!-- Reset All -->
          <section class="pt-1">
            <button
              type="button"
              class="btn-danger-glass w-full text-xs"
              onclick={() => {
                themeEngine.resetAll();
                notify('Apariencia restablecida a Nexo Obsidiana');
              }}
            >
              <Icons name="rotate-ccw" size={14} />
              <span>Restablecer todo a Nexo Obsidiana (Logo)</span>
            </button>
          </section>
        {/if}
      </div>
    </aside>
  </div>
{/if}
