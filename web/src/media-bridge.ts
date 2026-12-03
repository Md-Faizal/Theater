import Hls from "hls.js";

export interface OttPlatform {
  name: string;
  url: string;
  tag: string;
}

export const INDIAN_OTT_PLATFORMS: OttPlatform[] = [
  { name: "JioHotstar", url: "https://www.hotstar.com/in", tag: "Sports & Cinema" },
  { name: "Prime Video", url: "https://www.primevideo.com", tag: "4K HDR" },
  { name: "Netflix", url: "https://www.netflix.com/browse", tag: "Originals" },
  { name: "SonyLIV", url: "https://www.sonyliv.com", tag: "Live & Shows" },
  { name: "ZEE5", url: "https://www.zee5.com", tag: "Movies" },
  { name: "YouTube", url: "https://www.youtube.com", tag: "4K Trailers" },
];

function extractYoutubeId(url: string): string | null {
  try {
    const parsed = new URL(url.includes("://") ? url : `https://${url}`);
    const host = parsed.hostname.toLowerCase();
    if (host.includes("youtu.be")) {
      return parsed.pathname.replace(/^\/+/, "").split("/")[0] || null;
    }
    if (parsed.searchParams.get("v")) {
      return parsed.searchParams.get("v");
    }
    const parts = parsed.pathname.split("/").filter(Boolean);
    if (parts[0] === "shorts" || parts[0] === "embed" || parts[0] === "live") {
      return parts[1] || null;
    }
  } catch {
    return null;
  }
  return null;
}

export class MediaBridge {
  private readonly video: HTMLVideoElement;
  private hls: Hls | null = null;
  private castStream: MediaStream | null = null;
  private frameCounter = 0;
  private currentUrl = "";

  constructor(
    video: HTMLVideoElement,
    private readonly ytOverlay: HTMLElement | null,
    private readonly ytIframe: HTMLIFrameElement | null,
    private readonly apiPrefix: string,
    private readonly onStatus: (msg: string) => void,
    private readonly onTimeUpdate: (cur: number, dur: number, paused: boolean) => void,
  ) {
    this.video = video;
    this.bindFrameCallbacks();
  }

  private bumpFrameSeq() {
    this.frameCounter += 1;
    this.video.dataset.frameSeq = String(this.frameCounter);
  }

