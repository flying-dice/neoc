<script lang="ts">
  import { IconSearch } from "@tabler/icons-svelte-runes";
  import { Input } from "$lib/components/ui/input";

  /** A text input with a magnifier. `class` sizes the wrapper, `inputClass` styles the field. */
  let { value = $bindable(""), placeholder, ariaLabel, class: className = "", inputClass = "", testid = "search-input" }: {
    value?: string;
    placeholder: string;
    ariaLabel?: string;
    class?: string;
    inputClass?: string;
    testid?: string;
  } = $props();
</script>

<div class="relative {className}">
  <IconSearch class="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
  <Input data-testid={testid} bind:value {placeholder} class="pl-8 {inputClass}" aria-label={ariaLabel} />
</div>
