<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AddProjectDialog from "./AddProjectDialog.svelte";
  import { kindViews, templates } from "$lib/data/mocks/fixtures";
  import type { NewSource } from "$lib/types";

  /** Add project: the toolbar's button and its dialog. It first asks how to add the project, then shows only that form; Back returns to the choice. */
  const { Story } = defineMeta({
    title: "Organisms/AddProjectDialog",
    component: AddProjectDialog,
    parameters: { layout: "fullscreen" },
    args: { open: true, templates, kinds: kindViews, oncreate: () => {}, onadd: async (_: NewSource) => false },
  });
</script>

<Story name="Choose how to add" />
<Story name="GitHub Releases" args={{ step: "releases:github" }} />
<Story name="GitLab Releases" args={{ step: "releases:gitlab" }} />
<Story name="Adding (stays open)" args={{ step: "releases:github", adding: true }} />
<Story name="Add failed" args={{ step: "releases:github", addFailure: "401 from api.github.com: bad credentials" }} />
<Story name="From a template" args={{ step: "template" }} />
<Story name="Creating (stays open)" args={{ step: "template", creating: true }} />
<Story name="Create failed" args={{ step: "template", createFailure: "there is already an app called notes" }} />
<Story name="Closed (the button)" args={{ open: false }} />
