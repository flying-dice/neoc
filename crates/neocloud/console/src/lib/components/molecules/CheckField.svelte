<script lang="ts">
  /** A checkbox with a title and a line of explanation under it. */
  let { checked, disabled = false, title, hint, onchange, testid = "check-field" }: {
    checked: boolean;
    disabled?: boolean;
    title: string;
    hint: string;
    onchange: (checked: boolean) => void;
    testid?: string;
  } = $props();
</script>

<label data-testid="{testid}-label" class="flex items-start gap-2 text-sm">
  <input type="checkbox" data-testid={testid} {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} class="mt-0.5 size-4 accent-primary" />
  <span>{title} <span class="block text-xs text-muted-foreground">{hint}</span></span>
</label>
