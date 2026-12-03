<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Environment from "./Environment.svelte";
  import { expect, waitFor, within } from "storybook/test";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Environment page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Environment", component: Environment, parameters: { layout: "fullscreen" }, args: { app: "notes" } });

  const page = () => within(document.body);
  /** Open Add module and pick the first result. */
  async function openAndPick() {
    (await page().findByTestId("modules-card-add")).click();
    (await page().findAllByTestId(/^add-module-dialog-option-/))[0]!.click();
  }
  /** Click the first module's remove button: the confirmation opens. */
  async function askToRemove() {
    (await page().findAllByTestId(/^module-row-.*-remove$/))[0]!.click();
    await page().findByTestId("remove-module-dialog");
  }

  /** Remove a variable, save, and remove another while the save is out: the second removal must survive the reload. */
  async function removeWhileSaving() {
    (await page().findByTestId("var-row-GREETING-remove")).click();
    (await page().findByTestId("vars-save")).click();
    (await page().findByTestId("var-row-REGION-remove")).click();
    await waitFor(() => expect(page().getByTestId("vars-save")).toBeEnabled(), { timeout: 3000 });
    await new Promise((done) => setTimeout(done, 500));
    await expect(page().queryByTestId("var-row-REGION")).toBeNull();
    await expect(page().queryByTestId("var-row-GREETING")).toBeNull();
  }
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
<Story name="No modules granted" beforeEach={mockBefore("none-granted")} />
<Story name="Requested modules pending" beforeEach={mockBefore("pending")} />
<Story name="Granting fails" beforeEach={mockBefore("toggle-failing")} />
<Story name="Adding a module fails" beforeEach={mockBefore("toggle-failing")} play={openAndPick} />
<Story name="Adding a module" beforeEach={mockBefore("pending")} play={openAndPick} />
<Story name="Confirming a removal" beforeEach={mockBefore("ready")} play={askToRemove} />
<Story name="Removing a variable while saving" beforeEach={mockBefore("slow-save")} play={removeWhileSaving} />
