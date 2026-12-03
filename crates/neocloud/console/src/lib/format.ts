/** "3 min ago" from Unix seconds. */
export function ago(seconds: number | null | undefined): string {
  if (!seconds) return "—";
  const diff = Math.max(0, Date.now() / 1000 - seconds);
  if (diff < 45) return "just now";
  if (diff < 3600) return `${Math.round(diff / 60)} min ago`;
  if (diff < 86400) return `${Math.round(diff / 3600)} h ago`;
  return `${Math.round(diff / 86400)} d ago`;
}

export const time = (seconds: number) => new Date(seconds * 1000).toLocaleString();
export const clock = (seconds: number) => new Date(seconds * 1000).toLocaleTimeString([], { hour12: false });
export const mib = (bytes: number) => `${(bytes / 1024 / 1024).toFixed(bytes < 10 * 1024 * 1024 ? 1 : 0)} MiB`;
export const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** "48.2 KiB" or "1.5 MiB". */
export const bytes = (count: number) => (count < 1024 * 1024 ? `${(count / 1024).toFixed(1)} KiB` : `${(count / 1024 / 1024).toFixed(1)} MiB`);
