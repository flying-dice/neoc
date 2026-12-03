<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import CardGrid from "$lib/components/templates/CardGrid.svelte";
  import EnvVarsCard from "$lib/components/organisms/EnvVarsCard.svelte";
  import SecretsCard from "$lib/components/organisms/SecretsCard.svelte";
  import ModulesCard from "$lib/components/organisms/ModulesCard.svelte";
  import { environmentData } from "$lib/data/environment.svelte";

  let { app }: { app: string } = $props();
  const data = environmentData(() => app);
</script>

<PageFrame testid="environment-page" title="Environment" description={'What require("neocloud:env").get(name) returns: variables ship with each revision, secrets are write-only and encrypted at rest.'} error={data.error}>
  <CardGrid>
    <EnvVarsCard vars={data.state.vars} dirty={data.state.dirty} busy={data.busy} canSave={data.canSave}
      onedit={data.editVar} onremove={data.removeVar} onadd={data.addVar} onsave={data.saveVars} />
    <SecretsCard secrets={data.secrets} busy={data.busy} onset={data.setSecret} ondelete={data.deleteSecret} />
  </CardGrid>
  {#if data.grantsLoaded}
    <ModulesCard {app} listed={data.listed} available={data.available} pending={data.pending} history={data.history} busy={data.granting}
      ongrant={(m) => data.toggleModule(m, true)} onrevoke={(m) => data.toggleModule(m, false)} ongrantrequested={data.grantRequested} />
  {/if}
</PageFrame>
