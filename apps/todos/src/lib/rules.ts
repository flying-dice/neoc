/**
 * The limits a person meets in the window (the vault's Non-functional requirements), each as the one sentence shown
 * under the field it is about. A blank field is not an error: it only keeps Add or Save unavailable.
 */

export const LIMITS = { title: 500, notes: 2000, listName: 60 } as const

/** Why a todo's title cannot be kept, or null. */
export function checkTitle(raw: string): string | null {
  return raw.trim().length > LIMITS.title ? `Use ${LIMITS.title} characters or fewer.` : null
}

/** Why notes cannot be kept, or null. */
export function checkNotes(raw: string): string | null {
  return raw.length > LIMITS.notes ? 'Use 2,000 characters or fewer for notes.' : null
}

/** Why a new list cannot have this name, or null: too long, or the name of another list in any letter case. */
export function checkListName(raw: string, others: readonly string[]): string | null {
  const name = raw.trim()
  if (name === '') return null
  if (name.length > LIMITS.listName) return `Use ${LIMITS.listName} characters or fewer.`
  const same = others.find((other) => other.trim().toLocaleLowerCase() === name.toLocaleLowerCase())
  return same === undefined ? null : `There is a list named “${same}” already. Choose another name.`
}

/** `1 Todo`, `4 Todos`. */
export const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`
