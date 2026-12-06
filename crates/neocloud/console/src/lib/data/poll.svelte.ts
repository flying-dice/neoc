import { ApiError, type Shape, api, errorMessage } from "./client";

type FeedState = { data: unknown; error: string | undefined; status: number | undefined; loading: boolean };

/** One path's answer, shared by every component polling it: one request per tick, at the fastest subscriber's pace. */
type Feed = {
  state: FeedState;
  subscribers: Map<symbol, { ms: number; expect?: Shape }>;
  timer?: ReturnType<typeof setInterval>;
  pending?: Promise<void>;
};

const feeds = new Map<string, Feed>();

/** Every field any subscriber reads, so one request checks them all. */
function merged(shapes: (Shape | undefined)[]): Shape | undefined {
  let out: Shape | undefined;
  for (const shape of shapes) {
    if (!shape) continue;
    out ??= {};
    for (const [field, kind] of Object.entries(shape)) {
      const had = out[field];
      out[field] = typeof had === "object" && typeof kind === "object" ? merged([had, kind])! : kind;
    }
  }
  return out;
}

function fetchFeed(path: string, feed: Feed): Promise<void> {
  const expect = merged([...feed.subscribers.values()].map((s) => s.expect));
  const run: Promise<void> = api(path, {}, expect)
    .then(
      (data) => { feed.state.data = data; feed.state.error = undefined; feed.state.status = undefined; },
      (e: unknown) => { feed.state.error = errorMessage(e); feed.state.status = e instanceof ApiError ? e.status : undefined; },
    )
    .finally(() => {
      feed.state.loading = false;
      if (feed.pending === run) feed.pending = undefined;
    });
  feed.pending = run;
  return run;
}

/** A tick: skipped while a request for the path is still out. */
const tick = (path: string, feed: Feed) => (feed.pending ? feed.pending : fetchFeed(path, feed));
/** A reload after a change: waits out a request already in flight (it may predate the change), then asks again. */
const reload = async (path: string, feed: Feed) => {
  if (feed.pending) await feed.pending;
  await fetchFeed(path, feed);
};

function restartTimer(path: string, feed: Feed) {
  clearInterval(feed.timer);
  const ms = Math.min(...[...feed.subscribers.values()].map((s) => s.ms));
  feed.timer = setInterval(() => void tick(path, feed), ms);
}

function subscribe(path: string, id: symbol, ms: number, expect?: Shape): Feed {
  let feed = feeds.get(path);
  if (!feed) {
    const state = $state<FeedState>({ data: undefined, error: undefined, status: undefined, loading: true });
    feed = { state, subscribers: new Map() };
    feeds.set(path, feed);
  }
  feed.subscribers.set(id, { ms, expect });
  restartTimer(path, feed);
  void tick(path, feed);
  return feed;
}

function unsubscribe(path: string, id: symbol) {
  const feed = feeds.get(path);
  if (!feed) return;
  feed.subscribers.delete(id);
  if (feed.subscribers.size) {
    restartTimer(path, feed);
  } else {
    clearInterval(feed.timer);
    feeds.delete(path);
  }
}

/**
 * Fetch a control API path now and every `ms`, while the calling component lives. `path` is re-read reactively;
 * returning null pauses it. `expect` names the fields read from the answer; a different answer is a failure, not a crash.
 * Components polling the same path share one request (see `Feed`), so a page and the shell never fetch it twice.
 */
export function poll<T>(path: () => string | null, ms: number, expect?: Shape) {
  const id = Symbol("poll");
  let feed = $state.raw<Feed | null>(null);
  let current: string | null = null;
  $effect(() => {
    const next = path();
    current = next;
    feed = next ? subscribe(next, id, ms, expect) : null;
    return () => {
      if (next) unsubscribe(next, id);
    };
  });
  return {
    get data() { return feed?.state.data as T | undefined; },
    get error() { return feed?.state.error; },
    /** The HTTP status of the failure, when the node answered with one. */
    get status() { return feed?.state.status; },
    get loading() { return feed ? feed.state.loading : true; },
    reload: async () => {
      const target = current;
      const shared = target ? feeds.get(target) : undefined;
      if (target && shared) await reload(target, shared);
    },
  };
}
