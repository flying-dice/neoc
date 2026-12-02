<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";

  /** An environment variable: name and value inputs, and a remove button. */
  let { name, value, onname, onvalue, onremove }: {
    name: string;
    value: string;
    onname: (name: string) => void;
    onvalue: (value: string) => void;
    onremove: () => void;
  } = $props();
</script>

<div class="flex gap-2">
  <Input value={name} oninput={(e) => onname(e.currentTarget.value)} placeholder="NAME" class="w-48 font-mono text-xs" />
  <Input {value} oninput={(e) => onvalue(e.currentTarget.value)} placeholder="value" class="font-mono text-xs" />
  <Button size="icon" variant="ghost" aria-label="Remove" onclick={onremove}><IconTrash /></Button>
</div>
