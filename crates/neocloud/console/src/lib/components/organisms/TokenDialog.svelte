<script lang="ts">
  import { untrack } from "svelte";
  import { IconKey } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";

  /** The control API's bearer token: opens by itself when the API answers 401. */
  let { open, token, onopenchange, onsave, onforget }: {
    open: boolean;
    /** The token kept in this browser, to start the field with. */
    token: string;
    onopenchange: (open: boolean) => void;
    onsave: (token: string) => void;
    onforget: () => void;
  } = $props();

  let value = $state(untrack(() => token));
  function save(event: SubmitEvent) {
    event.preventDefault();
    onsave(value.trim());
  }
</script>

<Dialog.Root {open} onOpenChange={onopenchange}>
  <Dialog.Trigger>
    {#snippet child({ props })}<Button {...props} data-testid="token-open" variant="ghost" size="icon" aria-label="API token"><IconKey /></Button>{/snippet}
  </Dialog.Trigger>
  <Dialog.Content data-testid="token-dialog">
    <form data-testid="token-form" onsubmit={save} class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>API token</Dialog.Title>
        <Dialog.Description>
          This node guards its control API with a bearer token (<code>NEOCLOUD_API_TOKEN</code>). It is kept in this browser only.
        </Dialog.Description>
      </Dialog.Header>
      <div class="grid gap-2">
        <Label for="token">Token</Label>
        <Input id="token" data-testid="token-input" type="password" autocomplete="off" bind:value placeholder="dev-token" />
      </div>
      <Dialog.Footer>
        <Button data-testid="token-forget" type="button" variant="outline" onclick={() => { value = ""; onforget(); }}>Forget</Button>
        <Button data-testid="token-save" type="submit">Save and reload</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
