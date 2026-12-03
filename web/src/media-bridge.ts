import Hls from "hls.js";

export interface OttPlatform {
  name: string;
  url: string;
  tag: string;
}

export const INDIAN_OTT_PLATFORMS: OttPlatform[] = [
  { name: "JioHotstar", url: "https://www.hotstar.com", tag: "Sports & Cinema" },
  { name: "Prime Video", url: "https://www.primevideo.com", tag: "4K HDR" },
  { name: "Netflix", url: "https://www.netflix.com", tag: "Originals" },
  { name: "SonyLIV", url: "https://www.sonyliv.com", tag: "Live & Shows" },
  { name: "ZEE5", url: "https://www.zee5.com", tag: "Movies" },
  { name: "YouTube", url: "https://www.youtube.com", tag: "4K Trailers" },
];

export class MediaBridge {
  private readonly video: HTMLVideoElement;
  private hls: Hls | null = null;
  private castStream: MediaStream | null = null;
  private frameCounter = 0;
  private currentUrl = "";

  constructor(
    video: HTMLVideoElement,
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
    } else {
      const tick = () => {
        if (this.video.readyState >= 2 && !this.video.paused) {
          this.bumpFrameSeq();
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }

    this.video.addEventListener("loadeddata", () => this.bumpFrameSeq());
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
      this.onStatus("Video decode error (check CORS or try OTT Tab Cast)");
    });
  }

  async loadUrl(rawUrl: string) {
      let url = rawUrl.trim();
      if (!url) return;

      this.stopCast();
      if (this.hls) {
        this.hls.destroy();
        this.hls = null;
      }

      if (/youtube\.com|youtu\.be/i.test(url)) {
        this.onStatus("Resolving YouTube stream via backend…");
        try {
          const res = await fetch(`${this.apiPrefix}/api/media/resolve?url=${encodeURIComponent(url)}`);
          const data = await res.json();
          if (res.ok && data.stream_url) {
            url = data.stream_url;
          } else {
            this.onStatus(data.error || "Could not extract YouTube stream — use Tab Cast");
            return;
          }
        } catch {
          this.onStatus("YouTube resolver unavailable — use Tab Cast");
          return;
        }
      }

      this.currentUrl = url;
      if (url.startsWith("blob:")) {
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
            this.onStatus(`HLS error (${data.details}) — try another reel or Tab Cast`);
          }
        });
      } else {
        this.video.src = url;
        await this.playSafe();
      }
      this.onStatus(`Playing: ${url.slice(0, 52)}`);
    }

  private async playSafe() {
    try {
      await this.video.play();
    } catch {
      // Browser autoplay policy fallback: unmute after click or start muted
      this.video.muted = true;
      await this.video.play().catch(() => { });
      this.onStatus("Playing muted (click Unmute for audio)");
    }
  }

  loadLocalFile(file: File) {
    const objectUrl = URL.createObjectURL(file);
    void this.loadUrl(objectUrl);
    this.onStatus(`Local file: ${file.name}`);
  }

  async startTabCast() {
    try {
      this.stopCast();
      this.castStream = await navigator.mediaDevices.getDisplayMedia({
        video: { frameRate: 60 },
        audio: true,
      });
      this.video.removeAttribute("crossorigin");
      this.video.srcObject = this.castStream;
      await this.playSafe();
      this.onStatus("Live OTT / Browser Tab Cast active");
      this.castStream.getVideoTracks()[0]?.addEventListener("ended", () => {
        this.stopCast();
        this.onStatus("Tab Cast ended");
      });
    } catch {
      this.onStatus("Tab Cast cancelled");
    }
  }

  stopCast() {
    if (this.castStream) {
      this.castStream.getTracks().forEach((t) => t.stop());
      this.castStream = null;
      this.video.srcObject = null;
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
