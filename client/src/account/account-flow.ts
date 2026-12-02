import type { AccountProfile, UsernameAvailability } from "../shared/types";
import { apiUrl } from "../utils/api-url";

const $ = <T extends HTMLElement>(id: string) => {
  const element = document.getElementById(id);
  if (!element) {
    console.warn(`[DOM] Element #${id} not found in DOM.`);
    return document.createElement("div") as unknown as T;
  }
  return element as T;
};

interface AccountFlowOptions {
  onEnter: (profile: AccountProfile, roomId: string) => void;
}

export class AccountFlow {
  private readonly options: AccountFlowOptions;
  private readonly joinScreen = $("join-screen");
  private readonly joinForm = $("join-form") as HTMLFormElement;
  private readonly profileUsernameInput = $("profile-username") as HTMLInputElement;
  private readonly displayNameInput = $("display-name") as HTMLInputElement;
  private readonly roomInput = (document.getElementById("room-input") || document.getElementById("room-id") || document.createElement("input")) as HTMLInputElement;
  private readonly avatarColorInput = $("avatar-color") as HTMLInputElement;
  private readonly usernameStatus = $("username-status");
  private readonly profileSubmit = $("profile-submit") as HTMLButtonElement;
  private readonly soloSubmit = document.getElementById("solo-submit") as HTMLButtonElement | null;
  private readonly nexusAuthToggle = document.getElementById("nexus-auth-toggle") as HTMLButtonElement | null;
  private readonly nexusAuthPanel = document.getElementById("nexus-auth-panel") as HTMLDivElement | null;
  private readonly nexusIdentifier = document.getElementById("nexus-identifier") as HTMLInputElement | null;
  private readonly nexusPassword = document.getElementById("nexus-password") as HTMLInputElement | null;
  private readonly nexusOtpRow = document.getElementById("nexus-otp-row") as HTMLDivElement | null;
  private readonly nexusOtpCode = document.getElementById("nexus-otp-code") as HTMLInputElement | null;
  private readonly nexusLoginSubmit = document.getElementById("nexus-login-submit") as HTMLButtonElement | null;
  private readonly nexusOtpSend = document.getElementById("nexus-otp-send") as HTMLButtonElement | null;
  private readonly nexusAuthStatus = document.getElementById("nexus-auth-status") as HTMLParagraphElement | null;
  private readonly joinError = $("join-error");
  private profileUsernameAvailable = false;
  private usernameCheckTimer = 0;
  private usernameCheckRequest = 0;

  constructor(options: AccountFlowOptions) {
    this.options = options;
    const params = new URLSearchParams(location.search);
    this.roomInput.value = params.get("room")?.slice(0, 64) || "imax-auditorium";
    this.joinForm.addEventListener("submit", (event) => {
      event.preventDefault();
      void this.saveProfileAndEnter();
    });
    this.profileUsernameInput.addEventListener("input", () => this.onUsernameInput());

    this.soloSubmit?.addEventListener("click", () => {
      this.joinScreen.classList.add("hidden");
      const guestProfile: AccountProfile = {
        user_id: "guest-user",
        username: this.profileUsernameInput.value.trim() || "guest",
        display_name: this.displayNameInput.value.trim() || "IMAX Guest",
        avatar_color: this.avatarColorInput.value || "#00a2ff",
        profile_complete: true,
        is_development_session: true,
      };
      this.options.onEnter(guestProfile, this.roomInput.value.trim() || "imax-auditorium");
    });

    this.nexusAuthToggle?.addEventListener("click", () => {
      this.nexusAuthPanel?.classList.toggle("hidden");
      if (!this.nexusAuthPanel?.classList.contains("hidden")) {
        this.nexusIdentifier?.focus();
      }
    });

    this.nexusOtpSend?.addEventListener("click", () => {
      void this.sendNexusOtp();
    });

    this.nexusLoginSubmit?.addEventListener("click", () => {
      void this.submitNexusLogin();
    });
  }

