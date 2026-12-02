<script lang="ts">
  import { Input } from "$lib/components/ui/input";

  /** A text field for an app or project name: what is typed is lowercased, as names are. */
  let { value = $bindable(""), placeholder, label }: { value?: string; placeholder: string; label: string } = $props();
</script>

<Input bind:value oninput={() => (value = value.toLowerCase())} {placeholder} aria-label={label} />
