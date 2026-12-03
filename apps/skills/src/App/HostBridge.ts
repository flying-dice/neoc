import type { SkillsEvents, SkillsRpc } from '../lib/skills'

/**
 * The page's only ways to the host: the bridge's globals `RPC` (the app's private methods on the bus) and `vos` (the
 * host's appearance and events, links and tracing). Nothing else here talks to the outside.
 */
export const HostBridge = {
  rpc: {
    skills: () => RPC.send_request('skills', '_skills'),
    addSkill: (params) => RPC.send_request('skills', '_add_skill', params),
    updateSkill: (params) => RPC.send_request('skills', '_update_skill', params),
    removeSkill: (params) => RPC.send_request('skills', '_remove_skill', params)
  } satisfies SkillsRpc,

  events: { on: (name, fn) => vos.host.on(name, fn) } satisfies SkillsEvents,

  /** The host's appearance, as the window's user interface style. */
  get userInterfaceStyle(): 'light' | 'dark' {
    return vos.host.theme === 'dark' ? 'dark' : 'light'
  },

  /** Be told when the host's context (its appearance among it) changes. */
  onContextChange(fn: () => void): () => void {
    return vos.host.on_context(fn)
  },

  /** Open a link in the host, outside this frame (the frame may not navigate or open windows). */
  openLink(url: string): void {
    vos.host.open_link(url).catch((error: unknown) => {
      vos.tracing.warn('could not open the link', { error: String(error), url })
    })
  },

  /** A failure the page caught and turned into something for the person (AGENTS.md: log it once, where it is caught). */
  warn(message: string, fields: Record<string, string>): void {
    vos.tracing.warn(message, fields)
  }
}
