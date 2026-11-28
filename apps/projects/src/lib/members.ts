/**
 * Who is on an issue. An issue keeps member ids, never names: a member is looked up in the host's directory each time
 * they are shown, so a new name or picture shows at once, and an id that names nobody now (an agent that was removed)
 * is shown as such.
 */

/** A member as an issue shows them. */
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

/** The member an issue names by `id`; undefined for nobody (no id). */
export function lookUp(members: ReadonlyMap<string, VosMember>, id: string | undefined): Who | undefined {
  if (id === undefined || id === '') return undefined
  const member = members.get(id)
  return member ? whoOf(member) : { id, name: UNKNOWN, avatar: 'person', agent: false, state: 'unknown' }
}

/** Who an issue can be assigned to: the active members, the people first, then the agents. */
export function assignable(members: readonly VosMember[]): Who[] {
  const active = members.filter((m) => m.state === 'active')
  return [...active.filter((m) => m.kind === 'user'), ...active.filter((m) => m.kind === 'agent')].map(whoOf)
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
