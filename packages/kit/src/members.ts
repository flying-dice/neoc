/**
 * A member of the host (a person or an agent) as an app shows them: what `ui-member` draws, and the words an app says
 * them in elsewhere (a row's label, a tooltip, a picker's option). An app keeps member ids, never names, and looks each
 * one up in the host's directory (`vos.members`) when it shows it, so a new name or picture shows at once, and an id
 * that names nobody now (an agent that was removed) is shown as such.
 *
 * Pure functions, imported by an app as `@vos/kit/members` and bundled with it; the kit's elements are not (the frame's
 * `/kit/kit.js` is the one copy of those).
 */

/** A member as the host's directory gives them (`vos.members`); only what is shown is read. */
export interface Member {
  readonly id: string
  readonly kind: 'user' | 'agent'
  readonly name: string
  /** An icon name, a colour, or a picture (a `data:` URL); absent for none. */
  readonly avatar?: string
  readonly state: 'active' | 'deactivated'
}

/** A member as an app shows them. */
export interface Who {
  id: string
  /** Their name; for an id that names nobody now, `UNKNOWN`. */
  name: string
  /** Their avatar as `ui-avatar` takes it; empty for none. */
  avatar: string
  agent: boolean
  /** `unknown`: the id names nobody now. A deactivated member keeps their name. */
  state: 'active' | 'deactivated' | 'unknown'
}

/** What an id that names nobody now is called. */
export const UNKNOWN = 'Unknown member'

/** A member of the directory as an app shows them. */
export const whoOf = (member: Member): Who => ({
  id: member.id,
  name: member.name,
  avatar: member.avatar ?? '',
  agent: member.kind === 'agent',
  state: member.state
})

/** The member `id` names, as they are now: for an id that names nobody now, the unknown member. */
export function whoIs(members: ReadonlyMap<string, Member>, id: string): Who {
  const member = members.get(id)
  return member
    ? whoOf(member)
    : { id, name: UNKNOWN, avatar: 'person', agent: false, state: 'unknown' }
}

/** The member a record names by `id`, as they are now (`whoIs`); undefined for nobody: no id, or an empty one. */
export function lookUp(
  members: ReadonlyMap<string, Member>,
  id: string | undefined
): Who | undefined {
  return id === undefined || id === '' ? undefined : whoIs(members, id)
}

/** What a member is, when it is not plain: an agent, no longer active; empty for an active person and for nobody now. */
export function standing(who: Pick<Who, 'agent' | 'state'>): string {
  if (who.state === 'unknown') return ''
  return [who.agent ? 'an agent' : '', who.state === 'deactivated' ? 'no longer active' : '']
    .filter(Boolean)
    .join(', ')
}

/** How a member is said, for a screen reader and a tooltip: their name, and what they are when it is not plain. */
export function described(who: Pick<Who, 'name' | 'agent' | 'state'>): string {
  const what = standing(who)
  return what === '' ? who.name : `${who.name}, ${what}`
}
