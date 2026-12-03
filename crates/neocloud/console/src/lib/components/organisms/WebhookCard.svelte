<script lang="ts">
  import { IconWebhook } from "@tabler/icons-svelte-runes";
  import * as Card from "$lib/components/ui/card";
  import CopyField from "../molecules/CopyField.svelte";
  import type { WebhookView } from "$lib/types";

  /** The app's secret webhook URL: copy it, with the secret part masked on screen. */
  let { webhook }: { webhook: WebhookView } = $props();
</script>

<Card.Root data-testid="webhook-card">
  <Card.Header>
    <Card.Title class="flex items-center gap-2 text-base"><IconWebhook class="size-5" /> Webhook</Card.Title>
    <Card.Description>
      Optional: a delivery to this URL makes NeoCloud fetch the releases at once. Nothing in it is read, so any event
      (or a CI job's <code>curl -X POST</code> after publishing) works. {webhook.help ?? ""}
    </Card.Description>
  </Card.Header>
  <Card.Content class="space-y-2">
    <CopyField testid="webhook-url" text={webhook.url} display={webhook.display} label="Copy the webhook URL" />
    <p class="text-xs text-muted-foreground">The URL is the secret: keep it private. The host must be able to reach it; without it, releases are found by polling.</p>
  </Card.Content>
</Card.Root>
