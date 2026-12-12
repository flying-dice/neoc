<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import RevisionsTable from "$lib/components/organisms/RevisionsTable.svelte";
  import { deploymentsData } from "$lib/data/deployments.svelte";

  let { app }: { app: string } = $props();
  const data = deploymentsData(() => app);
  let files = $state<FileList>();
  let fileInput = $state<HTMLInputElement | null>(null);
  let label = $state("");
  const file = $derived(files?.[0]);
  const busy = $derived(data.uploading || data.busy !== undefined);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!file || busy) return;
    if (await data.deployPackage(file, label)) {
      if (fileInput) fileInput.value = "";
      files = undefined;
      label = "";
    }
  }
</script>

<PageFrame testid="deployments-page" title="Deployments" description={data.packageUploads ? "Upload a package to deploy a new revision, or preview and restore an earlier one." : "Preview or restore a previous revision."} error={data.error} notice={data.notice}>
  {#if data.packageUploads}
    <form class="flex flex-wrap items-end gap-3 rounded-lg border p-4" onsubmit={submit}>
      <div class="min-w-56 flex-1 space-y-2">
        <Label for="deployments-package-file">App package</Label>
        <Input id="deployments-package-file" data-testid="deployments-package-file" bind:ref={fileInput}
          type="file" accept=".zip,.tar.gz,.luau,.app.ntar,.app.ntar.gz" aria-describedby="deployments-package-help"
          bind:files disabled={busy} required />
        <p id="deployments-package-help" class="text-xs text-muted-foreground">ZIP, tar.gz, Luau bundle, or sealed .app.ntar.</p>
      </div>
      <div class="min-w-40 flex-1 space-y-2 self-start">
        <Label for="deployments-package-label">Revision label</Label>
        <Input id="deployments-package-label" data-testid="deployments-package-label" bind:value={label}
          placeholder={file?.name ?? "Defaults to filename"} disabled={busy} />
      </div>
      <Button type="submit" data-testid="deployments-package-submit" disabled={!file || busy} class="self-center">
        {data.uploading ? "Deploying…" : "Deploy package"}
      </Button>
    </form>
  {/if}
  <RevisionsTable {app} revisions={data.revisions} loading={data.loading} busy={data.uploading ? "upload" : data.busy} onrollback={data.rollback} onaccept={data.accept} />
</PageFrame>
