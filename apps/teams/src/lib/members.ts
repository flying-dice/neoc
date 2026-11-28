/**
 * Who is in a channel and who said what. Teams keeps member ids, never names: a member is looked up in the host's
 * directory each time they are shown, so a new name or picture shows at once, and an id that names nobody now (an agent
 * that was removed) is shown as such.
 */

/** A member as Teams shows them. */
export interface Who {
  id: string
  /** Their name; for an id that names nobody now, `UNKNOWN`. */
  name: string
  /** Their avatar as `<ui-avatar>` takes it; empty for none. */
  avatar: string
  agent: boolean
  /** `unknown`: the id names nobody now. A deactivated member keeps their name. */
  state: 'active' | 'deactivated' | 'unknown'
}

/** What an id that names nobody now is called. */
export const UNKNOWN = 'Unknown member'

export const whoOf = (member: VosMember): Who => ({
  id: member.id,
  name: member.name,
  avatar: member.avatar ?? '',
  agent: member.kind === 'agent',
  state: member.state
})

/** The member `id` names, as they are now: an id that names nobody now is the unknown member. */
export function lookUp(members: ReadonlyMap<string, VosMember>, id: string): Who {
  const member = members.get(id)
  return member ? whoOf(member) : { id, name: UNKNOWN, avatar: 'person', agent: false, state: 'unknown' }
}

/** What a member is, when it is not plain: an agent, no longer active; empty for an active person. */
export function standing(who: Who): string {
  if (who.state === 'unknown') return ''
  return [who.agent ? 'an agent' : '', who.state === 'deactivated' ? 'no longer active' : ''].filter(Boolean).join(', ')
}

/** How a member is said, for a screen reader and a tooltip: their name, and what they are when it is not plain. */
export function described(who: Who): string {
  const what = standing(who)
  return what === '' ? who.name : `${who.name}, ${what}`
}

/** The name a member is shown with in a list: `Name (no longer active)` for someone who can no longer act. */
export function shownName(who: Who): string {
  return who.state === 'deactivated' ? `${who.name} (no longer active)` : who.name
}

/** Whether a member is one of the Agents app's agents, which a channel can have: the agents it asks to answer. */
export const isAgentsAgent = (member: VosMember): boolean => member.kind === 'agent' && member.provider === 'agents'
