/** What the line over the composer says an agent is doing, in the words a person reads. */
type Run = VosApp.Teams.Run

/** What `name` is doing in a run: `Coder is using Read notes.md…`, `Coder is thinking…`. */
export function doing(name: string, run: Pick<Run, 'activity' | 'detail'>): string {
  switch (run.activity) {
    case 'reading':
      return `${name} is reading the channel…`
    case 'thinking':
      return `${name} is thinking…`
    case 'tool':
      return run.detail ? `${name} is using ${run.detail}…` : `${name} is using a tool…`
    case 'writing':
      return `${name} is writing…`
    case 'waiting':
      return `${name} is waiting for permission in Agents…`
  }
}
