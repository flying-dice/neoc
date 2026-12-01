<!-- @atom Glyph — a Framework7 Icons glyph, decorative (hidden from screen readers; the control it is in has the name), drawn from its ligature without putting the ligature's name into the page's text -->
<script lang="ts">
  interface Props {
    /** A Framework7 Icons name (`plus`, `doc_on_doc`). */
    name: string
    size?: number
  }

  let { name, size = 22 }: Props = $props()
</script>

<i class="f7-icons glyph" data-icon={name} style:font-size="{size}px" aria-hidden="true"></i>

<style>
  .glyph::before {
    content: attr(data-icon);
  }
</style>
