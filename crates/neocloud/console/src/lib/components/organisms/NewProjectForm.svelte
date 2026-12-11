<script lang="ts">
  import { IconChevronLeft } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Label } from "$lib/components/ui/label";
  import Failure from "../atoms/Failure.svelte";
  import ChoiceGroup from "../molecules/ChoiceGroup.svelte";
  import NameInput from "../molecules/NameInput.svelte";

  /** A new project from a bundled template: a name and a template, created live, then its code opens. The Add project dialog's form for a template. */
  let { templates, name = $bindable(""), template = $bindable("hello"), creating = false, failure, oncreate, onback, oncancel }: {
    templates: string[];
    name?: string;
    template?: string;
    creating?: boolean;
    failure?: string;
    oncreate: (name: string, template: string) => void;
    /** Back to the choice of how to add a project. */
    onback?: () => void;
    oncancel?: () => void;
  } = $props();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!name || creating) return;
    oncreate(name, template);
  }
</script>

<form data-testid="new-project-form" onsubmit={submit} class="grid gap-4">
  <div class="grid gap-2">
    <Label data-testid="new-project-name-label" for="new-project-name">Project name</Label>
    <NameInput testid="new-project-name" id="new-project-name" bind:value={name} placeholder="my-project" label="Project name" />
  </div>
  <div class="grid gap-2">
    <span class="text-sm leading-none font-medium">Template</span>
    <ChoiceGroup testid="new-project-template" choices={templates.map((t) => ({ value: t, label: t }))} value={template} label="Template" onchange={(t) => (template = t)} />
  </div>
  <p class="text-xs text-muted-foreground">Or from a terminal: <code>neocloud init {name || "my-project"} -t {template} && neocloud dev {name || "my-project"}</code></p>
  <Failure error={failure} variant="inline" testid="new-project-form-failure" />
  <Dialog.Footer>
    {#if onback}
      <Button data-testid="new-project-back" type="button" variant="ghost" class="sm:mr-auto" disabled={creating} onclick={onback}><IconChevronLeft />Back</Button>
    {/if}
    {#if oncancel}
      <Button data-testid="new-project-cancel" type="button" variant="outline" disabled={creating} onclick={oncancel}>Cancel</Button>
    {/if}
    <Button data-testid="new-project-submit" type="submit" disabled={!name || creating}>{creating ? "Creating…" : "Create and open code"}</Button>
  </Dialog.Footer>
</form>
