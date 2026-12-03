<script lang="ts">
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";

  /** A bordered region holding only a centred message. */
  let { message, testid = "empty-panel" }: { message: string; testid?: string } = $props();
</script>

<Surface {testid}><Empty testid="{testid}-message">{message}</Empty></Surface>
