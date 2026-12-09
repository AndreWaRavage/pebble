(() => {
  const WS_URL = "ws://127.0.0.1:47291";
  let ws = null;
  let reconnectTimer = null;
  let lastPointer = { x: 0, y: 0 };
  let lastStateJson = "";

  const host = location.hostname;
  const site = host.includes("bilibili.com")
    ? "bilibili"
    : host.includes("youtube.com")
      ? "youtube"
      : "other";

  if (site === "other") return;

  function isTyping() {
    const el = document.activeElement;
    if (!el) return false;
    const tag = el.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
    if (el.isContentEditable) return true;
    return false;
  }

  function isVideoPage() {
    const p = location.pathname;
    if (site === "bilibili") {
      return (
        p.startsWith("/video/") ||
        p.startsWith("/bangumi/play/") ||
        p.startsWith("/festival/") ||
        p.startsWith("/list/")
      );
    }
    if (site === "youtube") {
      return p === "/watch" || p.startsWith("/shorts/") || p.startsWith("/live/");
    }
    return false;
  }

  function findActiveVideo() {
    const videos = Array.from(document.querySelectorAll("video")).filter((v) => {
      const r = v.getBoundingClientRect();
      return r.width > 120 && r.height > 80;
    });
    if (videos.length === 0) return null;
    return videos.sort((a, b) => {
      const ra = a.getBoundingClientRect();
      const rb = b.getBoundingClientRect();
      return rb.width * rb.height - ra.width * ra.height;
    })[0];
  }

  function isPointerOverVideoPlayer() {
    if (!isVideoPage()) return false;
    const el = document.elementFromPoint(lastPointer.x, lastPointer.y);
    if (!el) return false;
    if (site === "bilibili") {
      return Boolean(
        el.closest(
          ".bpx-player-video-area, .bpx-player-video-wrap, .bilibili-player-video-wrap, video"
        )
      );
    }
    if (site === "youtube") {
      return Boolean(
        el.closest(".html5-video-player, #movie_player, ytd-player, video")
      );
    }
    return false;
  }

  function sendState(force = false) {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    const state = {
      type: "state",
      site,
      focused: document.hasFocus(),
      video_page: isVideoPage(),
      over_video: document.hasFocus() && isPointerOverVideoPlayer(),
      typing: isTyping(),
    };
    const json = JSON.stringify(state);
    if (force || json !== lastStateJson) {
      lastStateJson = json;
      ws.send(json);
    }
  }

  function triggerSeek(direction, customStep) {
    const video = findActiveVideo();
    if (!video) return;

    if (typeof customStep === "number" && customStep > 0) {
      const target = Math.max(
        0,
        Math.min(
          isFinite(video.duration) ? video.duration : video.currentTime + customStep,
          video.currentTime + direction * customStep
        )
      );
      video.currentTime = target;
      return;
    }

    // Default mode: dispatch native ArrowLeft / ArrowRight to preserve site HUD
    const key = direction > 0 ? "ArrowRight" : "ArrowLeft";
    const keyCode = direction > 0 ? 39 : 37;
    const target =
      site === "youtube"
        ? document.querySelector("#movie_player") || document.body
        : document.body;

    const evt = new KeyboardEvent("keydown", {
      key,
      code: key,
      keyCode,
      which: keyCode,
      bubbles: true,
      cancelable: true,
    });
    target.dispatchEvent(evt);
  }

  function toggleFullscreen() {
    if (site === "bilibili") {
      const btn = document.querySelector(
        ".bpx-player-ctrl-full, .bilibili-player-video-btn-fullscreen"
      );
      if (btn) {
        btn.click();
        return;
      }
    } else if (site === "youtube") {
      const btn = document.querySelector(".ytp-fullscreen-button");
      if (btn) {
        btn.click();
        return;
      }
    }
    const video = findActiveVideo();
    if (!video) return;
    if (document.fullscreenElement) {
      document.exitFullscreen().catch(() => {});
    } else {
      video.requestFullscreen().catch(() => {});
    }
  }

  function connect() {
    if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
      return;
    }
    try {
      ws = new WebSocket(WS_URL);
      ws.onopen = () => {
        sendState(true);
      };
      ws.onmessage = (event) => {
        try {
          const msg = JSON.parse(event.data);
          if (msg.cmd === "seek") {
            triggerSeek(msg.direction || 1, msg.custom_step || null);
          } else if (msg.cmd === "fullscreen") {
            toggleFullscreen();
          }
        } catch (_) {}
      };
      ws.onclose = () => {
        ws = null;
        scheduleReconnect();
      };
      ws.onerror = () => {
        if (ws) ws.close();
      };
    } catch (_) {
      scheduleReconnect();
    }
  }

  function scheduleReconnect() {
    if (reconnectTimer) return;
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      connect();
    }, 2500);
  }

  window.addEventListener(
    "mousemove",
    (e) => {
      lastPointer.x = e.clientX;
      lastPointer.y = e.clientY;
      sendState();
    },
    { passive: true }
  );

  window.addEventListener("focus", () => sendState(true), { passive: true });
  window.addEventListener("blur", () => sendState(true), { passive: true });
  document.addEventListener("focusin", () => sendState(), { passive: true });
  document.addEventListener("focusout", () => sendState(), { passive: true });
  setInterval(() => sendState(), 500);

  connect();
})();
