export interface RemotePlayerDot {
  username: string;
  x: number;
  z: number;
  color: string;
}

const WORLD_MIN_X = -60.0;
const WORLD_MAX_X = 33.0;
const WORLD_MIN_Z = -29.5;
const WORLD_MAX_Z = 29.5;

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

    const targetW = this.expanded ? 400 : 240;
    const targetH = this.expanded ? 260 : 156;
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

    ctx.fillStyle = "#080b13";
    ctx.fillRect(0, 0, w, h);

    // 1. Grand 2-Story Cine-Mall Atrium (-58..+2.2, Z: -28..+28)
    this.rect(ctx, -58.0, -28.0, 2.2, 28.0, w, h, "#121825", "#2c3750");

    // Level 2 Mezzanine Galleries & Overlook Sky-Bridges
    this.rect(ctx, -56.0, 16.5, 0.2, 28.0, w, h, "#182032", "rgba(255,255,255,0.12)");
    this.rect(ctx, -56.0, -28.0, 0.2, -16.5, w, h, "#182032", "rgba(255,255,255,0.12)");
    this.rect(ctx, -52.3, -16.5, -47.7, 16.5, w, h, "#1b2438");
    this.rect(ctx, -9.3, -16.5, -4.7, 16.5, w, h, "#1b2438");

    // Twin Escalators
    this.rect(ctx, -39.0, 13.1, -24.0, 15.3, w, h, "rgba(245,158,11,0.28)", "#f59e0b");
    this.rect(ctx, -39.0, -15.3, -24.0, -13.1, w, h, "rgba(245,158,11,0.28)", "#f59e0b");

    // Central Atrium Fountain (-32, 0)
    const [fx, fy] = this.toPx(-32.0, 0.0, w, h);
    ctx.fillStyle = "rgba(0, 180, 216, 0.28)";
    ctx.strokeStyle = "#00b4d8";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.arc(fx, fy, this.expanded ? 16 : 10, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Concessions, Arcade, VIP Lounge
    this.rect(ctx, -42.5, 20.7, -33.5, 22.3, w, h, "#3a2a19", "#d4af37");
    this.rect(ctx, -42.5, -26.3, -34.0, -25.0, w, h, "#34142d", "#ff007f");
    this.rect(ctx, -18.6, -23.3, -13.4, -21.7, w, h, "#4d1222");

    // Grand Red Carpet Avenue -> Center Double Doors
    this.rect(ctx, -26.0, -2.1, 2.2, 2.1, w, h, "rgba(170, 18, 40, 0.65)", "#d4af37");

    // 2. Screen 1 IMAX Auditorium Shell (+2.2 .. +31.2, Z: -13.5 .. +13.5)
    this.rect(ctx, 2.2, -13.5, 31.2, 13.5, w, h, "#0b0f19", "#2c3750");
    this.rect(ctx, 2.2, -13.2, 4.2, 13.2, w, h, "#151d30");
    this.rect(ctx, 19.3, -13.2, 29.8, 13.2, w, h, "#151d30");

    // 10 Concentric Curved Stadium Tiers
    const focalX = 46.0;
    for (let r = 0; r < 10; r++) {
      const rowX = 18.0 - (r / 9) * (18.0 - 4.6);
      const radius = focalX - rowX;
      ctx.strokeStyle = r === 9 ? "rgba(0, 180, 255, 0.45)" : "rgba(100, 130, 180, 0.35)";
      ctx.lineWidth = this.expanded ? 3.5 : 2;
      for (const side of [-1, 1]) {
        const minA = Math.asin((0.95 * side) / radius);
        const maxA = Math.asin((13.0 * side) / radius);
        const sA = Math.min(minA, maxA);
        const eA = Math.max(minA, maxA);
        ctx.beginPath();
        for (let i = 0; i <= 10; i++) {
          const a = sA + (i / 10) * (eA - sA);
          const wx = focalX - radius * Math.cos(a);
          const wz = radius * Math.sin(a);
          const [px0, py0] = this.toPx(wx, wz, w, h);
          if (i === 0) ctx.moveTo(px0, py0);
          else ctx.lineTo(px0, py0);
        }
        ctx.stroke();
      }
    }

    // Center Aisle & Doors
    this.rect(ctx, 4.2, -0.9, 19.3, 0.9, w, h, "rgba(0, 162, 255, 0.25)");
    this.rect(ctx, 1.9, -1.6, 2.5, 1.6, w, h, "#00e5ff");
    this.rect(ctx, 23.6, -13.7, 25.4, -13.3, w, h, "#22c55e");
    this.rect(ctx, 23.6, 13.3, 25.4, 13.7, w, h, "#22c55e");

    // Real Curved IMAX Screen (R = 24.5m)
    const screenR = 24.5;
    const screenCx = 5.7;
    const halfA = Math.asin(12.0 / screenR);
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 3.2;
    ctx.beginPath();
    for (let i = 0; i <= 16; i++) {
      const th = -halfA + (i / 16) * (2 * halfA);
      const wx = screenCx + screenR * Math.cos(th);
      const wz = screenR * Math.sin(th);
      const [sx, sy] = this.toPx(wx, wz, w, h);
      if (i === 0) ctx.moveTo(sx, sy);
      else ctx.lineTo(sx, sy);
    }
    ctx.stroke();

    if (this.expanded) {
      ctx.fillStyle = "rgba(226,232,240,0.75)";
      ctx.font = "600 9px Inter, sans-serif";
      const [lx, ly] = this.toPx(-36.5, -7.5, w, h);
      ctx.fillText("FOUNTAIN", lx, ly);
      const [cx, cy] = this.toPx(-42.0, 24.5, w, h);
      ctx.fillText("POPCORN & CO", cx, cy);
      const [ax, ay] = this.toPx(-42.0, -23.0, w, h);
      ctx.fillText("PIXEL ARCADE", ax, ay);
      const [ix, iy] = this.toPx(8.0, -11.5, w, h);
      ctx.fillText("IMAX STADIUM (280 SEATS)", ix, iy);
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

    // Local Player FOV Cone & Dot
    const [mx, my] = this.toPx(px, pz, w, h);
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
