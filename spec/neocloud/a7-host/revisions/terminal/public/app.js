/* global Framework7 */
"use strict";

new Framework7({ el: "#app", theme: "ios", darkMode: true });
document.querySelector(".page-content").classList.add("terminal-unavailable");
const title = document.querySelector("#availability");
const detail = document.querySelector("#availability-detail");
const retry = document.querySelector("#retry");
const canvas = document.querySelector("#canvas");
const form = document.querySelector("#line");
const typed = document.querySelector("#typed");
// One window, one session: this id names the window to the app, and the app names it to the host with the person.
const windowId = (() => {
  let id = sessionStorage.getItem("window-id");
  if (!id) {
    id = crypto.randomUUID();
    sessionStorage.setItem("window-id", id);
  }
  return id;
})();
let session = null;
let current = 0;
let offset = 0;

function headers(extra) {
  const code = sessionStorage.getItem("access-code");
  return { ...(code ? { Authorization: "Bearer " + code } : {}), "x-window": windowId, ...extra };
}

async function call(method, path, body) {
  const response = await fetch(new URL("api/" + path, location.href), {
    method, cache: "no-store", headers: headers(body ? { "Content-Type": "application/json" } : {}),
    body: body ? JSON.stringify(body) : undefined,
  });
  return { response, body: await response.json() };
}

async function pump(requestId) {
  while (session && requestId === current) {
    const { response, body } = await call("GET", "session/" + session + "/output?after=" + offset);
    if (requestId !== current || !session) break; // End Session or a newer refresh took over while this poll was in flight
    if (!response.ok) break;
    canvas.textContent += new TextDecoder().decode(Uint8Array.from(atob(body.data), (c) => c.charCodeAt(0)));
    canvas.scrollTop = canvas.scrollHeight;
    offset = body.next;
    if (body.state !== "running") {
      title.textContent = "The session ended";
      detail.textContent = "Exit status " + body.exit + ".";
      session = null;
      form.hidden = true;
    }
  }
}

async function refresh() {
  const requestId = ++current;
  retry.disabled = true;
  title.textContent = "Checking terminal availability…";
  detail.textContent = "";
  try {
    const { response, body } = await call("GET", "session");
    if (requestId !== current) return;
    if (response.ok) {
      const opened = await call("POST", "session");
      if (requestId !== current) return; // a newer refresh, or End Session, superseded this one
      if (!opened.response.ok) throw new Error("Could not open.");
      session = opened.body.id;
      offset = 0;
      canvas.textContent = "";
      canvas.hidden = false;
      form.hidden = false;
      title.textContent = "Session open";
      detail.textContent = opened.body.reconnected ? "Reconnected to this window’s session." : "";
      pump(requestId);
    } else if (body.code === "pty-provider-unavailable") {
      title.textContent = "The shell could not be started";
      detail.textContent = body.error;
    } else if (response.status === 401 || body.code === "access-not-configured") {
      title.textContent = "Access Code Needed";
      detail.textContent = body.error;
    } else {
      throw new Error("Availability is unknown.");
    }
  } catch {
    if (requestId !== current) return;
    title.textContent = "Couldn’t Check Availability";
    detail.textContent = "Check your NeoCloud connection and try again.";
  } finally {
    if (requestId === current) retry.disabled = false;
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!session) return;
  const bytes = new TextEncoder().encode(typed.value + "\n");
  typed.value = "";
  await call("POST", "session/" + session + "/input", { data: btoa(String.fromCharCode(...bytes)) });
});
document.querySelector("#end").addEventListener("click", async () => {
  if (!session) return;
  const id = session;
  session = null;
  current++; // cancels any refresh still opening a session
  await call("DELETE", "session/" + id);
  form.hidden = true;
  title.textContent = "Session ended";
});
document.querySelector("#access").addEventListener("submit", (event) => {
  event.preventDefault();
  sessionStorage.setItem("access-code", document.querySelector("#code").value.trim());
  document.querySelector("#code").value = "";
  refresh();
});
retry.addEventListener("click", refresh);
refresh();
