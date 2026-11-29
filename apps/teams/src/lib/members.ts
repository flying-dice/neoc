/**
 * Which agents a channel can have. The rest of how Teams shows a member (`Who`, looking one up, how one is said) is the
 * kit's (`@vos/kit/members`).
 */

/** Whether a member is one of the Agents app's agents, which a channel can have: the agents it asks to answer. */
export const isAgentsAgent = (member: VosMember): boolean => member.kind === 'agent' && member.provider === 'agents'