  private async exchangeNexusToken(token: string): Promise<AccountProfile | null> {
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

  private applyAuthenticatedProfile(profile: AccountProfile) {
    if (profile.profile_complete) {
      this.joinScreen.classList.add("hidden");
      this.options.onEnter(profile, this.roomInput.value.trim() || "imax-auditorium");
      return;
    }
    this.nexusAuthPanel?.classList.add("hidden");
    this.profileUsernameInput.value = "";
    this.displayNameInput.value = profile.display_name === "Guest" ? "" : profile.display_name;
    this.avatarColorInput.value = profile.avatar_color;
    this.usernameStatus.textContent = "Choose a unique username for this room community.";
    this.profileUsernameInput.focus();
  }

  private async sendNexusOtp() {
    const email = this.nexusIdentifier?.value.trim() || "";
    if (!email || !email.includes("@")) {
      if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Enter your Nexus email address first.";
      return;
    }
    if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Sending 6-digit OTP...";
    try {
      const res = await fetch("/api/auth/otp/send", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, allow_create: true }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = data.error || "Could not send OTP.";
        return;
      }
      this.nexusOtpRow?.classList.remove("hidden");
      this.nexusOtpCode?.focus();
      if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "OTP sent to your email. Enter the 6-digit code above.";
    } catch {
      if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Network error contacting Nexus Central Auth.";
    }
  }

  private async submitNexusLogin() {
    const identifier = this.nexusIdentifier?.value.trim() || "";
    const password = this.nexusPassword?.value || "";
    const otpCode = this.nexusOtpCode?.value.trim() || "";
    if (!identifier) {
      if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Enter your Nexus email or username.";
      return;
    }
    if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Signing in with Nexus...";
    try {
      const useOtp = !this.nexusOtpRow?.classList.contains("hidden") && otpCode.length > 0;
      const endpoint = useOtp ? "/api/auth/otp/verify" : "/api/auth/login";
      const body = useOtp
        ? { email: identifier, code: otpCode, device_name: "Threater Cinema" }
        : { identifier, password, device_name: "Threater Cinema" };
      const res = await fetch(endpoint, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.token) {
        if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = data.error || "Nexus sign-in failed.";
        return;
      }
      localStorage.setItem("nexus_auth_token", data.token);
      if (data.user) localStorage.setItem("nexus_auth_user", JSON.stringify(data.user));
      const profile = await this.exchangeNexusToken(data.token);
      if (!profile) {
        if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Signed into Nexus, but cinema session setup failed.";
        return;
      }
      this.applyAuthenticatedProfile(profile);
    } catch {
      if (this.nexusAuthStatus) this.nexusAuthStatus.textContent = "Network error during Nexus sign-in.";
    }
  }

  async initialize() {
    this.profileSubmit.disabled = true;
    try {
      const response = await fetch(apiUrl("/api/account/bootstrap"), { credentials: "same-origin" });
      if (response.status === 401) {
        const storedNexusToken = localStorage.getItem("nexus_auth_token");
        if (storedNexusToken) {
          const nexusProfile = await this.exchangeNexusToken(storedNexusToken);
          if (nexusProfile) {
            this.applyAuthenticatedProfile(nexusProfile);
            this.initGoogleAuth(nexusProfile.google_client_id);
            return;
          }
        }
      }
      const result = (await response.json()) as AccountProfile | { error?: string };
      if (!response.ok || !("profile_complete" in result)) {
        throw new Error("error" in result && result.error ? result.error : "Could not load your profile.");
      }
      this.applyAuthenticatedProfile(result);
      this.initGoogleAuth(result.google_client_id);
    } catch (error) {
      this.joinError.textContent = error instanceof Error
        ? `${error.message} Click 'Enter IMAX (Solo Mode)' to explore and watch videos immediately.`
        : "Multiplayer server offline. Click 'Enter IMAX (Solo Mode)' below.";
      this.usernameStatus.textContent = "Multiplayer service offline.";
      this.usernameStatus.className = "field-status unavailable";
      this.initGoogleAuth(null);
    }
  }

