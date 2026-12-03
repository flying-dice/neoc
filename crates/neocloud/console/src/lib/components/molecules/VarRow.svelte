<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";

  /** An environment variable: name and value inputs, and a remove button. */
  let { name, value, onname, onvalue, onremove, testid = "var-row" }: {
    name: string;
    value: string;
    onname: (name: string) => void;
    onvalue: (value: string) => void;
    onremove: () => void;
    testid?: string;
  } = $props();
</script>

<div data-testid={testid} class="flex gap-2">
  <Input data-testid="{testid}-name" value={name} oninput={(e) => onname(e.currentTarget.value)} placeholder="NAME" class="w-48 font-mono text-xs" />
  <Input data-testid="{testid}-value" {value} oninput={(e) => onvalue(e.currentTarget.value)} placeholder="value" class="font-mono text-xs" />
  <Button data-testid="{testid}-remove" size="icon" variant="ghost" aria-label="Remove" onclick={onremove}><IconTrash /></Button>
</div>
