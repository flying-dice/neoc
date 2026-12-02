<script lang="ts">
  import { IconKey } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";
  import { token } from "$lib/api";
  import { auth } from "$lib/auth.svelte";

  let value = $state(token.get());
  const open = $derived(auth.needed);
  function save(event: SubmitEvent) {
    event.preventDefault();
    token.set(value.trim());
    auth.needed = false;
    window.location.reload();
  }
</script>

<Dialog.Root open={open} onOpenChange={(next) => (auth.needed = next)}>
  <Dialog.Trigger>
    {#snippet child({ props })}<Button {...props} variant="ghost" size="icon" aria-label="API token"><IconKey /></Button>{/snippet}
  </Dialog.Trigger>
  <Dialog.Content>
    <form onsubmit={save} class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>API token</Dialog.Title>
        <Dialog.Description>
          This node guards its control API with a bearer token (<code>NEOCLOUD_API_TOKEN</code>). It is kept in this browser only.
        </Dialog.Description>
      </Dialog.Header>
      <div class="grid gap-2">
        <Label for="token">Token</Label>
        <Input id="token" type="password" autocomplete="off" bind:value placeholder="dev-token" />
      </div>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => { value = ""; token.set(""); }}>Forget</Button>
        <Button type="submit">Save and reload</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
