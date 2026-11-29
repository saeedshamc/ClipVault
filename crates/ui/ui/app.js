const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const searchEl = document.getElementById("search");
const listEl = document.getElementById("list");
const statusEl = document.getElementById("status");
const hotkeyEl = document.getElementById("hotkey");

/** @type {Array<{id:number,kind:string,pinned:boolean,total_size:number,text:string,source_app:string|null,last_used_at:string}>} */
let items = [];
let selected = 0;
let searchTimer = null;

function setStatus(msg) {
  if (!msg) {
    statusEl.hidden = true;
    statusEl.textContent = "";
    return;
  }
  statusEl.hidden = false;
  statusEl.textContent = msg;
}

function formatBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function formatTime(iso) {
  try {
    const d = new Date(iso);
    return d.toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return iso;
  }
}

function render() {
  if (!items.length) {
    listEl.innerHTML = `<li class="empty">No clipboard items yet.<br/>Copy something, then press the hotkey.</li>`;
    return;
  }
  listEl.innerHTML = items
    .map((item, idx) => {
      const preview = (item.text || "").trim() || `(${item.kind})`;
      const src = item.source_app ? ` · ${escapeHtml(item.source_app)}` : "";
      return `<li class="item${idx === selected ? " selected" : ""}" role="option" data-idx="${idx}" aria-selected="${idx === selected}">
        <span class="pin">${item.pinned ? "★" : ""}</span>
        <div class="body">
          <div class="text">${escapeHtml(preview)}</div>
          <div class="meta">${formatTime(item.last_used_at)} · ${formatBytes(item.total_size)}${src}</div>
        </div>
        <span class="kind">${escapeHtml(item.kind)}</span>
      </li>`;
    })
    .join("");

  const sel = listEl.querySelector(".item.selected");
  if (sel) sel.scrollIntoView({ block: "nearest" });
}

function escapeHtml(s) {
  return String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

async function refresh() {
  try {
    const q = searchEl.value.trim();
    items = q
      ? await invoke("search_items", { query: q, limit: 80 })
      : await invoke("list_items", { limit: 80 });
    selected = Math.min(selected, Math.max(0, items.length - 1));
    setStatus("");
    render();
  } catch (err) {
    items = [];
    setStatus(`Daemon unavailable: ${err}`);
    render();
  }
}

async function pasteSelected() {
  const item = items[selected];
  if (!item) return;
  try {
    await invoke("paste_item", { id: item.id });
    await getCurrentWindow().hide();
  } catch (err) {
    setStatus(String(err));
  }
}

async function togglePin() {
  const item = items[selected];
  if (!item) return;
  try {
    await invoke("pin_item", { id: item.id, pinned: !item.pinned });
    await refresh();
  } catch (err) {
    setStatus(String(err));
  }
}

async function deleteSelected() {
  const item = items[selected];
  if (!item) return;
  try {
    await invoke("delete_item", { id: item.id });
    await refresh();
  } catch (err) {
    setStatus(String(err));
  }
}

function moveSelection(delta) {
  if (!items.length) return;
  selected = (selected + delta + items.length) % items.length;
  render();
}

searchEl.addEventListener("input", () => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    selected = 0;
    refresh();
  }, 120);
});

listEl.addEventListener("click", (ev) => {
  const row = ev.target.closest(".item");
  if (!row) return;
  selected = Number(row.dataset.idx);
  render();
  pasteSelected();
});

document.addEventListener("keydown", (ev) => {
  const inSearch = document.activeElement === searchEl;

  if (ev.key === "Escape") {
    ev.preventDefault();
    getCurrentWindow().hide();
    return;
  }
  if (ev.key === "ArrowDown") {
    ev.preventDefault();
    moveSelection(1);
    return;
  }
  if (ev.key === "ArrowUp") {
    ev.preventDefault();
    moveSelection(-1);
    return;
  }
  if (ev.key === "Enter" && !ev.isComposing) {
    ev.preventDefault();
    pasteSelected();
    return;
  }
  if (!inSearch && (ev.key === "p" || ev.key === "P") && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    togglePin();
    return;
  }
  if (ev.key === "Delete" || (ev.key === "Backspace" && !inSearch)) {
    ev.preventDefault();
    deleteSelected();
    return;
  }
  if (!inSearch && ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
    searchEl.focus();
  }
});

async function boot() {
  try {
    const history = String(await invoke("get_hotkey_label")).replaceAll("Super", "Win");
    const pause = String(await invoke("get_pause_hotkey_label")).replaceAll("Super", "Win");
    hotkeyEl.textContent = `${history} · ${pause} pause`;
  } catch {
    /* keep default */
  }
  await listen("clipvault-refresh", () => {
    searchEl.value = "";
    selected = 0;
    refresh();
    searchEl.focus();
  });
  await listen("clipvault-pause", (event) => {
    const paused = event.payload === true;
    setStatus(paused ? "Capture paused (Ctrl+Win+P to resume)" : "");
  });
  await refresh();
  searchEl.focus();
}

boot();
