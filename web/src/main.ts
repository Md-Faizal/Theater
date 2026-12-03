import { INDIAN_OTT_PLATFORMS, MediaBridge } from "./media-bridge";
import { TheaterMinimap, type RemotePlayerDot } from "./minimap";

interface AccountProfile {
  user_id: string;
  username?: string | null;
  display_name: string;
  profile_complete: boolean;
}

interface WasmApi {
  default: (input?: string | { module_or_path: string }) => Promise<unknown>;
  start_threater: (roomId: string, username: string, soloMode: boolean) => void;
  dispatch_threater_command: (cmd: string) => void;
}

const apiPrefix = window.location.pathname.startsWith("/fun") ? "/fun" : "";
const apiUrl = (path: string) => `${apiPrefix}${path.startsWith("/") ? path : `/${path}`}`;

const canvas = document.getElementById("threater-canvas") as HTMLCanvasElement;
const telemetryEl = document.getElementById("threater-telemetry") as HTMLElement;
const topBar = document.getElementById("top-bar") as HTMLElement;
const crosshairWrap = document.getElementById("crosshair-wrap") as HTMLElement;
const contextPrompt = document.getElementById("context-prompt") as HTMLElement;
const lookHint = document.getElementById("look-hint") as HTMLElement;
const minimapCard = document.getElementById("minimap-card") as HTMLElement;
const minimapCanvas = document.getElementById("minimap-canvas") as HTMLCanvasElement;
const cinemaDock = document.getElementById("cinema-dock") as HTMLElement;

const hudRoomName = document.getElementById("hud-room-name") as HTMLElement;
const zoneBadge = document.getElementById("zone-badge") as HTMLElement;
const fpsBadge = document.getElementById("fps-badge") as HTMLElement;
const btnLights = document.getElementById("btn-lights") as HTMLButtonElement;
const btnPacing = document.getElementById("btn-pacing") as HTMLButtonElement;
const selectScale = document.getElementById("select-scale") as HTMLSelectElement;
const btnFly = document.getElementById("btn-fly") as HTMLButtonElement;
const btnRespawn = document.getElementById("btn-respawn") as HTMLButtonElement;
const btnToggleDock = document.getElementById("btn-toggle-dock") as HTMLButtonElement;
const btnExpandMap = document.getElementById("btn-expand-map") as HTMLButtonElement;

const joinScreen = document.getElementById("join-screen") as HTMLElement;
const roomInput = document.getElementById("room-input") as HTMLInputElement;
const nexusUserPill = document.getElementById("nexus-user-pill") as HTMLElement;
const nexusAuthBox = document.getElementById("nexus-auth-box") as HTMLElement;
const nexusIdentifier = document.getElementById("nexus-identifier") as HTMLInputElement;
const nexusPassword = document.getElementById("nexus-password") as HTMLInputElement;
const nexusOtpCode = document.getElementById("nexus-otp-code") as HTMLInputElement;
const nexusSigninBtn = document.getElementById("nexus-signin-btn") as HTMLButtonElement;
const nexusOtpBtn = document.getElementById("nexus-otp-btn") as HTMLButtonElement;
const authStatus = document.getElementById("auth-status") as HTMLElement;
const enterMultiplayerBtn = document.getElementById("enter-multiplayer-btn") as HTMLButtonElement;
const enterSoloBtn = document.getElementById("enter-solo-btn") as HTMLButtonElement;
const wasmProgress = document.getElementById("wasm-progress") as HTMLElement;

