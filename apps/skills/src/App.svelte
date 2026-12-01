<script lang="ts">
  import { App, f7, f7ready } from 'framework7-svelte'
  import { Skills, type SkillsEvents, type SkillsRpc } from './lib/skills.svelte'
  import SkillsPage from './pages/SkillsPage.svelte'

  // The composition root: the one place the state meets the real backend (the app's private methods on the bus, the
  // global `RPC`), the host's events and appearance, and Framework7.
  const rpc: SkillsRpc = {
    skills: () => RPC.send_request('skills', '_skills'),
    addSkill: (params) => RPC.send_request('skills', '_add_skill', params),
    updateSkill: (params) => RPC.send_request('skills', '_update_skill', params),
    removeSkill: (params) => RPC.send_request('skills', '_remove_skill', params)
  }
  const events: SkillsEvents = { on: (name, fn) => vos.host.on(name, fn) }
  const skills = new Skills(rpc, events)

  // The page follows the host's appearance (the bridge's `vos.host.theme`, and each change of the host context), and
  // Framework7's dark mode is its `dark` class on this frame's own <html>.
  const dark = (): boolean => vos.host.theme === 'dark'
  const params = { name: 'Skills', theme: 'ios', darkMode: dark(), touch: { tapHold: false } }

  f7ready(() => {
    vos.host.on_context(() => f7.setDarkMode(dark()))
  })
</script>

<App {...params} class="skills-app">
  <SkillsPage {skills} />
</App>

<style>
  /*
   * The app's colours, on its own root (Framework7 mounts every page and modal inside it): the vos tint and red, which
   * hold 4.5:1 for text in both appearances where iOS's #007aff and #ff3b30 do not on white (the vault's design wins on
   * colour). Framework7's own `dark` class on this frame's <html> switches them.
   */
  :global(.skills-app) {
    --f7-theme-color: #0066cc;
    --f7-theme-color-rgb: 0, 102, 204;
    --f7-theme-color-shade: #0055aa;
    --f7-theme-color-tint: #1a80e6;
    --skills-red: #d70015;
    /* a chosen row: white on it holds 4.5:1 (the Library's row too, filled as the design has it) */
    --skills-selection: #0066cc;
    --f7-menu-list-item-selected-bg-color: var(--skills-selection);
    --f7-menu-list-item-selected-text-color: #fff;
    /* secondary text at 4.5:1 on the grouped rows and background (Framework7's 45% black is about 4:1) */
    --f7-list-item-text-text-color: rgba(60, 60, 67, 0.78);
    --f7-list-item-after-text-color: rgba(60, 60, 67, 0.78);
    --f7-list-item-footer-text-color: rgba(60, 60, 67, 0.78);
    --f7-block-footer-text-color: rgba(60, 60, 67, 0.78);
    --f7-panel-left-width: 280px;
    /*
     * The design's surfaces and bars (Framework7's variables, not new rules): the grouped background under every
     * column, bars 50 points high on that same background with no hairline, rows on the grouped-row fill.
     */
    --f7-page-bg-color: #f2f2f7;
    --f7-list-strong-bg-color: #fff;
    --f7-bars-bg-color: #f2f2f7;
    --f7-bars-bg-color-rgb: 242, 242, 247;
    --f7-bars-translucent-opacity: 1;
    --f7-navbar-height: 50px;
    --f7-navbar-title-font-size: 17px;
    /* the Library's large title, at the sidebar's 24-point margin (the bar lives in its view, outside the page) */
    --f7-navbar-large-title-padding-left: 24px;
    --f7-navbar-large-title-height: 44px;
    --f7-navbar-large-title-padding-vertical: 4px;
    --f7-block-footer-font-size: 13px;
    --skills-hairline: rgba(60, 60, 67, 0.29);
    /* long-form text (a skill's body, its source, the editor) on the primary background; code on the secondary fill */
    --skills-body-bg: #fff;
    --skills-body-rgb: 255, 255, 255;
    --skills-card-bg: #f2f2f7;
    --skills-code-fill: rgba(120, 120, 128, 0.16);
    --f7-list-item-border-color: var(--skills-hairline);
  }
  :global(html.dark .skills-app) {
    --f7-theme-color: #409cff;
    --f7-theme-color-rgb: 64, 156, 255;
    --f7-theme-color-shade: #1a88ff;
    --f7-theme-color-tint: #66b0ff;
    --skills-red: #ff6961;
    --skills-selection: #2d6db3;
    --f7-list-item-text-text-color: rgba(235, 235, 245, 0.6);
    --f7-list-item-after-text-color: rgba(235, 235, 245, 0.6);
    --f7-list-item-footer-text-color: rgba(235, 235, 245, 0.6);
    --f7-block-footer-text-color: rgba(235, 235, 245, 0.6);
    --f7-page-bg-color: #1c1c1e;
    --f7-list-strong-bg-color: #2c2c2e;
    --f7-bars-bg-color: #1c1c1e;
    --f7-bars-bg-color-rgb: 28, 28, 30;
    --skills-hairline: rgba(84, 84, 88, 0.6);
    --skills-body-bg: #1c1c1e;
    --skills-body-rgb: 28, 28, 30;
    --skills-card-bg: #2c2c2e;
    --skills-code-fill: rgba(120, 120, 128, 0.32);
  }
  :global(.skills-app .color-red) {
    --f7-theme-color: var(--skills-red);
  }
  /* visible focus for the keyboard (Framework7 takes the outline off links and fields) */
  :global(.skills-app :is(a, button, [tabindex]):focus-visible) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -2px;
  }
</style>
