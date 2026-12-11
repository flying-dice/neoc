<script lang="ts" module>
  /** Where the dialog is: the choice of how to add, a release host's form (`releases:<kind>`), or the template form. */
  export type AddProjectStep = "choose" | "template" | `releases:${string}`;
</script>

<script lang="ts">
  import { tick } from "svelte";
  import { IconChevronRight, IconPlus, IconTemplate } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import SourceIcon from "../atoms/SourceIcon.svelte";
  import AddFromReleasesForm, { type ReleaseDraft } from "./AddFromReleasesForm.svelte";
  import NewProjectForm from "./NewProjectForm.svelte";
  import { slug } from "$lib/testid";
  import type { NewSource, SourceKindView } from "$lib/types";

  /**
   * The Projects toolbar's Add project button and its dialog. It first asks how to add the project (a release host, or a
   * template), then shows only that form; Back returns to the choice. It does not close while an add is in progress, a
   * failed add stays in its form, and each opening starts again at the choice with empty forms and no failure.
   */
  let { open = $bindable(false), step = $bindable("choose"), templates, kinds, creating = false, createFailure, adding = false, addFailure, oncreate, onadd, onreset = () => {} }: {
    open?: boolean;
    step?: AddProjectStep;
    templates: string[];
    /** The release hosts the node offers, with their hints. */
    kinds: SourceKindView[];
    creating?: boolean;
    createFailure?: string;
    adding?: boolean;
    addFailure?: string;
    oncreate: (name: string, template: string) => void;
    /** Resolves true when the app was added. */
    onadd: (source: NewSource) => Promise<boolean>;
    /** Forget the last try's failure: called when the dialog opens and when it goes back to the choice. */
    onreset?: () => void;
  } = $props();

  const busy = $derived(creating || adding);
  const kind = $derived(step.startsWith("releases:") ? kinds.find((k) => `releases:${k.kind}` === step) : undefined);
  const shown = $derived<AddProjectStep>(step === "template" ? "template" : kind ? step : "choose");
  const heading = $derived(
    shown === "template"
      ? { title: "New project from a template", description: "Creates a live app from a template bundled with NeoCloud, then opens its code to edit here." }
      : kind
        ? { title: `Add from ${kind.title}`, description: "NeoCloud installs the archives your CI attaches to each release; it never builds from source." }
        : { title: "Add project", description: "Install an app from the archives its releases publish, or start one from a template and write its code here." },
  );

  // Each opening is a new session: the forms start empty (and so without a token), at the choice, with no failure.
  let session = $state(0);
  let releaseDrafts = $state<Record<string, ReleaseDraft>>({});
  let templateName = $state("");
  let templateChoice = $state("hello");
  let body = $state<HTMLElement | null>(null);

  function setOpen(next: boolean) {
    if (next === open) return;
    if (!next && busy) return; // an add in flight stays in view until it answers
    if (next) {
      onreset();
      step = "choose";
      session += 1;
      releaseDrafts = {};
      templateName = "";
      templateChoice = "hello";
    }
    open = next;
  }

  /** Move to another step and put focus where the person continues: a form's first field, or the option they came from. */
  async function go(next: AddProjectStep) {
    const from = shown;
    onreset();
    step = next;
    await tick();
    const target = next === "choose" ? body?.querySelector<HTMLElement>(`[data-step="${from}"]`) : body?.querySelector<HTMLElement>("input");
    target?.focus();
  }
  const close = () => setOpen(false);
  const back = () => go("choose");
</script>

{#snippet option(to: AddProjectStep, testid: string, icon: string, title: string, hint: string)}
  <button type="button" data-testid={testid} data-step={to} onclick={() => go(to)}
    class="flex w-full items-center gap-3 rounded-lg border px-3 py-2.5 text-left transition outline-none hover:border-primary/50 hover:bg-muted focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:hover:bg-muted/50">
    <span class="grid size-8 shrink-0 place-items-center rounded-md bg-muted text-foreground">
      {#if icon === "template"}<IconTemplate class="size-4" />{:else}<SourceIcon kind={icon} class="size-4" testid="{testid}-icon" />{/if}
    </span>
    <span class="min-w-0 flex-1">
      <span class="block text-sm font-medium">{title}</span>
      <span class="block text-xs text-muted-foreground">{hint}</span>
    </span>
    <IconChevronRight class="size-4 shrink-0 text-muted-foreground" />
  </button>
{/snippet}

<Dialog.Root bind:open={() => open, setOpen}>
  <Dialog.Trigger>
    {#snippet child({ props })}<Button {...props} data-testid="add-project"><IconPlus />Add project</Button>{/snippet}
  </Dialog.Trigger>
  <Dialog.Content data-testid="add-project-dialog" class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg"
    escapeKeydownBehavior={busy ? "ignore" : "close"} interactOutsideBehavior={busy ? "ignore" : "close"}>
    <Dialog.Header>
      <Dialog.Title data-testid="add-project-dialog-title" class="flex items-center gap-2">
        {#if kind}<SourceIcon kind={kind.kind} class="size-4" testid="add-project-dialog-title-icon" />{/if}{heading.title}
      </Dialog.Title>
      <Dialog.Description data-testid="add-project-dialog-description">{heading.description}</Dialog.Description>
    </Dialog.Header>
    <div bind:this={body}>
      {#key session}
        {#if shown === "template"}
          <NewProjectForm bind:name={templateName} bind:template={templateChoice} {templates} {creating} failure={createFailure} {oncreate} onback={back} oncancel={close} />
        {:else if kind}
          <AddFromReleasesForm {kind} initial={releaseDrafts[kind.kind]} {adding} failure={addFailure} {onadd}
            onback={(draft) => { if (kind) releaseDrafts[kind.kind] = draft; back(); }} oncancel={close} />
        {:else}
          <div data-testid="add-project-choice" class="grid gap-5">
            <section class="grid gap-2" aria-labelledby="add-project-from-releases">
              <h3 id="add-project-from-releases" class="text-xs font-medium tracking-wide text-muted-foreground uppercase">From release archives</h3>
              {#each kinds as k (k.kind)}
                {@render option(`releases:${k.kind}`, `add-project-source-${slug(k.kind)}`, k.kind, k.title, `${k.defaultHost} or a self-hosted server`)}
              {/each}
            </section>
            <section class="grid gap-2" aria-labelledby="add-project-write-here">
              <h3 id="add-project-write-here" class="text-xs font-medium tracking-wide text-muted-foreground uppercase">Write it here</h3>
              {@render option("template", "add-project-source-template", "template", "From a template", "Create a live app, then edit its code in the console")}
            </section>
            <Dialog.Footer>
              <Button data-testid="add-project-cancel" type="button" variant="outline" onclick={close}>Cancel</Button>
            </Dialog.Footer>
          </div>
        {/if}
      {/key}
    </div>
  </Dialog.Content>
</Dialog.Root>
