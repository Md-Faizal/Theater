import Hls from "hls.js";

export class MediaBridge {
  private readonly video: HTMLVideoElement;
  private readonly bufferCanvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D | null;
  private hls: Hls | null = null;
  private castStream: MediaStream | null = null;
  private pumping = false;

  constructor(
    video: HTMLVideoElement,
    bufferCanvas: HTMLCanvasElement,
    private readonly onStatus: (msg: string) => void,
  ) {
    this.video = video;
    this.bufferCanvas = bufferCanvas;
    this.ctx = bufferCanvas.getContext("2d", { willReadFrequently: true });
    this.startFramePump();
  }

  private startFramePump() {
    if (this.pumping) return;
    this.pumping = true;
    const pump = () => {
      if (this.ctx && this.video.readyState >= 2 && !this.video.paused) {
        this.ctx.drawImage(this.video, 0, 0, this.bufferCanvas.width, this.bufferCanvas.height);
        this.bufferCanvas.dataset.dirty = "1";
      }
      requestAnimationFrame(pump);
    };
    requestAnimationFrame(pump);
  }

  loadUrl(url: string) {
    this.stopCast();
    if (this.hls) {
      this.hls.destroy();
      this.hls = null;
    }

    if (url.includes(".m3u8") && Hls.isSupported()) {
      this.hls = new Hls();
      this.hls.loadSource(url);
      this.hls.attachMedia(this.video);
      this.hls.on(Hls.Events.MANIFEST_PARSED, () => {
        void this.video.play();
      });
    } else {
      this.video.src = url;
      void this.video.play();
    }
    this.onStatus(`Streaming: ${url.slice(0, 48)}`);
  }

  loadLocalFile(file: File) {
    const objectUrl = URL.createObjectURL(file);
    this.loadUrl(objectUrl);
    this.onStatus(`Playing local file: ${file.name}`);
  }

  async startTabCast() {
    try {
      this.stopCast();
      this.castStream = await navigator.mediaDevices.getDisplayMedia({
        video: { frameRate: 60 },
        audio: true,
      });
      this.video.srcObject = this.castStream;
      await this.video.play();
      this.onStatus("Live OTT / Browser Tab Cast active");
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

  toggleMute(): boolean {
    this.video.muted = !this.video.muted;
    return this.video.muted;
  }
}
