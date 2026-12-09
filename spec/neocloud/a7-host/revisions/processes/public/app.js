/* global Framework7 */
"use strict";

new Framework7({ el: "#app", theme: "ios", darkMode: "auto" });
let route = "processes";
const title = document.querySelector("#availability");
const detail = document.querySelector("#availability-detail");
const retry = document.querySelector("#retry");
const rows = document.querySelector("#rows");
let current = 0;

function headers() {
  const code = sessionStorage.getItem("access-code");
  return code ? { Authorization: "Bearer " + code } : {};
}

function line(text, sub) {
  const li = document.createElement("li");
  const inner = document.createElement("div");
  inner.className = "item-content";
  const body = document.createElement("div");
  body.className = "item-inner";
  const t = document.createElement("div");
  t.className = "item-title";
  t.textContent = text;
  const after = document.createElement("div");
  after.className = "item-after";
  after.textContent = sub || "";
  body.append(t, after);
  inner.append(body);
  li.append(inner);
  return li;
}

async function end(id, how, name) {
  if (!confirm((how === "terminate" ? "Ask “" : "Force “") + name + "” to " + (how === "terminate" ? "quit?" : "stop? It cannot clean up."))) return;
  const response = await fetch(new URL("api/processes/" + id + "/" + how, location.href), {
    method: "POST", headers: { ...headers(), "Content-Type": "application/json" }, body: JSON.stringify({ confirm: true }),
  });
  const body = await response.json();
  refresh(response.ok ? "Ended: " + body.signal : "Not ended: " + (body.error || body.code));
}

function show(body) {
  const list = rows.querySelector("ul");
  list.replaceChildren();
  if (route === "machine") {
    const tiles = [["Kernel", body.kernel], ["Processors", body.cpus], ["Load", body.load.map((n) => n.toFixed(2)).join(" ")],
      ["Memory available", Math.round(body.mem_available_kb / 1024) + " of " + Math.round(body.mem_total_kb / 1024) + " MB"]];
    for (const [k, v] of tiles) list.append(line(k, String(v)));
  } else {
    for (const p of body.processes) {
      const li = line(p.name + " (" + p.pid + ")", Math.round(p.rss_kb / 1024) + " MB · " + p.cpu_ticks + " ticks");
      if (p.managed) {
        for (const [how, label] of [["terminate", "Terminate"], ["force-terminate", "Force Terminate"]]) {
          const b = document.createElement("button");
          b.className = "button button-small";
          b.type = "button";
          b.textContent = label;
          b.addEventListener("click", () => end(p.id, how, p.name));
          li.querySelector(".item-inner").append(b);
        }
      }
      list.append(li);
    }
  }
  rows.hidden = false;
}

async function refresh(message) {
  const requestId = ++current;
  retry.disabled = true;
  title.textContent = "Reading the Machine…";
  detail.textContent = typeof message === "string" ? message : "";
  rows.hidden = true;
  try {
    const response = await fetch(new URL("api/" + route, location.href), { cache: "no-store", headers: headers() });
    const body = await response.json();
    if (requestId !== current) return;
    if (response.ok) {
      title.textContent = route === "machine" ? "This Machine" : body.processes.length + " Processes";
      show(body);
    } else if (body.code === "process-provider-unavailable") {
      title.textContent = "This machine could not be measured";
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

for (const control of document.querySelectorAll("[data-reading]")) {
  control.addEventListener("click", () => {
    route = control.dataset.reading;
    for (const choice of document.querySelectorAll("[data-reading]")) {
      choice.classList.toggle("button-active", control === choice);
      choice.setAttribute("aria-pressed", String(control === choice));
    }
    refresh();
  });
}

document.querySelector("#access").addEventListener("submit", (event) => {
  event.preventDefault();
  sessionStorage.setItem("access-code", document.querySelector("#code").value.trim());
  document.querySelector("#code").value = "";
  refresh();
});
retry.addEventListener("click", () => refresh());
refresh();
