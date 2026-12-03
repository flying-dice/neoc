<!-- @atom StateTile — a rounded tile in a state's colour with its glyph (29 points in a row, 44 in a service's header); decorative, the words beside it say the state -->
<script lang="ts">
  import Glyph from './Glyph.svelte'
  import type { Tone } from '../lib/format'

  interface Props {
    tone: Tone
    /** A Framework7 Icons glyph. */
    glyph: string
    size?: number
  }

  let { tone, glyph, size = 29 }: Props = $props()
</script>

<span
  class="tile"
  style:width="{size}px"
  style:height="{size}px"
  style:border-radius="{size > 40 ? 10 : 6}px"
  style:background-color="var(--services-tile-{tone})"
  style:color="var(--services-glyph-{tone})"
  aria-hidden="true"
>
  <Glyph name={glyph} size={Math.round(size * 0.48)} />
</span>

<style>
  .tile {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
</style>
