<script lang="ts">
  import { themeEngine } from '../theme/store.svelte';

  interface Props {
    size?: number;
    glow?: boolean;
    className?: string;
  }

  let { size = 40, glow = false, className = '' }: Props = $props();
  const uid = `nexo-${Math.random().toString(36).slice(2, 8)}`;

  let adaptive = $derived(themeEngine.config.layout.adaptiveLogo);
  let boltTop = $derived(adaptive ? themeEngine.config.colors.accent2 : '#FFE873');
  let boltBottom = $derived(adaptive ? themeEngine.config.colors.accent : '#F7C325');
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 256 256"
  fill="none"
  xmlns="http://www.w3.org/2000/svg"
  class="shrink-0 select-none {className}"
  style={glow ? 'filter: drop-shadow(0 0 18px rgba(var(--accent-rgb), 0.38));' : undefined}
  role="img"
  aria-label="Nexo Logo"
>
  <defs>
    <linearGradient id="{uid}-bg" x1="0" y1="0" x2="0" y2="1">
      <stop stop-color="#30333A" />
      <stop offset="1" stop-color="#16171B" />
    </linearGradient>
    <linearGradient id="{uid}-rim" x1="0" y1="0" x2="0" y2="1">
      <stop stop-color="#7A7D84" />
      <stop offset="1" stop-color="#36373B" />
    </linearGradient>
    <linearGradient id="{uid}-w" x1="0" y1="0" x2="0" y2="1">
      <stop stop-color="#FFFFFF" />
      <stop offset="1" stop-color="#EFF0F2" />
    </linearGradient>
    <linearGradient id="{uid}-l" x1="0" y1="0" x2="0" y2="1">
      <stop stop-color="#E4E5EA" />
      <stop offset="1" stop-color="#D6D8DE" />
    </linearGradient>
    <linearGradient id="{uid}-ad" gradientUnits="userSpaceOnUse" x1="0" y1="60" x2="0" y2="196">
      <stop stop-color={boltTop} />
      <stop offset="1" stop-color={boltBottom} />
    </linearGradient>
  </defs>

  <rect x="4" y="4" width="248" height="248" rx="58" fill="#ffffff" fill-opacity="0.34" />
  <rect x="5.5" y="5.5" width="245" height="245" rx="56.5" fill="url(#{uid}-rim)" />
  <rect x="7.5" y="7.5" width="241" height="241" rx="54.5" fill="url(#{uid}-bg)" />
  <rect x="52" y="60" width="38" height="136" rx="14" fill="url(#{uid}-w)" />
  <path
    d="M112 78L144 126V178L112 130Z"
    fill="url(#{uid}-ad)"
    stroke="url(#{uid}-ad)"
    stroke-width="20"
    stroke-linejoin="round"
  />
  <rect x="166" y="60" width="38" height="136" rx="14" fill="url(#{uid}-l)" />
</svg>
