/**
 * The people, agents, channels and messages the stories and the unit tests start from: a small team with two agents
 * of the Agents app, a busy #general, a #design with something for you in it, and an archived channel.
 */
type Message = VosApp.Teams.Message
import { createFakeBackend, type FakeBackend, type FakeOptions } from './fakeApi'
import { whoIs, type Who } from '@vos/kit/members'

/** When everything in a story or a test happened, whatever the day it is looked at: the morning of 9 June 2026. */
export const THEN = '2026-06-09T08:41:00.000Z'
/** What the stories' clock says it is: an hour after `THEN`. */
export const NOW = new Date('2026-06-09T09:41:00.000Z')

/** A member for a story's or a test's directory: a person, active, who joined at the same moment as everyone. */
export function member(id: string, name: string, given: Partial<Omit<VosMember, 'id' | 'name'>> = {}): VosMember {
  return { id, kind: 'user', name, role: '', state: 'active', owner: false, createdAt: Date.parse(THEN), ...given }
}

/** You: the person the window is for, who set the host up. */
export const ADA = member('a1a1a1a1a1a1a1a1', 'Ada Lovelace', { owner: true, avatar: 'indigo' })
export const GRACE = member('b2b2b2b2b2b2b2b2', 'Grace Hopper')
export const ALAN = member('d4d4d4d4d4d4d4d4', 'Alan Turing')
/** A person who can no longer sign in. */
export const LINUS = member('c3c3c3c3c3c3c3c3', 'Linus Torvalds', { state: 'deactivated' })
/** Two agents of the Agents app. */
export const CODER = member('agents:coder', 'Coder', { kind: 'agent', avatar: 'sparkles', role: 'Writes the code', provider: 'agents' })
export const SCRIBE = member('agents:scribe', 'Scribe', { kind: 'agent', role: 'Writes it down', provider: 'agents' })
/** One of the host's own agent contacts: no app provides it, so no channel can have it. */
export const CLAUDE = member('claude', 'Claude', { kind: 'agent' })
export const MEMBERS: readonly VosMember[] = [ADA, GRACE, ALAN, LINUS, CODER, SCRIBE, CLAUDE]

/** A member as the page shows them, from the sample directory. */
export const who = (id: string): Who => whoIs(new Map(MEMBERS.map((m) => [m.id, m])), id)

/** A minute after `THEN`, `minutes` times over. */
export const at = (minutes: number): string => new Date(Date.parse(THEN) + minutes * 60_000).toISOString()

/** A message for a story's or a test's starting point: something said in #general, an hour ago. */
export function message(id: number, author: string, text: string, given: Partial<Omit<Message, 'id' | 'author' | 'text'>> = {}): Message {
  const by = given.by ?? (author.includes(':') || author === 'claude' ? 'agent' : 'user')
  return { id, channel: 1, author, by, kind: 'text', text, mentions: [], state: 'done', created: THEN, ...given }
}

export const GENERAL = { id: 1, name: 'general', archived: false, people: [ADA.id, GRACE.id, LINUS.id], agents: [CODER.id], created: THEN, created_by: ADA.id }
export const DESIGN = { id: 2, name: 'design', archived: false, people: [ADA.id, GRACE.id, ALAN.id], agents: [CODER.id, SCRIBE.id], created: THEN, created_by: GRACE.id }
export const LAUNCH = { id: 3, name: 'old-launch', archived: true, people: [ADA.id, GRACE.id], agents: [], created: THEN, created_by: ADA.id }

/** #general: a morning's talk, two of Grace's grouped, a mention of you, Coder's answer in Markdown, an error row. */
export const GENERAL_MESSAGES: readonly Message[] = [
  message(1, GRACE.id, 'Morning! The release notes are up for review.', { created: at(-1440) }),
  message(2, ADA.id, 'Thanks <@b2b2b2b2b2b2b2b2>, reading them now.', { created: at(0), mentions: [GRACE.id] }),
  message(3, GRACE.id, 'One more thing: <@a1a1a1a1a1a1a1a1> can you check the footer?', { created: at(1), mentions: [ADA.id] }),
  message(4, GRACE.id, 'It still says 2025.', { created: at(2) }),
  message(5, ADA.id, '<@agents:coder> please fix the year in the footer', { created: at(10), mentions: [CODER.id] }),
  message(6, CODER.id, 'Done. I changed **one file**:\n\n- `footer.html`: 2025 → 2026\n\n<script>alert(1)</script>', {
    created: at(11),
    run: 1
  }),
  message(7, ADA.id, '<@agents:coder> and run the tests', { created: at(12), mentions: [CODER.id] }),
  message(8, CODER.id, 'The agent could not be reached.', { created: at(12), kind: 'failure', run: 2 })
]

export const DESIGN_MESSAGES: readonly Message[] = [
  message(20, ALAN.id, 'Which logo do we go with?', { channel: 2, created: at(30) }),
  message(21, GRACE.id, '<@a1a1a1a1a1a1a1a1> what do you think?', { channel: 2, created: at(31), mentions: [ADA.id] })
]

/** The sample team, on a fake backend: Ada has read #general, not #design. */
export function sampleOptions(given: FakeOptions = {}): FakeOptions {
  return {
    channels: [GENERAL, DESIGN, LAUNCH],
    messages: [...GENERAL_MESSAGES, ...DESIGN_MESSAGES],
    read: { 1: 8, 3: 0 },
    members: MEMBERS,
    me: ADA.id,
    agentSays: ['On it', '. The tests **pass**.'],
    ...given
  }
}

export const sample = (given: FakeOptions = {}): FakeBackend => createFakeBackend(sampleOptions(given))
