<script lang="ts">
  import { IconClock, IconCode, IconKey, IconLock, IconStack2, IconTable, IconWorld } from "@tabler/icons-svelte-runes";
  import * as Card from "$lib/components/ui/card";
  import GlanceLink from "../molecules/GlanceLink.svelte";
  import { projectHref } from "$lib/links";
  import type { Glance } from "$lib/types";

  /** The project at a glance: counts that link to the page holding each. */
  let { app, glance }: { app: string; glance: Glance } = $props();
</script>

<Card.Root data-testid="glance-card">
  <Card.Header><Card.Title class="text-base">At a glance</Card.Title></Card.Header>
  <Card.Content class="space-y-2 text-sm">
    <GlanceLink testid="glance-modules" icon={IconCode} href={projectHref(app, "code")}>{glance.modules} Luau modules</GlanceLink>
    <GlanceLink testid="glance-assets" icon={IconWorld} href={projectHref(app, "code")}>{glance.assets} static files</GlanceLink>
    <GlanceLink testid="glance-keys" icon={IconKey} href={projectHref(app, "kv")}>{glance.keys} keys</GlanceLink>
    <GlanceLink testid="glance-tables" icon={IconTable} href={projectHref(app, "sql")}>{glance.tables} SQL tables</GlanceLink>
    <GlanceLink testid="glance-vars" icon={IconLock} href={projectHref(app, "environment")}>{glance.vars} variables · {glance.secrets} secrets</GlanceLink>
    <GlanceLink testid="glance-queues" icon={IconStack2} href={projectHref(app, "queues")}>{glance.queues.join(", ") || "no queues"}</GlanceLink>
    <GlanceLink testid="glance-crons" icon={IconClock}>{glance.crons.join(" · ") || "no cron triggers"}</GlanceLink>
  </Card.Content>
</Card.Root>