const cinemaVideo = document.getElementById("cinema-video") as HTMLVideoElement;
const videoTime = document.getElementById("video-time") as HTMLElement;
const btnPlayPause = document.getElementById("btn-play-pause") as HTMLButtonElement;
const btnSkipBack = document.getElementById("btn-skip-back") as HTMLButtonElement;
const btnSkipFwd = document.getElementById("btn-skip-fwd") as HTMLButtonElement;
const btnMute = document.getElementById("btn-mute") as HTMLButtonElement;
const selectSpeed = document.getElementById("select-speed") as HTMLSelectElement;
const seekSlider = document.getElementById("seek-slider") as HTMLInputElement;
const volumeSlider = document.getElementById("volume-slider") as HTMLInputElement;
const sensSlider = document.getElementById("sens-slider") as HTMLInputElement;
const showcaseSelect = document.getElementById("showcase-select") as HTMLSelectElement;
const loadStreamBtn = document.getElementById("load-stream-btn") as HTMLButtonElement;
const customUrlInput = document.getElementById("custom-url-input") as HTMLInputElement;
const playUrlBtn = document.getElementById("play-url-btn") as HTMLButtonElement;
const localFileInput = document.getElementById("local-file-input") as HTMLInputElement;
const localFileBtn = document.getElementById("local-file-btn") as HTMLButtonElement;
const mediaStatus = document.getElementById("media-status") as HTMLElement;

const ottModal = document.getElementById("ott-modal") as HTMLElement;
const ottGrid = document.getElementById("ott-grid") as HTMLElement;
const openOttBtn = document.getElementById("open-ott-btn") as HTMLButtonElement;
const closeOttBtn = document.getElementById("close-ott-btn") as HTMLButtonElement;
const castTabBtn = document.getElementById("cast-tab-btn") as HTMLButtonElement;
const quickCastBtn = document.getElementById("quick-cast-btn") as HTMLButtonElement;
const ytOverlay = document.getElementById("yt-overlay") as HTMLElement;
const ytIframe = document.getElementById("yt-fallback-iframe") as HTMLIFrameElement;
const closeYtBtn = document.getElementById("close-yt-btn") as HTMLButtonElement;

const chatLog = document.getElementById("chat-log") as HTMLElement;
const chatForm = document.getElementById("chat-form") as HTMLFormElement;
const chatInput = document.getElementById("chat-input") as HTMLInputElement;
const playerCount = document.getElementById("player-count") as HTMLElement;

