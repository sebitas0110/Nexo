<script lang="ts">
  interface Props {
    size?: number;
    glow?: boolean;
    className?: string;
  }

  let { size = 40, glow = false, className = '' }: Props = $props();
  const uid = `nexo-${Math.random().toString(36).slice(2, 8)}`;
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 512 512"
  fill="none"
  xmlns="http://www.w3.org/2000/svg"
  class="shrink-0 select-none {glow ? 'drop-shadow-[0_0_24px_rgba(56,189,248,0.35)]' : ''} {className}"
  aria-label="Nexo Logo"
>
  <defs>
    <linearGradient id="{uid}-bg" x1="48" y1="32" x2="464" y2="480" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#14223d"/>
      <stop offset="50%" stop-color="#0b1224"/>
      <stop offset="100%" stop-color="#060914"/>
    </linearGradient>

    <radialGradient id="{uid}-cyan" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(132 116) rotate(42) scale(290 250)">
      <stop offset="0%" stop-color="#38bdf8" stop-opacity="0.34"/>
      <stop offset="55%" stop-color="#0ea5e9" stop-opacity="0.09"/>
      <stop offset="100%" stop-color="#0ea5e9" stop-opacity="0"/>
    </radialGradient>

    <radialGradient id="{uid}-indigo" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(396 396) rotate(-135) scale(280 240)">
      <stop offset="0%" stop-color="#818cf8" stop-opacity="0.36"/>
      <stop offset="55%" stop-color="#6366f1" stop-opacity="0.1"/>
      <stop offset="100%" stop-color="#6366f1" stop-opacity="0"/>
    </radialGradient>

    <linearGradient id="{uid}-sheen" x1="256" y1="24" x2="256" y2="256" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="0.18"/>
      <stop offset="45%" stop-color="#ffffff" stop-opacity="0.04"/>
      <stop offset="100%" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>

    <linearGradient id="{uid}-rim" x1="64" y1="24" x2="448" y2="488" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#bae6fd" stop-opacity="0.58"/>
      <stop offset="35%" stop-color="#ffffff" stop-opacity="0.16"/>
      <stop offset="70%" stop-color="#818cf8" stop-opacity="0.24"/>
      <stop offset="100%" stop-color="#6366f1" stop-opacity="0.48"/>
    </linearGradient>

    <linearGradient id="{uid}-hex-fill" x1="120" y1="90" x2="392" y2="422" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="0.11"/>
      <stop offset="50%" stop-color="#38bdf8" stop-opacity="0.04"/>
      <stop offset="100%" stop-color="#6366f1" stop-opacity="0.09"/>
    </linearGradient>

    <linearGradient id="{uid}-hex-stroke" x1="120" y1="88" x2="392" y2="424" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#7dd3fc" stop-opacity="0.62"/>
      <stop offset="50%" stop-color="#ffffff" stop-opacity="0.18"/>
      <stop offset="100%" stop-color="#a5b4fc" stop-opacity="0.52"/>
    </linearGradient>

    <linearGradient id="{uid}-left" x1="176" y1="164" x2="176" y2="348" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#7dd3fc"/>
      <stop offset="50%" stop-color="#38bdf8"/>
      <stop offset="100%" stop-color="#0284c7"/>
    </linearGradient>

    <linearGradient id="{uid}-right" x1="336" y1="164" x2="336" y2="348" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#a5b4fc"/>
      <stop offset="50%" stop-color="#6366f1"/>
      <stop offset="100%" stop-color="#4338ca"/>
    </linearGradient>

    <linearGradient id="{uid}-bridge" x1="168" y1="168" x2="344" y2="344" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#e0f2fe"/>
      <stop offset="30%" stop-color="#38bdf8"/>
      <stop offset="70%" stop-color="#818cf8"/>
      <stop offset="100%" stop-color="#c7d2fe"/>
    </linearGradient>

    <clipPath id="{uid}-clip">
      <rect x="20" y="20" width="472" height="472" rx="112"/>
    </clipPath>
  </defs>

  <g clip-path="url(#{uid}-clip)">
    <rect x="20" y="20" width="472" height="472" rx="112" fill="url(#{uid}-bg)"/>
    <rect x="20" y="20" width="472" height="472" rx="112" fill="url(#{uid}-cyan)"/>
    <rect x="20" y="20" width="472" height="472" rx="112" fill="url(#{uid}-indigo)"/>
    <path d="M20 20 H492 V190 C410 238 102 238 20 190 Z" fill="url(#{uid}-sheen)"/>
  </g>

  <rect x="22" y="22" width="468" height="468" rx="110" stroke="url(#{uid}-rim)" stroke-width="4"/>

  <path
    d="M242 84 C250.7 79 261.3 79 270 84 L394 155.6 C402.7 160.6 408 169.9 408 179.9 V332.1 C408 342.1 402.7 351.4 394 356.4 L270 428 C261.3 433 250.7 433 242 428 L118 356.4 C109.3 351.4 104 342.1 104 332.1 V179.9 C104 169.9 109.3 160.6 118 155.6 Z"
    fill="url(#{uid}-hex-fill)"
    stroke="url(#{uid}-hex-stroke)"
    stroke-width="3.5"
  />

  <rect x="156" y="156" width="44" height="200" rx="22" fill="url(#{uid}-left)"/>
  <rect x="312" y="156" width="44" height="200" rx="22" fill="url(#{uid}-right)"/>
  <line
    x1="178"
    y1="178"
    x2="334"
    y2="334"
    stroke="url(#{uid}-bridge)"
    stroke-width="42"
    stroke-linecap="round"
  />
  <line
    x1="186"
    y1="186"
    x2="326"
    y2="326"
    stroke="#ffffff"
    stroke-opacity="0.35"
    stroke-width="3.5"
    stroke-linecap="round"
  />
  <circle cx="178" cy="178" r="10.5" fill="#091122"/>
  <circle cx="178" cy="178" r="5" fill="#e0f2fe"/>
  <circle cx="334" cy="334" r="10.5" fill="#091122"/>
  <circle cx="334" cy="334" r="5" fill="#e0e7ff"/>
  <path
    d="M256 242 Q256 256 270 256 Q256 256 256 270 Q256 256 242 256 Q256 256 256 242 Z"
    fill="#ffffff"
    fill-opacity="0.95"
  />
</svg>
