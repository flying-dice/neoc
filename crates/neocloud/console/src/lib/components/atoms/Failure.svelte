<script lang="ts">
  /** What went wrong: a boxed message by default, `inline` for a line inside a form, `onDark` over the hero banner. */
  let { error, variant = "box", testid = "failure" }: { error?: string | null; variant?: "box" | "inline" | "onDark"; testid?: string } = $props();
  const looks = {
    box: "rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 text-sm text-destructive",
    inline: "text-xs text-destructive",
    onDark: "text-sm text-red-300",
  };
</script>

{#if error}<p data-testid={testid} role="alert" class={looks[variant]}>{error}</p>{/if}
