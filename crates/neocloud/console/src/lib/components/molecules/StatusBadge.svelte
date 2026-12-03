<script lang="ts">
  import type { Snippet } from "svelte";
  import { Badge, type BadgeVariant } from "$lib/components/ui/badge";
  import StatusDot, { type Tone } from "../atoms/StatusDot.svelte";

  /** A badge led by a status dot. */
  let { tone = "idle", variant = "outline", class: className = "", testid = "status-badge", children }: {
    tone?: Tone;
    variant?: BadgeVariant;
    class?: string;
    testid?: string;
    children: Snippet;
  } = $props();
</script>

<Badge data-testid={testid} data-tone={tone} {variant} class={className}><StatusDot {tone} testid="{testid}-dot" />{@render children()}</Badge>
