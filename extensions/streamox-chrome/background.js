// StreamOx Chrome Extension v0.8 — Zero-Overhead Manifest V3 Service Worker
// Lazy local bridge (no background polling timers), exponential backoff when offline, latency stats.

const DEFAULT_SETTINGS = {
  port: 8787,
  pin: "",
  enable7tv: true,
  enableBttv: true,
  enableFfz: true,
  enableBlerpBridge: true,
  enableNowPlaying: true,
};

// Exponential backoff state when StreamOx desktop app is closed (5s -> 15s -> 60s)
let backoffMs = 0;
let nextAllowedBridgeAt = 0;

function resetBackoff() {
  backoffMs = 0;
  nextAllowedBridgeAt = 0;
}

function bumpBackoff() {
  backoffMs = backoffMs === 0 ? 5000 : backoffMs < 15000 ? 15000 : 60000;
  nextAllowedBridgeAt = Date.now() + backoffMs;
}

async function getSettings() {
  const stored = await chrome.storage.local.get(DEFAULT_SETTINGS);
  return { ...DEFAULT_SETTINGS, ...stored };
}

function bridgeBase(settings) {
  const port = Number(settings.port) || 8787;
  return `http://127.0.0.1:${port}/bridge`;
}

async function bridgeFetch(path, options = {}, force = false) {
  if (!force && Date.now() < nextAllowedBridgeAt) {
    return { ok: false, status: 0, skipped: true, latencyMs: 0 };
  }
  const settings = await getSettings();
  const url = `${bridgeBase(settings)}${path}`;
  const headers = {
    "Content-Type": "application/json",
    "X-StreamOx-Token": (settings.pin || "").trim(),
    ...(options.headers || {}),
  };
  const t0 = Date.now();
  try {
    const resp = await fetch(url, { ...options, headers });
    const latencyMs = Math.max(1, Date.now() - t0);
    const data = await resp.json().catch(() => ({}));
    if (resp.ok) resetBackoff();
    return { ok: resp.ok, status: resp.status, latencyMs, data };
  } catch (err) {
    bumpBackoff();
    return { ok: false, status: 0, latencyMs: 0, error: String(err) };
  }
}

// Register Chrome right-click Context Menus on install/update
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "streamox-send-image",
      title: "StreamOx: Send Image/GIF to Overlay",
      contexts: ["image"],
    });
    chrome.contextMenus.create({
      id: "streamox-send-audio",
      title: "StreamOx: Send Audio to Soundboard",
      contexts: ["audio", "link"],
    });
  });
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "streamox-send-image" && info.srcUrl) {
    await bridgeFetch(
      "/send-asset",
      {
        method: "POST",
        body: JSON.stringify({
          kind: "image",
          url: info.srcUrl,
          title: tab?.title || "Chrome Image",
        }),
      },
      true
    );
  } else if (info.menuItemId === "streamox-send-audio") {
    const url = info.srcUrl || info.linkUrl;
    if (url) {
      await bridgeFetch(
        "/send-asset",
        {
          method: "POST",
          body: JSON.stringify({
            kind: "audio",
            url,
            title: tab?.title || "Chrome Audio Clip",
          }),
        },
        true
      );
    }
  }
});

async function getCachedEmoteCount() {
  const all = await chrome.storage.local.get(null);
  let total = 0;
  for (const [k, v] of Object.entries(all)) {
    if (k.startsWith("emoteCache_v1_") && Array.isArray(v?.entries)) {
      total += v.entries.length;
    }
  }
  return total;
}

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    switch (msg?.type) {
      case "BRIDGE_PING": {
        const res = await bridgeFetch("/ping", { method: "GET" }, true);
        const cachedEmotes = await getCachedEmoteCount();
        sendResponse({ ...res, cachedEmotes });
        break;
      }
      case "BRIDGE_COMMAND": {
        sendResponse(
          await bridgeFetch(
            "/command",
            { method: "POST", body: JSON.stringify(msg.cmd || {}) },
            true
          )
        );
        break;
      }
      case "BRIDGE_EMOTE_SYNC": {
        sendResponse(
          await bridgeFetch("/emote-sync", {
            method: "POST",
            body: JSON.stringify(msg.payload || {}),
          })
        );
        break;
      }
      case "BRIDGE_TRIGGER_SOUND": {
        const s = await getSettings();
        if (!s.enableBlerpBridge) {
          sendResponse({ ok: false, skipped: true });
          return;
        }
        sendResponse(
          await bridgeFetch("/trigger-sound", {
            method: "POST",
            body: JSON.stringify(msg.payload || {}),
          })
        );
        break;
      }
      case "BRIDGE_NOW_PLAYING": {
        const s = await getSettings();
        if (!s.enableNowPlaying) {
          sendResponse({ ok: false, skipped: true });
          return;
        }
        sendResponse(
          await bridgeFetch("/now-playing", {
            method: "POST",
            body: JSON.stringify(msg.payload || {}),
          })
        );
        break;
      }
      case "GET_SETTINGS": {
        sendResponse(await getSettings());
        break;
      }
      default:
        sendResponse({ ok: false, error: "unknown message" });
    }
  })();
  return true;
});
