<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";

  /** Asks before an app loses a module: names the app and the module, and what stops working. */
  let { open = $bindable(false), app, module, summary = "", onconfirm }: {
    open?: boolean;
    app: string;
    module: string;
    /** What the module does, to say what the app loses. */
    summary?: string;
    onconfirm: () => void;
  } = $props();

  function confirm() {
    open = false;
    onconfirm();
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content data-testid="remove-module-dialog" class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title data-testid="remove-module-dialog-title">Remove {module}?</Dialog.Title>
      <Dialog.Description data-testid="remove-module-dialog-message">
        <code class="font-semibold">{app}</code> will no longer be able to require <code class="font-semibold">{module}</code>{summary ? ` (${summary.charAt(0).toLowerCase()}${summary.slice(1)})` : ""}.
        Code that needs it fails to load, so the app stops serving on every node until the module is granted again.
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button data-testid="remove-module-dialog-cancel" variant="outline" onclick={() => (open = false)}>Cancel</Button>
      <Button data-testid="remove-module-dialog-confirm" variant="destructive" onclick={confirm}>Remove {module}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
