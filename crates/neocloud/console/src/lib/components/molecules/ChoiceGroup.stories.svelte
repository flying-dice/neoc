<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ChoiceGroup from "./ChoiceGroup.svelte";

  /** A radio group of pills: pick one of a few values. */
  const { Story } = defineMeta({
    title: "Molecules/ChoiceGroup",
    component: ChoiceGroup,
    args: { label: "Example", onchange: () => {} },
  });
</script>

<Story name="Templates" args={{ choices: [{ value: "hello", label: "hello" }, { value: "notes", label: "notes" }, { value: "platform", label: "platform" }], value: "notes" }} />
<Story name="Release hosts (with icons)" args={{
  choices: [{ value: "github", label: "GitHub Releases", icon: "github" }, { value: "gitlab", label: "GitLab Releases", icon: "gitlab" }],
  value: "gitlab", chipClass: "flex items-center gap-1",
}} />
<Story name="Namespaces (mono)" args={{ choices: [{ value: "", label: "default" }, { value: "registry", label: "registry" }], value: "", mono: true, gap: "gap-1" }} />
