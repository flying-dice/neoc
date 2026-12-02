/** Browser storage that may be blocked (cookies off, a sandboxed frame): reads give null and writes are dropped, never a throw. */
export function readStorage(key: string): string | null {
  try { return window.localStorage.getItem(key); } catch { return null; }
}

/** Store `value`, or forget the key when it is empty. Returns false when storage is unavailable. */
export function writeStorage(key: string, value: string): boolean {
  try {
    if (value) window.localStorage.setItem(key, value);
    else window.localStorage.removeItem(key);
    return true;
  } catch { return false; }
}
