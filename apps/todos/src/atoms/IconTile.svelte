<!-- @atom IconTile — a rounded tile in a palette colour with a Framework7 Icons glyph on it, black or white whichever holds the higher contrast; decorative (the row or card it is in has the name) -->
<script lang="ts">
  import { PALETTE, glyphOn, type TileColor } from '../lib/tiles'

  interface Props {
    color: TileColor
    /** A Framework7 Icons name. */
    icon: string
    /** 29 in a row, 32 on a smart-list card. */
    size?: number
  }

  let { color, icon, size = 29 }: Props = $props()

  const [light, dark] = $derived(PALETTE[color])
</script>

<span
  class="tile"
  style:--tile-light={light}
  style:--tile-dark={dark}
  style:--glyph-light={glyphOn(light)}
  style:--glyph-dark={glyphOn(dark)}
  style:width="{size}px"
  style:height="{size}px"
  style:border-radius="{size > 30 ? 8 : 6}px"
  style:font-size="{Math.round(size * 0.55)}px"
  aria-hidden="true"
>
  <i class="f7-icons" data-icon={icon}></i>
</span>

<style>
  .tile {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--tile-light);
    color: var(--glyph-light);
  }
  :global(html.dark) .tile {
    background: var(--tile-dark);
    color: var(--glyph-dark);
  }
  i {
    font-size: inherit;
  }
  i::before {
    content: attr(data-icon);
  }
</style>
