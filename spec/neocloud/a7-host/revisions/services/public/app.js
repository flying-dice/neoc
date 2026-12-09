/* global Framework7 */
"use strict";

new Framework7({ el: "#app", theme: "ios", darkMode: "auto" });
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
  after.textContent = sub;
  body.append(t, after);
  inner.append(body);
  li.append(inner);
  return li;
}

async function refresh() {
  const requestId = ++current;
  retry.disabled = true;
  title.textContent = "Asking the service manager…";
  detail.textContent = "";
  rows.hidden = true;
  try {
    const response = await fetch(new URL("api/services", location.href), { cache: "no-store", headers: headers() });
    const body = await response.json();
    if (requestId !== current) return;
    if (response.ok) {
      title.textContent = body.services.length + " Approved Services" + (body.failed ? " · " + body.failed + " could not be read" : "");
      const list = rows.querySelector("ul");
      // each approved name has its own answer: a status, or the reason this one could not be read
      list.replaceChildren(...body.services.map((s) => line(s.ok ? s.description || s.unit : s.unit, s.ok ? s.active + " (" + s.sub + ")" : "not read: " + s.error)));
      rows.hidden = false;
    } else if (body.code === "service-provider-unavailable") {
      title.textContent = "No Service Manager";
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

document.querySelector("#access").addEventListener("submit", (event) => {
  event.preventDefault();
  sessionStorage.setItem("access-code", document.querySelector("#code").value.trim());
  document.querySelector("#code").value = "";
  refresh();
});
retry.addEventListener("click", refresh);
refresh();
