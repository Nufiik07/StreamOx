// StreamOx Chrome Extension v0.8 — Ultra-Lightweight Zero-Lag Content Script
// - Scoped MutationObserver attached ONLY to the chat container (NEVER document.body!)
// - WeakSet deduplication + requestAnimationFrame DocumentFragment batching
// - 6-hour chrome.storage.local emote caching (zero redundant network calls on new tabs)
// - Idle sleep when tab is hidden (document.visibilityState)
(() => {
  const host = location.hostname.toLowerCase();
  const isTwitch = host.includes("twitch.tv");
  const isKick = host.includes("kick.com");
  const isBlerp = host.includes("blerp.com");
  const isYouTube = host.includes("youtube.com");
  const isSpotify = host.includes("spotify.com");

  const CACHE_TTL_MS = 6 * 60 * 60 * 1000; // 6 hours
  const processedNodes = new WeakSet();
  /** @type {Set<HTMLElement>} */
  const pendingElements = new Set();
  let rafScheduled = false;

  /** @type {Map<string, [string, string]>} code -> [url, provider] */
  const emoteMap = new Map();

  let settings = {
    enable7tv: true,
    enableBttv: true,
    enableFfz: true,
    enableBlerpBridge: true,
    enableNowPlaying: true,
  };

  /** @type {MutationObserver | null} */
  let chatObserver = null;
  let mountRetryTimer = null;
  let activePath = location.pathname;

  function loadSettings() {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage({ type: "GET_SETTINGS" }, (res) => {
        if (res && typeof res === "object") settings = { ...settings, ...res };
        resolve(settings);
      });
    });
  }

  function currentChannelSlug() {
    const seg = location.pathname.split("/").filter(Boolean)[0] || "";
    return seg.toLowerCase();
  }

  function cacheKey(channel) {
    const plat = isTwitch ? "twitch" : isKick ? "kick" : "other";
    const flags = `${Number(settings.enable7tv)}${Number(settings.enableBttv)}${Number(settings.enableFfz)}`;
    return `emoteCache_v1_${plat}_${channel}_${flags}`;
  }

  async function safeJson(url) {
    try {
      const r = await fetch(url, { credentials: "omit" });
      if (!r.ok) return null;
      return await r.json();
    } catch {
      return null;
    }
  }

  async function loadAllEmotes() {
    emoteMap.clear();
    const channel = currentChannelSlug();
    if (!channel) return;

    const key = cacheKey(channel);
    const cached = await chrome.storage.local.get(key);
    const hit = cached?.[key];
    if (hit && Date.now() - hit.savedAt < CACHE_TTL_MS && Array.isArray(hit.entries)) {
      for (const [code, url, prov] of hit.entries) {
        emoteMap.set(code, [url, prov]);
      }
      syncBatchToLocalStreamOx(channel);
      return;
    }

    let twitchId = null;

    if (settings.enableFfz || isTwitch) {
      if (isTwitch) {
        const room = await safeJson(`https://api.frankerfacez.com/v1/room/${encodeURIComponent(channel)}`);
        if (room?.room?.twitch_id) twitchId = String(room.room.twitch_id);
        if (settings.enableFfz && room?.sets) addFfzSets(room.sets);
      }
      if (settings.enableFfz) {
        const global = await safeJson("https://api.frankerfacez.com/v1/set/global");
        if (global?.sets) addFfzSets(global.sets);
      }
    }

    if (settings.enableBttv) {
      const global = await safeJson("https://api.betterttv.net/3/cached/emotes/global");
      if (Array.isArray(global)) addBttvList(global);
      if (twitchId) {
        const ch = await safeJson(`https://api.betterttv.net/3/cached/users/twitch/${twitchId}`);
        if (ch?.channelEmotes) addBttvList(ch.channelEmotes);
        if (ch?.sharedEmotes) addBttvList(ch.sharedEmotes);
      }
    }

    if (settings.enable7tv) {
      const global = await safeJson("https://7tv.io/v3/emote-sets/global");
      if (global?.emotes) addSevenTvList(global.emotes);
      if (isTwitch && twitchId) {
        const ch = await safeJson(`https://7tv.io/v3/users/twitch/${twitchId}`);
        if (ch?.emote_set?.emotes) addSevenTvList(ch.emote_set.emotes);
      } else if (isKick) {
        const ch = await safeJson(`https://7tv.io/v3/users/kick/${encodeURIComponent(channel)}`);
        if (ch?.emote_set?.emotes) addSevenTvList(ch.emote_set.emotes);
      }
    }

    // Persist compact array to 6-hour local cache
    const entries = [];
    for (const [code, [url, prov]] of emoteMap.entries()) {
      entries.push([code, url, prov]);
    }
    try {
      await chrome.storage.local.set({ [key]: { savedAt: Date.now(), entries } });
    } catch {
      // Ignore quota errors on very large caches
    }

    syncBatchToLocalStreamOx(channel);
  }

  function syncBatchToLocalStreamOx(channel) {
    if (emoteMap.size === 0 || (!isTwitch && !isKick)) return;
    const list = [];
    for (const [code, [url]] of emoteMap.entries()) {
      list.push({ code, url });
      if (list.length >= 350) break;
    }
    chrome.runtime.sendMessage({
      type: "BRIDGE_EMOTE_SYNC",
      payload: { provider: "7tv", channel, emotes: list },
    });
  }

  function addSevenTvList(arr) {
    for (const e of arr) {
      if (e?.name && e?.id) {
        emoteMap.set(e.name, [`https://cdn.7tv.app/emote/${e.id}/2x.webp`, "7TV"]);
      }
    }
  }

  function addBttvList(arr) {
    for (const e of arr) {
      if (e?.code && e?.id) {
        emoteMap.set(e.code, [`https://cdn.betterttv.net/emote/${e.id}/2x`, "BTTV"]);
      }
    }
  }

  function addFfzSets(sets) {
    for (const set of Object.values(sets)) {
      for (const e of set?.emoticons || []) {
        const raw = e?.urls?.["2"] || e?.urls?.["4"] || e?.urls?.["1"];
        if (e?.name && raw) {
          const url = raw.startsWith("//") ? `https:${raw}` : raw;
          emoteMap.set(e.name, [url, "FFZ"]);
        }
      }
    }
  }

  // Batched rAF DOM replacement — zero layout thrashing even at 100+ msgs/sec!
  function scheduleProcess(el) {
    if (!el || processedNodes.has(el) || emoteMap.size === 0) return;
    pendingElements.add(el);
    if (!rafScheduled) {
      rafScheduled = true;
      requestAnimationFrame(flushPending);
    }
  }

  function flushPending() {
    rafScheduled = false;
    if (pendingElements.size === 0) return;
    const batch = Array.from(pendingElements);
    pendingElements.clear();
    for (const el of batch) {
      if (!el.isConnected || processedNodes.has(el)) continue;
      processedNodes.add(el);
      replaceTextTokens(el);
    }
  }

  function replaceTextTokens(el) {
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) {
      const n = walker.currentNode;
      if (n.nodeValue && n.nodeValue.length > 1) nodes.push(n);
    }
    for (const node of nodes) {
      const raw = node.nodeValue;
      const parts = raw.split(/(\s+)/);
      let hitAny = false;
      for (let i = 0; i < parts.length; i += 2) {
        if (emoteMap.has(parts[i])) {
          hitAny = true;
          break;
        }
      }
      if (!hitAny || !node.parentNode) continue;

      const frag = document.createDocumentFragment();
      for (const part of parts) {
        const entry = emoteMap.get(part);
        if (entry) {
          const img = document.createElement("img");
          img.src = entry[0];
          img.alt = part;
          img.title = `${part} (${entry[1]} via StreamOx)`;
          img.loading = "lazy";
          img.decoding = "async";
          img.style.cssText = "height:26px;vertical-align:middle;margin:0 2px;display:inline-block";
          frag.appendChild(img);
        } else {
          frag.appendChild(document.createTextNode(part));
        }
      }
      node.parentNode.replaceChild(frag, node);
    }
  }

  function findChatContainer() {
    if (isTwitch) {
      return (
        document.querySelector('[role="log"]') ||
        document.querySelector(".chat-scrollable-area__message-container")
      );
    }
    if (isKick) {
      return (
        document.querySelector("#chatroom-messages") ||
        document.querySelector('[class*="chatroom-messages"]') ||
        document.querySelector('[id*="chatroom"]')
      );
    }
    return null;
  }

  function disconnectChatObserver() {
    if (chatObserver) {
      chatObserver.disconnect();
      chatObserver = null;
    }
    if (mountRetryTimer) {
      clearTimeout(mountRetryTimer);
      mountRetryTimer = null;
    }
  }

  function attachChatObserver(attempt = 0) {
    disconnectChatObserver();
    if (!isTwitch && !isKick) return;
    if (document.visibilityState === "hidden") return;

    const container = findChatContainer();
    if (!container) {
      if (attempt < 20) {
        mountRetryTimer = setTimeout(() => attachChatObserver(attempt + 1), 1500);
      }
      return;
    }

    const msgSelector = isTwitch
      ? '[data-a-target="chat-message-text"], .text-fragment'
      : '.chat-entry-content, [class*="chat-message"] span';

    chatObserver = new MutationObserver((mutations) => {
      if (document.visibilityState === "hidden" || emoteMap.size === 0) return;
      for (const m of mutations) {
        for (const node of m.addedNodes) {
          if (!(node instanceof HTMLElement)) continue;
          if (node.matches?.(msgSelector)) scheduleProcess(node);
          const inner = node.querySelectorAll?.(msgSelector);
          if (inner && inner.length) {
            for (const c of inner) scheduleProcess(c);
          }
        }
      }
    });
    // Strictly scoped to the chat container ONLY!
    chatObserver.observe(container, { childList: true, subtree: true });
  }

  function startBlerpObserver() {
    if (!isBlerp && !isTwitch) return;
    document.addEventListener(
      "play",
      (ev) => {
        if (!settings.enableBlerpBridge || document.visibilityState === "hidden") return;
        const target = ev.target;
        if (target instanceof HTMLAudioElement && target.src) {
          const name = (document.title || "Blerp Sound").replace(/\s*[-|].*$/, "").trim();
          chrome.runtime.sendMessage({
            type: "BRIDGE_TRIGGER_SOUND",
            payload: { name, url: target.src, source: isBlerp ? "Blerp" : "Browser" },
          });
        }
      },
      true
    );
  }

  let lastTrackKey = "";
  function startNowPlayingPoll() {
    if (!isYouTube && !isSpotify) return;
    setInterval(() => {
      // Idle sleep when tab is hidden or feature disabled
      if (!settings.enableNowPlaying || document.visibilityState === "hidden") return;
      let title = "";
      let artist = "";
      let playing = true;
      if (isSpotify) {
        title = document.querySelector('[data-testid="context-item-link"]')?.textContent?.trim() || "";
        artist = document.querySelector('[data-testid="context-item-info-subtitles"]')?.textContent?.trim() || "";
        const pauseBtn = document.querySelector('[data-testid="control-button-playpause"]')?.getAttribute("aria-label") || "";
        playing = pauseBtn.toLowerCase().includes("pause");
      } else if (isYouTube) {
        const video = document.querySelector("video");
        title = document.querySelector("h1.ytd-watch-metadata yt-formatted-string, h1.title")?.textContent?.trim() || "";
        artist = document.querySelector("#channel-name a")?.textContent?.trim() || "";
        playing = video ? !video.paused : false;
      }
      if (!title) return;
      const key = `${title}|${artist}|${playing}`;
      if (key === lastTrackKey) return;
      lastTrackKey = key;
      chrome.runtime.sendMessage({
        type: "BRIDGE_NOW_PLAYING",
        payload: { title, artist, source: isSpotify ? "Spotify" : "YouTube", playing },
      });
    }, 5000);
  }

  // Handle SPA channel navigation cleanly on Twitch & Kick
  function checkSpaNav() {
    if (document.visibilityState === "hidden") return;
    if (location.pathname !== activePath) {
      activePath = location.pathname;
      if (isTwitch || isKick) {
        loadAllEmotes().then(() => attachChatObserver(0));
      }
    }
  }
  window.addEventListener("popstate", checkSpaNav);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") {
      checkSpaNav();
      if (!chatObserver && (isTwitch || isKick)) attachChatObserver(0);
    }
  });

  chrome.storage.onChanged.addListener((changes) => {
    for (const [k, v] of Object.entries(changes)) {
      settings[k] = v.newValue;
    }
    if (changes.enable7tv || changes.enableBttv || changes.enableFfz) {
      loadAllEmotes();
    }
  });

  (async () => {
    await loadSettings();
    if (isTwitch || isKick) {
      await loadAllEmotes();
      attachChatObserver(0);
    }
    startBlerpObserver();
    startNowPlayingPoll();
  })();
})();
