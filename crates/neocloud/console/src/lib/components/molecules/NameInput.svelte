<script lang="ts">
  import { Input } from "$lib/components/ui/input";

  /** A text field for an app or project name: what is typed is lowercased, as names are. */
  let { value = $bindable(""), placeholder, label, testid = "name-input" }: { value?: string; placeholder: string; label: string; testid?: string } = $props();
</script>

<Input data-testid={testid} bind:value oninput={() => (value = value.toLowerCase())} {placeholder} aria-label={label} />
