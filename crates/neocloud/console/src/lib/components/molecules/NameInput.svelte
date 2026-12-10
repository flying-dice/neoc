<script lang="ts">
  import { Input } from "$lib/components/ui/input";

  /** A text field for an app or project name: what is typed is lowercased, as names are. With `id`, a visible `<Label for={id}>` names it; without, `label` does. */
  let { value = $bindable(""), placeholder, label, id, testid = "name-input" }: { value?: string; placeholder: string; label: string; id?: string; testid?: string } = $props();
</script>

<Input data-testid={testid} {id} bind:value oninput={() => (value = value.toLowerCase())} {placeholder} aria-label={id ? undefined : label} />
