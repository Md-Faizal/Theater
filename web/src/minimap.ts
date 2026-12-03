export interface RemotePlayerDot {
  username: string;
  x: number;
  z: number;
  color: string;
}

const WORLD_MIN_X = -37;
const WORLD_MAX_X = 29;
const WORLD_MIN_Z = -16.5;
const WORLD_MAX_Z = 16.5;

export class TheaterMinimap {
  private readonly ctx: CanvasRenderingContext2D | null;
  private expanded = false;

  constructor(private readonly canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext("2d");
  }

  toggleExpand(): boolean {
    this.expanded = !this.expanded;
    return this.expanded;
  }

  private toPx(wx: number, wz: number, w: number, h: number): [number, number] {
    const nx = (wx - WORLD_MIN_X) / (WORLD_MAX_X - WORLD_MIN_X);
    const nz = (wz - WORLD_MIN_Z) / (WORLD_MAX_Z - WORLD_MIN_Z);
    return [nx * w, nz * h];
  }

  private rect(
    ctx: CanvasRenderingContext2D,
    x0: number,
    z0: number,
    x1: number,
    z1: number,
    w: number,
    h: number,
    fill: string,
    stroke?: string,
  ) {
    const [px0, py0] = this.toPx(x0, z0, w, h);
    const [px1, py1] = this.toPx(x1, z1, w, h);
    ctx.fillStyle = fill;
    ctx.fillRect(px0, py0, px1 - px0, py1 - py0);
    if (stroke) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = 1;
      ctx.strokeRect(px0, py0, px1 - px0, py1 - py0);
    }
  }

  draw(px: number, pz: number, yaw: number, remotes: RemotePlayerDot[]) {
    const ctx = this.ctx;
    if (!ctx) return;

    const targetW = this.expanded ? 380 : 230;
    const targetH = this.expanded ? 190 : 115;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    if (this.canvas.width !== targetW * dpr || this.canvas.height !== targetH * dpr) {
      this.canvas.width = targetW * dpr;
      this.canvas.height = targetH * dpr;
      this.canvas.style.width = `${targetW}px`;
      this.canvas.style.height = `${targetH}px`;
    }

    ctx.save();
    ctx.scale(dpr, dpr);
    const w = targetW;
    const h = targetH;

    // Background
    ctx.fillStyle = "#080c15";
    ctx.fillRect(0, 0, w, h);

    // 1. Grand Lobby & Red Carpet
    this.rect(ctx, -36, -15, -14, 15, w, h, "#131b2b", "#29354d");
    this.rect(ctx, -34.5, -1.7, -17.5, 1.7, w, h, "rgba(185,28,45,0.55)");
    this.rect(ctx, -19.8, -12, -16.5, 12, w, h, "rgba(185,28,45,0.45)");
    // Box Office, VIP Lounge, Concessions
    this.rect(ctx, -34.3, -11.2, -30.1, -9.8, w, h, "#3a2c1e", "#c99b42");
    this.rect(ctx, -27.1, -13.3, -21.9, -11.9, w, h, "#5b1525");
    this.rect(ctx, -30.0, 11.1, -23.0, 12.5, w, h, "#3a2c1e", "#c99b42");

    // 2. Auditorium Shell
    this.rect(ctx, -14, -15, 27.6, 15, w, h, "#0d121d", "#29354d");

    // Ground Orchestra Walkways (outer lanes) & Front Orchestra Floor
    this.rect(ctx, -13.6, -14.8, 9.0, -12.1, w, h, "#182438");
    this.rect(ctx, -13.6, 12.1, 9.0, 14.8, w, h, "#182438");
    this.rect(ctx, 8.8, -14.8, 24.5, 14.8, w, h, "#141d2e");

    // Sloped Vomitory Ramps (North & South)
    this.rect(ctx, -11.0, -12.0, -0.5, -9.7, w, h, "rgba(245,158,11,0.22)", "#d97706");
    this.rect(ctx, -11.0, 9.7, -0.5, 12.0, w, h, "rgba(245,158,11,0.22)", "#d97706");

    // 7 Stadium Tiers & Mid Cross-Aisle
    for (let t = 0; t < 7; t++) {
      const tx = 7.6 - t * 2.4;
      const fill = t === 3 ? "rgba(185,28,45,0.4)" : "rgba(71,85,105,0.32)";
      this.rect(ctx, tx - 1.15, -9.4, tx + 1.15, 9.4, w, h, fill, "rgba(148,163,184,0.18)");
    }

    // Two Stepped Auditorium Aisles
    this.rect(ctx, -8.4, -5.5, 8.8, -3.5, w, h, "rgba(185,28,45,0.5)");
    this.rect(ctx, -8.4, 3.5, 8.8, 5.5, w, h, "rgba(185,28,45,0.5)");

    // Double Entry Doors (Cyan markers) & Side Exit Doors (Green markers)
    this.rect(ctx, -14.3, -12.7, -13.7, -9.3, w, h, "#00e5ff");
    this.rect(ctx, -14.3, 9.3, -13.7, 12.7, w, h, "#00e5ff");
    this.rect(ctx, 16.5, -15.3, 18.5, -14.7, w, h, "#22c55e");
    this.rect(ctx, 16.5, 14.7, 18.5, 15.3, w, h, "#22c55e");

    // Curved IMAX Screen (East wall)
    const [sx, syTop] = this.toPx(25.4, -12.0, w, h);
    const [, syBot] = this.toPx(25.4, 12.0, w, h);
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(sx, syTop);
    ctx.quadraticCurveTo(sx + 5, (syTop + syBot) * 0.5, sx, syBot);
    ctx.stroke();

    // Labels when expanded
    if (this.expanded) {
      ctx.fillStyle = "rgba(226,232,240,0.72)";
      ctx.font = "600 9px Inter, sans-serif";
      const [lx, ly] = this.toPx(-28, -1, w, h);
      ctx.fillText("LOBBY", lx, ly);
      const [rx, ry] = this.toPx(-8, -11, w, h);
      ctx.fillText("RAMP", rx, ry + 3);
      const [ox, oy] = this.toPx(15, 0, w, h);
      ctx.fillText("ORCHESTRA", ox, oy);
    }

    // Remote Players
    for (const rp of remotes) {
      const [rx, ry] = this.toPx(rp.x, rp.z, w, h);
      ctx.fillStyle = rp.color || "#38bdf8";
      ctx.beginPath();
      ctx.arc(rx, ry, 3.2, 0, Math.PI * 2);
      ctx.fill();
      if (this.expanded) {
        ctx.fillStyle = "#e2e8f0";
        ctx.font = "600 9px Inter, sans-serif";
        ctx.fillText(rp.username, rx + 5, ry + 3);
      }
    }

    // Local Player FOV Cone & Position
    const [mx, my] = this.toPx(px, pz, w, h);
    // In Bevy: forward = (-sin(yaw), -cos(yaw)) in (X, Z)
    const dirX = -Math.sin(yaw);
    const dirZ = -Math.cos(yaw);
    const angle = Math.atan2(dirZ, dirX);

    ctx.fillStyle = "rgba(137, 255, 0, 0.25)";
    ctx.beginPath();
    ctx.moveTo(mx, my);
    ctx.arc(mx, my, 18, angle - 0.52, angle + 0.52);
    ctx.closePath();
    ctx.fill();

    ctx.fillStyle = "#89ff00";
    ctx.beginPath();
    ctx.arc(mx, my, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = "#05080f";
    ctx.lineWidth = 1.2;
    ctx.stroke();

    ctx.restore();
  }
}
