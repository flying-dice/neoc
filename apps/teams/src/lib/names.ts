/** A channel's name: letters, digits and dashes, 1 to 80 characters (the backend's rule, server/store.luau). */

export const NAME_MAX = 80

/** What is wrong with a channel's name as it is typed, or null when nothing is. Blank says nothing until it is sent. */
export function nameProblem(name: string): string | null {
  const trimmed = name.trim()
  if (trimmed === '') return null
  if (!/^[\p{L}\p{N}-]+$/u.test(trimmed)) return 'Use letters, digits and dashes, with no spaces.'
  if ([...trimmed].length > NAME_MAX) return `At most ${NAME_MAX} characters.`
  return null
}
