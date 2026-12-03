<script lang="ts">
  import { cn } from "$lib/utils";

  /**
   * NeoCloud's mark (from DarkSpark): a cloud cut like armour plate with a four-point spark at its core and two
   * speed stripes. Keep in sync with public/favicon.svg.
   */
  let { class: className = "", testid = "logo-mark" }: { class?: string; testid?: string } = $props();
  const id = $props.id();
  const ref = (name: string) => `url(#${id}-${name})`;
</script>

<svg data-testid={testid} viewBox="0 0 64 64" role="img" aria-label="NeoCloud" class={cn("size-8 shrink-0", className)}>
  <defs>
    <linearGradient id="{id}-body" x1="8" y1="12" x2="56" y2="48" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#4b3592" />
      <stop offset="0.55" stop-color="#1c1445" />
      <stop offset="1" stop-color="#0a0820" />
    </linearGradient>
    <linearGradient id="{id}-edge" x1="6" y1="14" x2="60" y2="46" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ff9a3c" />
      <stop offset="1" stop-color="#e11d8f" />
    </linearGradient>
    <radialGradient id="{id}-glow" cx="33" cy="31" r="17" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ffb347" stop-opacity="0.75" />
      <stop offset="0.6" stop-color="#e11d8f" stop-opacity="0.25" />
      <stop offset="1" stop-color="#e11d8f" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="{id}-spark" x1="33" y1="18" x2="33" y2="44" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ffffff" />
      <stop offset="0.5" stop-color="#ffe3a3" />
      <stop offset="1" stop-color="#ff9a3c" />
    </linearGradient>
  </defs>
  <path d="M10 46 5 41v-6l5-5 7-1 3-7 6-6 8-3 8 2 5 5 2 6 6 1 5 5v8l-5 6Z" fill={ref("body")} stroke={ref("edge")} stroke-width="2" stroke-linejoin="miter" />
  <path d="m17 29 3-7 6-6 8-3-4 11-8 5Z" fill="#fff" fill-opacity=".09" />
  <path d="m34 13 8 2 5 5-7 2Z" fill="#fff" fill-opacity=".06" />
  <path d="m10 46-5-5v-6l5-5 7-1-3 8Z" fill="#000" fill-opacity=".22" />
  <circle cx="33" cy="31" r="17" fill={ref("glow")} />
  <path d="m33 17 2.8 11.2L47 31l-11.2 2.8L33 45l-2.8-11.2L19 31l11.2-2.8Z" fill={ref("spark")} />
  <path d="M38 50.5h20l-2 3H36Z" fill="#ff9a3c" />
  <path d="M44 56h14l-1.6 3H42.4Z" fill="#e11d8f" />
</svg>
