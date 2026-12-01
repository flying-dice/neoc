<!-- @atom SkillTile — a skill's coloured tile with a document glyph, its colour stable from the skill's name (decorative: the row says the name) -->
<script lang="ts">
  import { tileIndex } from '../lib/skill'

  interface Props {
    name: string
    /** The row is the open one: the tile gets a white edge on the tint. */
    selected?: boolean
  }

  let { name, selected = false }: Props = $props()
</script>

<span class="tile t{tileIndex(name)}" class:selected aria-hidden="true">
  <i class="f7-icons" data-icon="doc_text_fill"></i>
</span>

<style>
  /* The iOS system colours (blue is left out: it is the selection's), each with the glyph colour that holds 3:1 on it. */
  .tile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 29px;
    height: 29px;
    border-radius: 6px;
    box-sizing: border-box;
    background: var(--tile);
    color: var(--glyph);
  }
  .selected {
    box-shadow: 0 0 0 1.5px #fff;
  }
  i {
    font-size: 16px;
  }
  i::before {
    content: attr(data-icon);
  }
  .t0 { --tile: #5856d6; --glyph: #fff; }
  .t1 { --tile: #af52de; --glyph: #000; }
  .t2 { --tile: #ff2d55; --glyph: #000; }
  .t3 { --tile: #ff9500; --glyph: #000; }
  .t4 { --tile: #34c759; --glyph: #000; }
  .t5 { --tile: #30b0c7; --glyph: #000; }
  .t6 { --tile: #a2845e; --glyph: #000; }
  .t7 { --tile: #00c7be; --glyph: #000; }
  .t8 { --tile: #32ade6; --glyph: #000; }
  :global(html.dark) .t0 { --tile: #5e5ce6; --glyph: #fff; }
  :global(html.dark) .t1 { --tile: #bf5af2; --glyph: #000; }
  :global(html.dark) .t2 { --tile: #ff375f; --glyph: #000; }
  :global(html.dark) .t3 { --tile: #ff9f0a; --glyph: #000; }
  :global(html.dark) .t4 { --tile: #30d158; --glyph: #000; }
  :global(html.dark) .t5 { --tile: #40c8e0; --glyph: #000; }
  :global(html.dark) .t6 { --tile: #ac8e68; --glyph: #000; }
  :global(html.dark) .t7 { --tile: #63e6e2; --glyph: #000; }
  :global(html.dark) .t8 { --tile: #64d2ff; --glyph: #000; }
</style>
