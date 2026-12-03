<script lang="ts">
  import { IconPlus } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import ChoiceGroup from "../molecules/ChoiceGroup.svelte";
  import DashedCardForm from "../molecules/DashedCardForm.svelte";
  import NameInput from "../molecules/NameInput.svelte";

  /** The dashed "New project" card: a name and a template. */
  let { templates, creating = false, failure, oncreate }: {
    templates: string[];
    creating?: boolean;
    failure?: string;
    oncreate: (name: string, template: string) => void;
  } = $props();

  let name = $state("");
  let template = $state("hello");
  function submit(event: SubmitEvent) {
    event.preventDefault();
    oncreate(name, template);
  }
</script>

<DashedCardForm testid="new-project-form" title="New project" {failure} onsubmit={submit}>
  {#snippet icon()}<IconPlus class="size-4" />{/snippet}
  <NameInput testid="new-project-name" bind:value={name} placeholder="my-project" label="Project name" />
  <ChoiceGroup testid="new-project-template" choices={templates.map((t) => ({ value: t, label: t }))} value={template} label="Template" onchange={(t) => (template = t)} />
  <Button data-testid="new-project-submit" type="submit" size="sm" disabled={!name || creating}>{creating ? "Creating…" : "Create and open code"}</Button>
  <p class="text-xs text-muted-foreground">Or from a terminal: <code>neocloud init {name || "my-project"} -t {template} && neocloud dev {name || "my-project"}</code></p>
</DashedCardForm>