let activeProfile: AccountProfile | null = null;
  let wasmApi: WasmApi | null = null;
  let seeking = false;
  let lastRenderedChat = "";
  let lastSyncVideoJson = "";

  const minimap = new TheaterMinimap(minimapCanvas);

  function formatTime(sec: number): string {
    if (!Number.isFinite(sec) || sec <= 0) return "00:00";
    const m = Math.floor(sec / 60);
    const s = Math.floor(sec % 60);
    return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }

  const mediaBridge = new MediaBridge(
    cinemaVideo,
    ytOverlay,
    ytIframe,
    apiPrefix,
    (msg) => {
      mediaStatus.textContent = msg;
    },
    (cur, dur, paused) => {
      btnPlayPause.textContent = paused ? "Play" : "Pause";
      videoTime.textContent = `${formatTime(cur)} / ${formatTime(dur)}`;
      if (!seeking && Number.isFinite(dur) && dur > 0) {
        seekSlider.max = String(dur);
        seekSlider.value = String(cur);
      }
    },
  );

  function sendCmd(cmd: string) {
    wasmApi?.dispatch_threater_command(cmd);
  }

  function broadcastVideoState() {
    const st = mediaBridge.getState();
    if (st.url) {
      sendCmd(`sync_video:${JSON.stringify(st)}`);
    }
  }

  function focusCanvas() {
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    canvas.focus();
  }

  // Synchronous DOM Pointer Lock on direct canvas click (works across Chrome/Edge/Firefox)
  canvas.addEventListener("pointerdown", () => {
    focusCanvas();
    if (document.pointerLockElement !== canvas && joinScreen.classList.contains("hidden")) {
      Promise.resolve(canvas.requestPointerLock?.()).catch(() => {});
    }
  });

  // Drag-and-drop video file directly onto viewport
  window.addEventListener("dragover", (e) => e.preventDefault());
  window.addEventListener("drop", (e) => {
    e.preventDefault();
    const file = e.dataTransfer?.files?.[0];
    if (file) mediaBridge.loadLocalFile(file);
  });

  // Top bar actions
  btnLights.addEventListener("click", () => {
    sendCmd("toggle_lights");
    focusCanvas();
  });
  btnPacing.addEventListener("click", () => {
    sendCmd("toggle_pacing");
    focusCanvas();
  });
  selectScale.addEventListener("change", () => {
    sendCmd(`set_scale:${selectScale.value}`);
    focusCanvas();
  });
  btnFly.addEventListener("click", () => {
    sendCmd("toggle_fly");
    focusCanvas();
  });
  btnRespawn.addEventListener("click", () => {
    sendCmd("respawn");
    focusCanvas();
  });
  btnToggleDock.addEventListener("click", () => {
    cinemaDock.classList.toggle("hidden");
    btnToggleDock.classList.toggle("active", !cinemaDock.classList.contains("hidden"));
    focusCanvas();
  });
  btnExpandMap.addEventListener("click", () => {
    minimap.toggleExpand();
    focusCanvas();
  });
  minimapCanvas.addEventListener("click", () => {
    minimap.toggleExpand();
    focusCanvas();
  });

  // Keyboard shortcuts for HUD Drawer [Tab] and Minimap [M]
  window.addEventListener("keydown", (e) => {
    const tag = (document.activeElement?.tagName || "").toUpperCase();
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
    if (e.code === "Tab") {
      e.preventDefault();
      cinemaDock.classList.toggle("hidden");
      btnToggleDock.classList.toggle("active", !cinemaDock.classList.contains("hidden"));
    } else if (e.code === "KeyM") {
      minimap.toggleExpand();
    }
  });

  // Media Controls
  btnPlayPause.addEventListener("click", () => {
    mediaBridge.togglePlay();
    broadcastVideoState();
    focusCanvas();
  });
  btnSkipBack.addEventListener("click", () => {
    mediaBridge.skip(-10);
    broadcastVideoState();
    focusCanvas();
  });
  btnSkipFwd.addEventListener("click", () => {
    mediaBridge.skip(10);
    broadcastVideoState();
    focusCanvas();
  });
  btnMute.addEventListener("click", () => {
    const muted = mediaBridge.toggleMute();
    btnMute.textContent = muted ? "Unmute" : "Mute";
    focusCanvas();
  });
  selectSpeed.addEventListener("change", () => {
    mediaBridge.setSpeed(Number(selectSpeed.value));
    focusCanvas();
  });
  seekSlider.addEventListener("pointerdown", () => {
    seeking = true;
  });
  seekSlider.addEventListener("change", () => {
    seeking = false;
    mediaBridge.seekTo(Number(seekSlider.value));
    broadcastVideoState();
    focusCanvas();
  });
  volumeSlider.addEventListener("input", () => {
    mediaBridge.setVolume(Number(volumeSlider.value));
  });
  sensSlider.addEventListener("input", () => {
    sendCmd(`set_sensitivity:${sensSlider.value}`);
  });

  loadStreamBtn.addEventListener("click", () => {
    if (showcaseSelect.value) {
      void mediaBridge.loadUrl(showcaseSelect.value).then(broadcastVideoState);
    }
    focusCanvas();
  });
  playUrlBtn.addEventListener("click", () => {
    if (customUrlInput.value.trim()) {
      void mediaBridge.loadUrl(customUrlInput.value.trim()).then(broadcastVideoState);
    }
    focusCanvas();
  });
  localFileBtn.addEventListener("click", () => localFileInput.click());
  localFileInput.addEventListener("change", () => {
    const file = localFileInput.files?.[0];
    if (file) mediaBridge.loadLocalFile(file);
    focusCanvas();
  });

    // OTT Modal
    for (const p of INDIAN_OTT_PLATFORMS) {
      const a = document.createElement("a");
      a.href = p.url;
      a.target = "_blank";
      a.rel = "noopener noreferrer";
      a.className = "ott-tile";
      a.innerHTML = `<strong>${p.name}</strong><span>${p.tag}</span>`;
      ottGrid.appendChild(a);
    }
    openOttBtn.addEventListener("click", () => ottModal.classList.remove("hidden"));
    closeOttBtn.addEventListener("click", () => {
      ottModal.classList.add("hidden");
      focusCanvas();
    });
    castTabBtn.addEventListener("click", async () => {
      ottModal.classList.add("hidden");
      await mediaBridge.startTabCast();
      focusCanvas();
    });
    quickCastBtn.addEventListener("click", async () => {
      await mediaBridge.startTabCast();
      focusCanvas();
    });
    closeYtBtn.addEventListener("click", () => {
      mediaBridge.hideYoutubeOverlay();
      focusCanvas();
    });

    // Room Chat
    chatForm.addEventListener("submit", (e) => {
      e.preventDefault();
      const txt = chatInput.value.trim();
      if (txt) {
        sendCmd(`chat:${txt}`);
        chatInput.value = "";
      }
      focusCanvas();
    });

    // Live 60Hz Telemetry & Minimap Render Loop
    function startTelemetryLoop() {
      const update = () => {
        const ds = telemetryEl.dataset;
        const x = Number(ds.x || -14);
        const z = Number(ds.z || 0);
        const yaw = Number(ds.yaw || -1.57);

        fpsBadge.textContent = `${ds.fps || "--"} FPS · ${ds.ms || "--"} ms`;
        zoneBadge.textContent = ds.zone || "Red Carpet Avenue";
        btnLights.textContent = ds.lights === "dim" ? "Lights: Dim" : "Lights: On";
        btnPacing.textContent = ds.pacing === "uncapped" ? "Uncapped" : "Sync";
        btnFly.classList.toggle("active", ds.fly === "1");
        lookHint.classList.toggle("hidden", ds.locked === "1");

        if (ds.prompt) {
          contextPrompt.textContent = ds.prompt;
          contextPrompt.classList.remove("hidden");
        } else {
          contextPrompt.classList.add("hidden");
        }

        let remotes: RemotePlayerDot[] = [];
        if (ds.players) {
          try {
            remotes = JSON.parse(ds.players) as RemotePlayerDot[];
          } catch {
            remotes = [];
          }
        }
        playerCount.textContent = `${remotes.length + 1} in room`;
        minimap.draw(x, z, yaw, remotes);

        if (ds.chat && ds.chat !== lastRenderedChat) {
          lastRenderedChat = ds.chat;
          try {
            const msgs = JSON.parse(ds.chat) as { username: string; text: string }[];
            chatLog.innerHTML = msgs
              .map((m) => `<div><strong style="color:#00e5ff">${m.username}:</strong> ${m.text}</div>`)
              .join("");
            chatLog.scrollTop = chatLog.scrollHeight;
          } catch {
            // ignore
          }
        }

        if (ds.syncVideo && ds.syncVideo !== lastSyncVideoJson) {
          lastSyncVideoJson = ds.syncVideo;
          try {
            const sv = JSON.parse(ds.syncVideo) as {
              video_url?: string;
              current_time?: number;
              is_playing?: boolean;
            };
            if (sv.video_url && sv.video_url !== mediaBridge.getState().url) {
              void mediaBridge.loadUrl(sv.video_url);
            }
          } catch {
            // ignore
          }
        }

        requestAnimationFrame(update);
      };
      requestAnimationFrame(update);
    }

    // Nexus Central Auth Bootstrap & Login
    function showAuthenticated(profile: AccountProfile) {
      activeProfile = profile;
      nexusAuthBox.classList.add("hidden");
      nexusUserPill.classList.remove("hidden");
      nexusUserPill.textContent = `Nexus ID: ${profile.display_name}${profile.username ? ` (@${profile.username})` : ""}`;
      enterMultiplayerBtn.classList.remove("hidden");
    }

    async function exchangeNexusToken(token: string): Promise<AccountProfile | null> {
      const res = await fetch(apiUrl("/api/account/nexus-login"), {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        credentials: "same-origin",
        body: JSON.stringify({ token }),
      });
      if (!res.ok) return null;
      const data = (await res.json()) as AccountProfile;
      return "user_id" in data ? data : null;
    }

    async function bootstrapAuth() {
      try {
        const res = await fetch(apiUrl("/api/account/bootstrap"), { credentials: "same-origin" });
        if (res.ok) {
          showAuthenticated((await res.json()) as AccountProfile);
          return;
        }
        const storedToken = localStorage.getItem("nexus_auth_token");
        if (storedToken) {
          const profile = await exchangeNexusToken(storedToken);
          if (profile) showAuthenticated(profile);
        }
      } catch {
        authStatus.textContent = "Server offline — Solo Mode available.";
      }
    }

    nexusOtpBtn.addEventListener("click", async () => {
      const email = nexusIdentifier.value.trim();
      if (!email.includes("@")) {
        authStatus.textContent = "Enter your Nexus email address first.";
        return;
      }
      authStatus.textContent = "Sending 6-digit OTP…";
      const res = await fetch("/api/auth/otp/send", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, allow_create: true }),
      });
      if (res.ok) {
        nexusOtpCode.classList.remove("hidden");
        nexusOtpCode.focus();
        authStatus.textContent = "OTP sent. Enter code above and click Sign in.";
      } else {
        authStatus.textContent = "Failed to send OTP.";
      }
    });

    nexusSigninBtn.addEventListener("click", async () => {
      const identifier = nexusIdentifier.value.trim();
      const password = nexusPassword.value;
      const otp = nexusOtpCode.value.trim();
      if (!identifier) {
        authStatus.textContent = "Enter your Nexus email or username.";
        return;
      }
      authStatus.textContent = "Authenticating with Nexus Central Auth…";
      const useOtp = !nexusOtpCode.classList.contains("hidden") && otp.length > 0;
      const res = await fetch(useOtp ? "/api/auth/otp/verify" : "/api/auth/login", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(
          useOtp
            ? { email: identifier, code: otp, device_name: "Threater WebGPU" }
            : { identifier, password, device_name: "Threater WebGPU" },
        ),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.token) {
        authStatus.textContent = data.error || "Sign-in failed.";
        return;
      }
      localStorage.setItem("nexus_auth_token", data.token);
      const profile = await exchangeNexusToken(data.token);
      if (profile) {
        showAuthenticated(profile);
      } else {
        authStatus.textContent = "Could not create Threater session.";
      }
    });

    async function launchEngine(soloMode: boolean) {
      const roomId = roomInput.value.trim() || "imax-auditorium";
      const username = activeProfile?.display_name || "Guest";
      hudRoomName.textContent = roomId;
      wasmProgress.textContent = "Loading Rust Bevy WebGPU engine…";

      try {
        const buildTag = (import.meta as { env?: Record<string, string> }).env?.VITE_BUILD_ID || "latest";
        const bust = `?v=${encodeURIComponent(buildTag)}`;
        const mod = (await import(/* @vite-ignore */ apiUrl(`/wasm/threater_client.js${bust}`))) as WasmApi;
        await mod.default({ module_or_path: apiUrl(`/wasm/threater_client_bg.wasm${bust}`) });
        wasmApi = mod;

        joinScreen.classList.add("hidden");
        topBar.classList.remove("hidden");
        crosshairWrap.classList.remove("hidden");
        minimapCard.classList.remove("hidden");
        cinemaDock.classList.remove("hidden");

        startTelemetryLoop();
        focusCanvas();
        mod.start_threater(roomId, username, soloMode);
      } catch (err) {
        wasmProgress.textContent = `Engine launch failed: ${err instanceof Error ? err.message : String(err)}`;
      }
    }

    enterMultiplayerBtn.addEventListener("click", () => void launchEngine(false));
    enterSoloBtn.addEventListener("click", () => void launchEngine(true));

    void bootstrapAuth();
