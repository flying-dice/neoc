<script lang="ts">
  import { IconCode, IconExternalLink } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { appUrl, projectHref } from "$lib/links";

  /** The overview's header buttons: open the code, open the app. */
  let { app }: { app: string } = $props();
</script>

<Button variant="outline" href={projectHref(app, "code")}><IconCode /> Code</Button>
<Button href={appUrl(app)} target="_blank"><IconExternalLink /> Open app</Button>
