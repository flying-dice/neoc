<script lang="ts">
  import type { Snippet } from "svelte";
  import AppShell from "$lib/components/templates/AppShell.svelte";
  import AppSidebar from "$lib/components/organisms/AppSidebar.svelte";
  import SiteHeader from "$lib/components/organisms/SiteHeader.svelte";
  import SettingsDialog from "$lib/components/organisms/SettingsDialog.svelte";
  import TokenDialog from "$lib/components/organisms/TokenDialog.svelte";
  import { Toaster } from "$lib/components/ui/sonner";
  import { shellData } from "$lib/data/shell.svelte";

  let { children }: { children: Snippet } = $props();
  const shell = shellData();
</script>

<AppShell testid="console-shell">
  {#snippet sidebar()}<AppSidebar route={shell.route} revision={shell.revision} />{/snippet}
  {#snippet header()}
    <SiteHeader route={shell.route} status={shell.status} healthy={shell.healthy} unreachable={shell.unreachable}>
      {#snippet tools()}
        <TokenDialog open={shell.tokenNeeded} token={shell.token} onopenchange={shell.setTokenNeeded} onsave={shell.saveToken} onforget={shell.forgetToken} />
        <SettingsDialog settings={shell.settings} onchange={shell.updateSettings} onreset={shell.resetSettings} />
      {/snippet}
    </SiteHeader>
  {/snippet}
  {@render children()}
</AppShell>
<Toaster position="bottom-right" richColors />
