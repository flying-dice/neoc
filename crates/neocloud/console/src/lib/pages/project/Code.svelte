<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import SplitLayout from "$lib/components/templates/SplitLayout.svelte";
  import EmptyPanel from "$lib/components/molecules/EmptyPanel.svelte";
  import CodeToolbar from "$lib/components/organisms/CodeToolbar.svelte";
  import FileTree from "$lib/components/organisms/FileTree.svelte";
  import GrantRequestedNotice from "$lib/components/organisms/GrantRequestedNotice.svelte";
  import FileEditor from "$lib/components/organisms/FileEditor.svelte";
  import { codeData } from "$lib/data/code.svelte";

  let { app }: { app: string } = $props();
  const data = codeData(() => app);
</script>

<PageFrame testid="code-page" title="Code" description="The live revision's files. Edit and deploy to make a new revision; every node swaps to it at once. ⌘S deploys." error={data.error} notice={data.state.notice}>
  {#snippet actions()}
    <CodeToolbar dirty={data.state.dirty} changed={data.changed} busy={data.busy} bind:label={data.state.label} ondiscard={data.discard} ondeploy={data.deploy} />
  {/snippet}
  {#if data.state.pending.length > 0}
    <GrantRequestedNotice testid="code-grant-notice" pending={data.state.pending} busy={data.granting} ongrant={data.grantPending}
      message="Deployed, but the app declares modules it has not been granted. Requiring one fails until you grant it." />
  {/if}
  {#if !data.bundle}
    <EmptyPanel testid="code-empty" message={data.loading ? "Loading…" : "Not deployed yet: run `neocloud deploy` in the app's directory."} />
  {:else}
    <SplitLayout tall>
      {#snippet sidebar()}
        <FileTree names={data.names} selected={data.state.selected} entry={data.bundle!.entry} changed={data.changedNames}
          onselect={data.select} onremove={data.remove} onadd={data.add} />
      {/snippet}
      <FileEditor selected={data.state.selected} content={data.content} isEntry={data.state.selected === data.bundle.entry}
        dirty={data.state.dirty} onedit={data.edit} ondeploy={data.deploy} />
    </SplitLayout>
  {/if}
</PageFrame>
