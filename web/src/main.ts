import { MediaBridge } from "./media-bridge";

interface AccountProfile {
  user_id: string;
  username?: string | null;
  display_name: string;
  profile_complete: boolean;
}

const apiUrl = (path: string) => {
  const prefix = window.location.pathname.startsWith("/fun") ? "/fun" : "";
  return `${prefix}${path.startsWith("/") ? path : `/${path}`}`;
};

const joinScreen = document.getElementById("join-screen") as HTMLElement;
const cinemaHud = document.getElementById("cinema-hud") as HTMLElement;
const roomInput = document.getElementById("room-input") as HTMLInputElement;
const hudRoomName = document.getElementById("hud-room-name") as HTMLElement;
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
const bufferCanvas = document.getElementById("cinema-video-buffer") as HTMLCanvasElement;
const mediaStatus = document.getElementById("media-status") as HTMLElement;
const showcaseSelect = document.getElementById("showcase-select") as HTMLSelectElement;
const loadStreamBtn = document.getElementById("load-stream-btn") as HTMLButtonElement;
const customUrlInput = document.getElementById("custom-url-input") as HTMLInputElement;
const playUrlBtn = document.getElementById("play-url-btn") as HTMLButtonElement;
const localFileInput = document.getElementById("local-file-input") as HTMLInputElement;
const localFileBtn = document.getElementById("local-file-btn") as HTMLButtonElement;
const castTabBtn = document.getElementById("cast-tab-btn") as HTMLButtonElement;
const muteBtn = document.getElementById("mute-btn") as HTMLButtonElement;

let activeProfile: AccountProfile | null = null;
const mediaBridge = new MediaBridge(cinemaVideo, bufferCanvas, (msg) => {
  mediaStatus.textContent = msg;
});

loadStreamBtn.addEventListener("click", () => {
  if (showcaseSelect.value) mediaBridge.loadUrl(showcaseSelect.value);
});
playUrlBtn.addEventListener("click", () => {
  if (customUrlInput.value.trim()) mediaBridge.loadUrl(customUrlInput.value.trim());
});
localFileBtn.addEventListener("click", () => localFileInput.click());
localFileInput.addEventListener("change", () => {
  const file = localFileInput.files?.[0];
  if (file) mediaBridge.loadLocalFile(file);
});
castTabBtn.addEventListener("click", () => void mediaBridge.startTabCast());
muteBtn.addEventListener("click", () => {
  const muted = mediaBridge.toggleMute();
  muteBtn.textContent = muted ? "Unmute" : "Mute";
});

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
      const profile = (await res.json()) as AccountProfile;
      showAuthenticated(profile);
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
    nexusOtpCode.classList.remove("hidden-media");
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
  const useOtp = !nexusOtpCode.classList.contains("hidden-media") && otp.length > 0;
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
  wasmProgress.textContent = "Initializing Rust Bevy WebGPU WASM engine…";

  try {
    const wasmModuleUrl = apiUrl("/wasm/threater_client.js");
    const mod = await import(/* @vite-ignore */ wasmModuleUrl);
    await mod.default();
    joinScreen.classList.add("hidden");
    cinemaHud.classList.remove("hidden");
    mod.start_threater(roomId, username, soloMode);
  } catch (err) {
    wasmProgress.textContent = `Engine launch failed: ${err instanceof Error ? err.message : String(err)}`;
  }
}

enterMultiplayerBtn.addEventListener("click", () => void launchEngine(false));
enterSoloBtn.addEventListener("click", () => void launchEngine(true));

void bootstrapAuth();
