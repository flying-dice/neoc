/**
 * A channel's messages as the page lays them out: newest at the bottom, a line for each day, and messages by one author
 * within five minutes of each other under one header (avatar, name, time). An error row stands on its own.
 */
type Message = VosApp.Teams.Message

/** How long after an author's message their next one still goes under the same header. */
export const GROUP_MS = 5 * 60 * 1000

/** One row of a channel: a day's line, a message (with its header when it starts a group), or an error row. */
export type Row =
  | { kind: 'day'; key: string; label: string }
  | { kind: 'message'; key: string; message: Message; first: boolean }
  | { kind: 'failure'; key: string; message: Message }

/** The day a time falls on, where the page is: `2026-06-09`. */
export function dayOf(iso: string): string {
  const at = new Date(iso)
  return `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}-${String(at.getDate()).padStart(2, '0')}`
}

/** What a day's line says: Today, Yesterday, or the date (with its year when it is not this year's). */
export function dayLabel(iso: string, now: Date): string {
  const day = dayOf(iso)
  if (day === dayOf(now.toISOString())) return 'Today'
  const yesterday = new Date(now)
  yesterday.setDate(now.getDate() - 1)
  if (day === dayOf(yesterday.toISOString())) return 'Yesterday'
  const at = new Date(iso)
  return new Intl.DateTimeFormat(undefined, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    ...(at.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' })
  }).format(at)
}

/** The time of a message, as the page shows it: `09:41`. */
export function timeOf(iso: string): string {
  return new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' }).format(new Date(iso))
}

/** The rows of a channel's messages, oldest first. */
export function rows(messages: readonly Message[], now: Date): Row[] {
  const out: Row[] = []
  let day = ''
  let last: Message | undefined
  for (const message of messages) {
    const today = dayOf(message.created)
    if (today !== day) {
      out.push({ kind: 'day', key: `day-${today}`, label: dayLabel(message.created, now) })
      day = today
      last = undefined
    }
    if (message.kind === 'failure') {
      out.push({ kind: 'failure', key: `m-${message.id}`, message })
      last = undefined
      continue
    }
    const grouped =
      last !== undefined && last.author === message.author && Date.parse(message.created) - Date.parse(last.created) <= GROUP_MS
    out.push({ kind: 'message', key: `m-${message.id}`, message, first: !grouped })
    last = message
  }
  return out
}
