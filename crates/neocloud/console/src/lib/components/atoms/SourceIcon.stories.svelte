<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SourceIcon from "./SourceIcon.svelte";

  /** The brand mark of a release host: GitHub, GitLab, or a package for anything else. */
  const { Story } = defineMeta({ title: "Atoms/SourceIcon", component: SourceIcon, args: { class: "size-6" } });
</script>

<Story name="GitHub" args={{ kind: "github" }} />
<Story name="GitLab" args={{ kind: "gitlab" }} />
<Story name="Other" args={{ kind: "s3" }} />
