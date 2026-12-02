<script lang="ts">
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";

  /** A bordered region holding only a centred message. */
  let { message }: { message: string } = $props();
</script>

<Surface><Empty>{message}</Empty></Surface>
