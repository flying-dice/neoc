<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Environment from "./Environment.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Environment page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Environment", component: Environment, parameters: { layout: "fullscreen" }, args: { app: "notes" } });

  const until = async <T,>(find: () => T | null | undefined): Promise<T> => {
    for (let i = 0; i < 100; i++) { const found = find(); if (found) return found; await new Promise((r) => setTimeout(r, 50)); }
    throw new Error("not found");
  };
  /** Open Add module and pick the first result. */
  async function openAndPick() {
    const button = await until(() => [...document.querySelectorAll("button")].find((b) => b.textContent?.includes("Add module")));
    button.click();
    const option = await until(() => document.querySelector<HTMLElement>("[role=option]"));
    option.click();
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
