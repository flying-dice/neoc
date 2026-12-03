<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { IconPlus } from "@tabler/icons-svelte-runes";
  import DashedCardForm from "./DashedCardForm.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";

  /** The dashed "add something" card the two add forms are made of. */
  const { Story } = defineMeta({
    title: "Molecules/DashedCardForm",
    component: DashedCardForm,
    args: { title: "New thing", onsubmit: (event: SubmitEvent) => event.preventDefault() },
    render: card,
  });
  type Args = Parameters<typeof DashedCardForm>[1];
</script>

{#snippet icon()}<IconPlus class="size-4" />{/snippet}
{#snippet card(args: Args)}
  <div class="w-80">
    <DashedCardForm title={args.title} failure={args.failure} onsubmit={args.onsubmit} {icon}>
      <Input data-testid="dashed-card-form-field" placeholder="a field" aria-label="A field" />
      <Button data-testid="dashed-card-form-submit" type="submit" size="sm">Add</Button>
    </DashedCardForm>
  </div>
{/snippet}

<Story name="Default" />
<Story name="Failed" args={{ failure: "there is already an app called notes" }} />
