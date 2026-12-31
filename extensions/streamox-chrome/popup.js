const DEFAULT_SETTINGS = {
  port: 8787,
  pin: "",
  enable7tv: true,
  enableBttv: true,
  enableFfz: true,
  enableBlerpBridge: true,
  enableNowPlaying: true,
};

const el = (id) => document.getElementById(id);

async function loadUI() {
  const s = { ...DEFAULT_SETTINGS, ...(await chrome.storage.local.get(DEFAULT_SETTINGS)) };
  el("portInput").value = s.port;
  el("pinInput").value = s.pin;
  el("chk7tv").checked = s.enable7tv;
  el("chkBttv").checked = s.enableBttv;
  el("chkFfz").checked = s.enableFfz;
  el("chkBlerp").checked = s.enableBlerpBridge;
  el("chkNowPlaying").checked = s.enableNowPlaying;
  await refreshStatus();
}

async function saveToggles() {
  await chrome.storage.local.set({
    enable7tv: el("chk7tv").checked,
    enableBttv: el("chkBttv").checked,
    enableFfz: el("chkFfz").checked,
    enableBlerpBridge: el("chkBlerp").checked,
    enableNowPlaying: el("chkNowPlaying").checked,
  });
}

async function refreshStatus() {
  const res = await new Promise((resolve) =>
    chrome.runtime.sendMessage({ type: "BRIDGE_PING" }, resolve)
  );
  const dot = el("statusDot");
  const lbl = el("statusLabel");
  const hint = el("connHint");
  const grid = el("scenesGrid");
  const tag = el("activeSceneTag");
  const perf = el("perfStats");
  const cached = res?.cachedEmotes ?? 0;

  if (res?.ok && res.data?.ok) {
    dot.classList.add("online");
    lbl.textContent = res.data.is_live ? "Connected (LIVE)" : "Connected";
    lbl.style.color = "#10B981";
    hint.textContent = `Linked to StreamOx v${res.data.version || "0.8"} on localhost.`;
    if (perf) perf.textContent = `${cached} emotes | ${res.latencyMs || 1} ms`;

    const scenes = res.data.scenes || [];
    const activeId = res.data.active_scene_id || "";
    const activeScene = scenes.find((s) => s.id === activeId);
    tag.textContent = activeScene ? activeScene.name : "Blank";

    grid.innerHTML = scenes.length
      ? scenes
          .map(
            (s) =>
              `<button class="btn ${s.id === activeId ? "active" : ""}" data-scene="${s.id}">${s.name}</button>`
          )
          .join("")
      : `<div class="hint" style="grid-column:span 2">No scenes created yet.</div>`;

    grid.querySelectorAll("button[data-scene]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        await sendCommand({ cmd: "switch_scene", scene_id: btn.dataset.scene });
        setTimeout(refreshStatus, 250);
      });
    });

    const muteBtn = el("btnMute");
    muteBtn.textContent = res.data.mic_muted ? "Unmute Mic" : "Mute Mic";
    muteBtn.className = "btn " + (res.data.mic_muted ? "danger" : "");
  } else {
    dot.classList.remove("online");
    lbl.textContent = res?.status === 401 ? "Bad PIN" : "Offline";
    lbl.style.color = res?.status === 401 ? "#EF4444" : "#68738A";
    hint.textContent =
      res?.status === 401
        ? "PIN mismatch. Copy the 6-char PIN from StreamOx -> Remote."
        : "Start Mobile Remote in StreamOx (default port 8787) and enter PIN.";
    grid.innerHTML = "";
    tag.textContent = "";
    if (perf) perf.textContent = `${cached} emotes | idle`;
  }
}

function sendCommand(cmd) {
  return new Promise((resolve) =>
    chrome.runtime.sendMessage({ type: "BRIDGE_COMMAND", cmd }, resolve)
  );
}

el("saveConnBtn").addEventListener("click", async () => {
  await chrome.storage.local.set({
    port: Number(el("portInput").value) || 8787,
    pin: (el("pinInput").value || "").trim().toUpperCase(),
  });
  await refreshStatus();
});

for (const id of ["chk7tv", "chkBttv", "chkFfz", "chkBlerp", "chkNowPlaying"]) {
  el(id).addEventListener("change", saveToggles);
}

el("btnClip").addEventListener("click", async () => {
  await sendCommand({ cmd: "save_clip" });
});

el("btnMute").addEventListener("click", async () => {
  await sendCommand({ cmd: "toggle_mute" });
  setTimeout(refreshStatus, 250);
});

loadUI();
