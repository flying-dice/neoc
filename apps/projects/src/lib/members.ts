/**
 * Who an issue can be assigned to. The rest of how an issue shows a member (`Who`, looking one up, how one is said) is
 * the kit's (`@vos/kit/members`).
 */
import { whoOf, type Who } from '@vos/kit/members'

/** Who an issue can be assigned to: the active members, the people first, then the agents. */
export function assignable(members: readonly VosMember[]): Who[] {
  const active = members.filter((m) => m.state === 'active')
  return [...active.filter((m) => m.kind === 'user'), ...active.filter((m) => m.kind === 'agent')].map(whoOf)
}
