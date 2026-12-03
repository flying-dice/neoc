<script lang="ts">
  import ChoiceGroup from "../molecules/ChoiceGroup.svelte";
  import SearchInput from "../molecules/SearchInput.svelte";

  /** The key-value page's header controls: pick a namespace (when there are several) and filter keys by prefix. */
  let { namespaces, namespace, prefix = $bindable(""), onnamespace }: {
    namespaces: string[];
    namespace: string;
    prefix?: string;
    onnamespace: (namespace: string) => void;
  } = $props();
</script>

{#if namespaces.length > 1}
  <ChoiceGroup testid="kv-namespaces" choices={namespaces.map((ns) => ({ value: ns, label: ns || "default" }))} value={namespace} label="Namespace" onchange={onnamespace} mono gap="gap-1" />
{/if}
<SearchInput testid="kv-prefix" bind:value={prefix} placeholder="key prefix" class="w-72" inputClass="font-mono text-xs" />
