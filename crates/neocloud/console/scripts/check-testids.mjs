// Renders every story of the built Storybook (storybook-static/, from `bun run build-storybook`) in Chromium and fails
// when an interactive element, or a page or dialog root, has no `data-testid`. Run with `bun run check:testids`.
//
//   bun run check:testids              all stories, light theme
//   bun run check:testids --dark       also the dark theme
//   bun run check:testids <story-id>   only the stories whose id contains the text
//
// Chromium comes from Playwright's cache (`npx playwright-core install chromium`); PLAYWRIGHT_CHROMIUM sets a binary.
import { chromium } from "playwright-core";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { dirname, extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "storybook-static");
const args = process.argv.slice(2);
const themes = args.includes("--dark") ? ["Light", "Dark"] : ["Light"];
const only = args.find((a) => !a.startsWith("--"));

/** What needs an id: anything a person can operate, and the roots of dialogs. */
const INTERACTIVE = "button, a[href], input, select, textarea, [role=button], [role=dialog], [role=alertdialog], [role=menuitem], [role=switch], [role=tab], [role=option], [role=radio], [role=checkbox]";
/** Not ours to name: Storybook's own chrome, the toast library, and the hidden form fields UI primitives mirror their state into. */
const IGNORE = "#storybook-docs, .sb-wrapper, [data-sonner-toaster], [data-sonner-toast], input[aria-hidden=true], input[type=hidden], [data-sidebar=rail]";
/** The ui/ primitives showcase draws raw primitives on purpose: they get ids from the organisms that use them. */
const SKIP_STORIES = [/ui-primitives/i];

const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  try {
    const body = await readFile(join(root, path === "/" ? "index.html" : path));
    res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" });
    res.end(body);
  } catch { res.writeHead(404); res.end("not found"); }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;
const index = JSON.parse(await readFile(join(root, "index.json"), "utf8"));
const stories = Object.values(index.entries).filter((e) => e.type === "story" && (!only || e.id.includes(only)) && !SKIP_STORIES.some((p) => p.test(e.id)));

const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM || undefined });
const missing = [];
const broken = [];
let checked = 0;
let elements = 0;
for (const theme of themes) {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  for (const story of stories) {
    await page.goto(`${base}/iframe.html?id=${story.id}&viewMode=story&globals=theme:${theme}`);
    try {
      await page.waitForFunction(() => document.body.classList.contains("sb-show-main") || document.body.classList.contains("sb-show-errordisplay"), null, { timeout: 15000 });
      await page.waitForTimeout(400); // let play functions and polled mock data settle
    } catch { broken.push(`${story.id} (${theme}): did not render`); continue; }
    const found = await page.evaluate(({ INTERACTIVE, IGNORE }) => {
      const describe = (el) => `${el.tagName.toLowerCase()}${el.getAttribute("role") ? `[role=${el.getAttribute("role")}]` : ""} ${(el.getAttribute("aria-label") || el.textContent || el.getAttribute("placeholder") || "").trim().slice(0, 40)}`;
      const all = [...document.querySelectorAll(INTERACTIVE)].filter((el) => !el.closest(IGNORE) && !el.matches(IGNORE));
      return { n: all.length, bad: all.filter((el) => !el.getAttribute("data-testid")).map(describe) };
    }, { INTERACTIVE, IGNORE });
    checked++;
    elements += found.n;
    for (const what of found.bad) missing.push(`${story.id} (${theme}): ${what}`);
  }
}
await browser.close();
server.close();
console.log(`${checked} story renders, ${elements} interactive elements, ${missing.length} without a data-testid`);
for (const line of [...new Set(missing)]) console.log("  missing  " + line);
for (const line of broken) console.log("  broken   " + line);
process.exit(missing.length || broken.length ? 1 : 0);