  private initGoogleAuth(googleClientId: string | null | undefined) {
    if (!googleClientId) return;
    const container = document.getElementById("google-login-btn-container");
    if (!container) return;

    const render = () => {
      // @ts-ignore
      if (typeof window.google !== "undefined" && window.google.accounts?.id) {
        // @ts-ignore
        window.google.accounts.id.initialize({
          client_id: googleClientId,
          callback: async (response: { credential?: string }) => {
            if (!response.credential) return;
            try {
              const res = await fetch(apiUrl("/api/account/google-login"), {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ credential: response.credential }),
              });
              const data = await res.json();
              if (res.ok && data.user_id) {
                this.joinScreen.classList.add("hidden");
                this.options.onEnter(data, this.roomInput.value.trim() || "imax-auditorium");
              } else {
                this.joinError.textContent = data.error || "Google login failed";
              }
            } catch {
              this.joinError.textContent = "Network error during Google sign-in";
            }
          },
        });
        // @ts-ignore
        window.google.accounts.id.renderButton(container, {
          theme: "filled_blue",
          size: "large",
          shape: "pill",
          text: "continue_with",
        });
      } else {
        setTimeout(render, 300);
      }
    };
    render();
  }

  private onUsernameInput() {
    window.clearTimeout(this.usernameCheckTimer);
    this.usernameCheckRequest += 1;
    this.profileUsernameAvailable = false;
    this.profileSubmit.disabled = true;
    this.usernameStatus.textContent = "Type a username to check availability.";
    this.usernameStatus.className = "field-status";
    this.usernameCheckTimer = window.setTimeout(() => {
      void this.checkUsernameAvailability();
    }, 350);
  }

  private async checkUsernameAvailability(): Promise<boolean> {
    const username = this.profileUsernameInput.value.trim();
    const requestId = ++this.usernameCheckRequest;
    this.profileUsernameAvailable = false;
    this.profileSubmit.disabled = true;
    if (!/^[A-Za-z0-9_]{3,20}$/.test(username)) {
      this.usernameStatus.textContent = "Use 3–20 letters, numbers, or underscores.";
      this.usernameStatus.className = "field-status unavailable";
      return false;
    }
    this.usernameStatus.textContent = "Checking availability…";
    this.usernameStatus.className = "field-status checking";
    try {
      const response = await fetch(apiUrl(`/api/account/username-availability?username=${encodeURIComponent(username)}`));
      const result = (await response.json()) as UsernameAvailability;
      if (!response.ok) throw new Error("Username availability could not be checked.");
      if (requestId !== this.usernameCheckRequest) return false;
      this.profileUsernameAvailable = result.valid && result.available;
      this.usernameStatus.textContent = result.message ?? (result.available ? "Username is available." : "Username is not available.");
      this.usernameStatus.className = `field-status ${this.profileUsernameAvailable ? "available" : "unavailable"}`;
      this.profileSubmit.disabled = !this.profileUsernameAvailable;
      return this.profileUsernameAvailable;
    } catch (error) {
      if (requestId !== this.usernameCheckRequest) return false;
      this.usernameStatus.textContent = error instanceof Error ? error.message : "Username availability could not be checked.";
      this.usernameStatus.className = "field-status unavailable";
      this.profileSubmit.disabled = true;
      return false;
    }
  }

  private async saveProfileAndEnter() {
    const roomId = this.roomInput.value.trim().slice(0, 64);
    const displayName = this.displayNameInput.value.trim().slice(0, 32);
    if (!roomId || !displayName) {
      this.joinError.textContent = "Enter a display name and room name.";
      return;
    }
    this.joinError.textContent = "";
    this.profileSubmit.disabled = true;
    if (!(await this.checkUsernameAvailability())) {
      this.joinError.textContent = "Choose an available username before continuing.";
      return;
    }
    this.profileSubmit.disabled = true;
    try {
      const response = await fetch(apiUrl("/api/account/profile"), {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          username: this.profileUsernameInput.value.trim(),
          display_name: displayName,
          avatar_color: this.avatarColorInput.value,
        }),
      });
      const profile = (await response.json()) as AccountProfile | { error?: string };
      if (!response.ok) {
        throw new Error("error" in profile ? profile.error ?? "Could not save your profile." : "Could not save your profile.");
      }
      if (!("profile_complete" in profile) || !profile.profile_complete) {
        throw new Error("The server did not confirm the profile update.");
      }
      this.joinScreen.classList.add("hidden");
      this.options.onEnter(profile, roomId);
    } catch (error) {
      this.joinError.textContent = error instanceof Error ? error.message : "Could not save your profile.";
      this.profileSubmit.disabled = !this.profileUsernameAvailable;
    }
  }
}
