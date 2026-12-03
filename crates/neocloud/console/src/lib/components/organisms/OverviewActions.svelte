<script lang="ts">
  import { IconCode, IconExternalLink, IconTrash } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { appUrl, projectHref } from "$lib/links";

  /** The overview's header buttons: delete the app, open the code, open the app. */
  let { app, ondelete }: { app: string; ondelete: () => void } = $props();
</script>

<Button data-testid="overview-delete" variant="outline" class="text-destructive" onclick={ondelete}><IconTrash /> Delete</Button>
<Button data-testid="overview-open-code" variant="outline" href={projectHref(app, "code")}><IconCode /> Code</Button>
<Button data-testid="overview-open-app" href={appUrl(app)} target="_blank"><IconExternalLink /> Open app</Button>
