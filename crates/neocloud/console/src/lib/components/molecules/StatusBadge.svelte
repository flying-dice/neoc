<script lang="ts">
  import type { Snippet } from "svelte";
  import { Badge, type BadgeVariant } from "$lib/components/ui/badge";
  import StatusDot, { type Tone } from "../atoms/StatusDot.svelte";

  /** A badge led by a status dot. */
  let { tone = "idle", variant = "outline", class: className = "", children }: {
    tone?: Tone;
    variant?: BadgeVariant;
    class?: string;
    children: Snippet;
  } = $props();
</script>

<Badge {variant} class={className}><StatusDot {tone} />{@render children()}</Badge>
