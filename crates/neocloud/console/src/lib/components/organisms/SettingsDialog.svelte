<script lang="ts">
  import { IconSettings } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Label } from "$lib/components/ui/label";
  import * as ToggleGroup from "$lib/components/ui/toggle-group";
  import { cn } from "$lib/utils";
  import { type Mode, type Settings, accentPresets } from "$lib/appearance";

  /** Appearance preferences: theme, accent colour, corner radius. */
  let { settings, onchange, onreset }: {
    settings: Settings;
    onchange: (patch: Partial<Settings>) => void;
    onreset: () => void;
  } = $props();
</script>

<Dialog.Root>
  <Dialog.Trigger>
    {#snippet child({ props })}<Button {...props} variant="ghost" size="icon" aria-label="Settings"><IconSettings /></Button>{/snippet}
  </Dialog.Trigger>
  <Dialog.Content>
    <Dialog.Header>
      <Dialog.Title>Settings</Dialog.Title>
      <Dialog.Description>Appearance preferences, saved in this browser.</Dialog.Description>
    </Dialog.Header>
    <div class="grid gap-5">
      <div class="grid gap-2">
        <Label>Theme</Label>
        <ToggleGroup.Root type="single" variant="outline" value={settings.mode} onValueChange={(v) => v && onchange({ mode: v as Mode })}>
          <ToggleGroup.Item value="light">Light</ToggleGroup.Item>
          <ToggleGroup.Item value="dark">Dark</ToggleGroup.Item>
          <ToggleGroup.Item value="system">System</ToggleGroup.Item>
        </ToggleGroup.Root>
      </div>
      <div class="grid gap-2">
        <Label>Accent color</Label>
        <div class="flex flex-wrap items-center gap-2">
          <button type="button" title="Default" aria-label="Default accent" aria-pressed={settings.accent === null}
            onclick={() => onchange({ accent: null })}
            class={cn("size-7 rounded-full border bg-primary ring-offset-2 ring-offset-background", settings.accent === null && "ring-2 ring-ring")}></button>
          {#each accentPresets as preset (preset.value)}
            <button type="button" title={preset.name} aria-label={preset.name} aria-pressed={settings.accent === preset.value}
              onclick={() => onchange({ accent: preset.value })} style="background-color: {preset.value}"
              class={cn("size-7 rounded-full border ring-offset-2 ring-offset-background", settings.accent === preset.value && "ring-2 ring-ring")}></button>
          {/each}
          <Label class="ml-2 gap-2 text-xs text-muted-foreground">
            Custom
            <input type="color" value={settings.accent ?? "#c026d3"} oninput={(e) => onchange({ accent: e.currentTarget.value })}
              class="size-7 cursor-pointer rounded border bg-transparent p-0" />
          </Label>
        </div>
      </div>
      <div class="grid gap-2">
        <Label for="radius">Corner radius <span class="text-muted-foreground">({settings.radius.toFixed(2)} rem)</span></Label>
        <input id="radius" type="range" min={0} max={1.5} step={0.125} value={settings.radius}
          oninput={(e) => onchange({ radius: Number(e.currentTarget.value) })} class="w-full accent-primary" />
      </div>
    </div>
    <Dialog.Footer>
      <Button variant="outline" onclick={onreset}>Reset to defaults</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
