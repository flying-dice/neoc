import type { MemberRow } from '../shell/hostApi'
import { messageOf } from '../shell/errors'
import {
  callParsed,
  memberCodeSchema,
  memberInviteSchema,
  memberListSchema,
  memberResultSchema
} from '../shell/results'
import { host } from './host.svelte'

/** What `host.members.update` may change of a person: a name, a picture or other avatar (`null` takes it away), a role. */
export interface ProfileChange {
  name?: string
  avatar?: string | null
  role?: string
}

/**
 * A pairing code on screen: who it signs in (`name`), why it was made, and when it stops working. It lives here only
 * while it is shown, and is never logged or kept anywhere else.
 */
export interface ShownCode {
  /** `invite`: a person just invited; `person`: a new code for another person; `device`: one for yourself. */
  reason: 'invite' | 'person' | 'device'
  name: string
  code: string
  expiresAt: number
}

/**
 * The people and agents who use the host (Settings > People): who is signed in, the list, and what the person signed
 * in may do: change their own profile, get a code to add a device, and, for the owner, invite, get codes for, deactivate
 * and activate people. The host decides what is allowed; this offers only what it allows.
 */
export class Members {
  /** The members as the host last listed them: the people first, then the agents. */
  list = $state<MemberRow[]>([])
  /** The person signed in, once the host has said. */
  me = $state<MemberRow | null>(null)
  /** The host has listed them at least once: an empty `list` before that says nothing. */
  loaded = $state(false)
  /** What went wrong last, until a read succeeds. */
  error = $state<string | null>(null)
  /** The code on screen, until it is put away. */
  shown = $state<ShownCode | null>(null)
  /** The person a Deactivate was asked for: the page confirms before anything happens. */
  asked = $state<MemberRow | null>(null)
  /** Sign Out was asked for: the page confirms before anything happens. */
  leaving = $state(false)

  /** The people, then the agents. */
  get people(): MemberRow[] {
    return this.list.filter((m) => m.kind === 'user')
  }
  get agents(): MemberRow[] {
    return this.list.filter((m) => m.kind === 'agent')
  }

  /** The person signed in is the owner, who invites and deactivates people. */
  get owner(): boolean {
    return this.me?.owner === true
  }

  /** The member with that id, if the host listed one. */
  byId(id: string): MemberRow | undefined {
    return this.list.find((m) => m.id === id)
  }

  /** Read who is signed in and every member again. */
  async load(): Promise<void> {
    try {
      const [{ member }, { members }] = await Promise.all([
        callParsed(host.api, 'host.members.me', {}, memberResultSchema),
        callParsed(host.api, 'host.members.list', {}, memberListSchema)
      ])
      this.me = member
      this.list = members
      this.loaded = true
      this.error = null
    } catch (e) {
      this.error = `The people of this host could not be read: ${messageOf(e)}`
    }
  }

  /** Read again whenever the host says a member was added or changed (`host.members.changed`). Returns the stop. */
  listen(): () => void {
    return host.api.onNotification((method) => {
      if (method === 'host.members.changed') void this.load()
    })
  }

  /** Change the profile of the person signed in. Resolves whether the host took it. */
  async update(change: ProfileChange): Promise<boolean> {
    const me = this.me
    if (!me) return false
    return this.run(`Your profile could not be changed`, async () => {
      const { member } = await callParsed(
        host.api,
        'host.members.update',
        { id: me.id, ...change },
        memberResultSchema
      )
      this.me = member
      this.list = this.list.map((m) => (m.id === member.id ? member : m))
    })
  }

  /** Invite a person by name (the owner), and show the code their first device signs in with. */
  async invite(name: string): Promise<boolean> {
    return this.run(`${name.trim() || 'That person'} could not be invited`, async () => {
      const invite = await callParsed(
        host.api,
        'host.members.invite',
        { name: name.trim() },
        memberInviteSchema
      )
      this.shown = {
        reason: 'invite',
        name: invite.member.name,
        code: invite.code,
        expiresAt: invite.expiresAt
      }
      await this.load()
    })
  }

  /** Show a new code: for another device of your own, or (the owner) for `person`, whose invite may have run out. */
  async newCode(person?: MemberRow): Promise<boolean> {
    const other = person !== undefined && person.id !== this.me?.id
    return this.run('A code could not be made', async () => {
      const { code, expiresAt } = await callParsed(
        host.api,
        'host.members.code',
        other ? { id: person.id } : {},
        memberCodeSchema
      )
      this.shown = other
        ? { reason: 'person', name: person.name, code, expiresAt }
        : { reason: 'device', name: this.me?.name ?? '', code, expiresAt }
    })
  }

  /** Deactivate a person (the owner): they are signed out of every device and cannot sign in. */
  deactivate(person: MemberRow): Promise<boolean> {
    return this.setActive(person, false)
  }

  /** Let a deactivated person sign in again (the owner). */
  activate(person: MemberRow): Promise<boolean> {
    return this.setActive(person, true)
  }

  private async setActive(person: MemberRow, active: boolean): Promise<boolean> {
    const verb = active ? 'activated' : 'deactivated'
    return this.run(`${person.name} could not be ${verb}`, async () => {
      await host.api.call(active ? 'host.members.activate' : 'host.members.deactivate', {
        id: person.id
      })
      await this.load()
    })
  }

  /** Run a change; a refusal is said above the list (`error`) and resolves false. */
  private async run(failure: string, change: () => Promise<void>): Promise<boolean> {
    try {
      this.error = null
      await change()
      return true
    } catch (e) {
      this.error = `${failure}: ${messageOf(e)}`
      return false
    }
  }
}

export const members = new Members()