  private bindFrameCallbacks() {
    const vid = this.video as HTMLVideoElement & {
      requestVideoFrameCallback?: (cb: () => void) => number;
    };

    if (typeof vid.requestVideoFrameCallback === "function") {
      const onFrame = () => {
        if (this.video.readyState >= 2) {
          this.bumpFrameSeq();
        }
        vid.requestVideoFrameCallback!(onFrame);
      };
      vid.requestVideoFrameCallback(onFrame);
    }

    // Continuous rAF backup for MediaStream / WebRTC Tab Cast where RVFC may throttle
    const tick = () => {
      if (this.video.readyState >= 2 && (!this.video.paused || this.castStream !== null)) {
        this.bumpFrameSeq();
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);

    this.video.addEventListener("loadeddata", () => this.bumpFrameSeq());
    this.video.addEventListener("playing", () => this.bumpFrameSeq());
    this.video.addEventListener("seeked", () => this.bumpFrameSeq());
    this.video.addEventListener("timeupdate", () => {
      this.onTimeUpdate(this.video.currentTime || 0, this.video.duration || 0, this.video.paused);
    });
    this.video.addEventListener("play", () => {
      this.bumpFrameSeq();
      this.onTimeUpdate(this.video.currentTime || 0, this.video.duration || 0, false);
    });
    this.video.addEventListener("pause", () => {
      this.onTimeUpdate(this.video.currentTime || 0, this.video.duration || 0, true);
    });
    this.video.addEventListener("error", () => {
      this.onStatus("Video decode error (check CORS or try Tab Cast)");
    });
  }

  hideYoutubeOverlay() {
    if (this.ytOverlay) this.ytOverlay.classList.add("hidden");
    if (this.ytIframe) this.ytIframe.src = "about:blank";
  }

  private showYoutubeOverlay(videoId: string) {
    if (!this.ytOverlay || !this.ytIframe) return;
    const origin = encodeURIComponent(window.location.origin);
    this.ytIframe.src = `https://www.youtube.com/embed/${videoId}?autoplay=1&rel=0&origin=${origin}`;
    this.ytOverlay.classList.remove("hidden");
    this.onStatus("YouTube Embed Theater Mode active (or use Tab Cast for curved screen)");
  }

  async loadUrl(rawUrl: string) {
    let url = rawUrl.trim();
    if (!url) return;

    this.hideYoutubeOverlay();
    this.stopCast();
    if (this.hls) {
      this.hls.destroy();
      this.hls = null;
    }

    if (/youtube\.com|youtu\.be/i.test(url)) {
      this.onStatus("Extracting curved IMAX stream via backend yt-dlp…");
      try {
        const res = await fetch(`${this.apiPrefix}/api/media/resolve?url=${encodeURIComponent(url)}`);
        const data = await res.json().catch(() => ({}));
        if (res.ok && data.proxy_url) {
          // Use same-origin /fun/api/media/proxy so CORS & Range headers work on curved WebGPU screen!
          url = `${this.apiPrefix}${data.proxy_url}`;
          this.onStatus(`Curved IMAX YouTube: ${data.title || "Stream"}`);
        } else {
          const ytId = extractYoutubeId(url);
          if (ytId) {
            this.showYoutubeOverlay(ytId);
            return;
          }
          this.onStatus(data.error || "YouTube extraction failed — try Tab Cast");
          return;
        }
      } catch {
        const ytId = extractYoutubeId(url);
        if (ytId) {
          this.showYoutubeOverlay(ytId);
          return;
        }
        this.onStatus("YouTube resolver unavailable — try Tab Cast");
        return;
      }
    }

    this.currentUrl = rawUrl.trim();
    this.video.pause();
    this.video.srcObject = null;

    if (url.startsWith("blob:") || url.startsWith("/") || url.startsWith(window.location.origin)) {
      this.video.removeAttribute("crossorigin");
    } else {
      this.video.crossOrigin = "anonymous";
    }

    if (url.includes(".m3u8") && Hls.isSupported()) {
      this.hls = new Hls({ enableWorker: true });
      this.hls.loadSource(url);
      this.hls.attachMedia(this.video);
      this.hls.on(Hls.Events.MANIFEST_PARSED, () => {
        void this.playSafe();
      });
      this.hls.on(Hls.Events.ERROR, (_ev, data) => {
        if (data.fatal) {
          this.onStatus(`HLS error (${data.details}) — try another stream or Tab Cast`);
        }
      });
    } else {
      this.video.src = url;
      await this.playSafe();
    }
    this.onStatus(`Playing on curved IMAX screen`);
  }

  private async playSafe() {
    try {
      await this.video.play();
    } catch {
      this.video.muted = true;
      await this.video.play().catch(() => {});
      this.onStatus("Playing muted (click Unmute for audio)");
    }
  }

  loadLocalFile(file: File) {
    const objectUrl = URL.createObjectURL(file);
    void this.loadUrl(objectUrl);
    this.onStatus(`Local file: ${file.name}`);
  }

  async startTabCast(): Promise<boolean> {
    if (!navigator.mediaDevices?.getDisplayMedia) {
      this.onStatus("Screen/Tab casting requires HTTPS and a desktop browser");
      return false;
    }

    try {
      this.hideYoutubeOverlay();
      this.stopCast();
      if (this.hls) {
        this.hls.destroy();
        this.hls = null;
      }

      this.onStatus("Select a browser tab and enable 'Share tab audio'…");
      this.castStream = await navigator.mediaDevices.getDisplayMedia({
        video: {
          displaySurface: "browser",
          frameRate: { ideal: 60, max: 60 },
          width: { ideal: 1920, max: 3840 },
          height: { ideal: 1080, max: 2160 },
        },
        audio: true,
      });

      this.video.pause();
      this.video.removeAttribute("src");
      this.video.removeAttribute("crossorigin");
      this.video.srcObject = this.castStream;
      this.video.muted = true; // Avoid host echo loop & allow instant autoplay
      this.video.playsInline = true;
      await this.playSafe();

      this.bumpFrameSeq();
      this.onStatus("Live OTT / Browser Tab Cast projecting onto curved IMAX screen");

      this.castStream.getVideoTracks()[0]?.addEventListener("ended", () => {
        this.stopCast();
        this.onStatus("Tab Cast ended");
      });
      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : "cancelled";
      this.onStatus(`Tab Cast ${msg}`);
      return false;
    }
  }

  stopCast() {
    if (this.castStream) {
      this.castStream.getTracks().forEach((t) => t.stop());
      this.castStream = null;
    }
    if (this.video.srcObject) {
      this.video.srcObject = null;
      this.video.pause();
    }
  }

  togglePlay(): boolean {
    if (this.video.paused) {
      void this.playSafe();
      return true;
    }
    this.video.pause();
    return false;
  }

  seekTo(seconds: number) {
    if (Number.isFinite(this.video.duration) && this.video.duration > 0) {
      this.video.currentTime = Math.max(0, Math.min(this.video.duration, seconds));
    }
  }

  skip(delta: number) {
    this.seekTo((this.video.currentTime || 0) + delta);
  }

  setVolume(val: number) {
    this.video.volume = Math.max(0, Math.min(1, val));
    if (val > 0 && this.video.muted) {
      this.video.muted = false;
    }
  }

  toggleMute(): boolean {
    this.video.muted = !this.video.muted;
    return this.video.muted;
  }

  setSpeed(rate: number) {
    this.video.playbackRate = rate;
  }

  getState() {
    return {
      url: this.currentUrl || null,
      time: this.video.currentTime || 0,
      playing: !this.video.paused,
    };
  }
}
