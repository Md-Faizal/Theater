export interface RemotePlayerDot {
  username: string;
  x: number;
  z: number;
  color: string;
}

const WORLD_MIN_X = -35.5;
const WORLD_MAX_X = 29.5;
const WORLD_MIN_Z = -19.0;
const WORLD_MAX_Z = 19.0;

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

    const targetW = this.expanded ? 390 : 240;
    const targetH = this.expanded ? 228 : 140;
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
    ctx.fillStyle = "#080b13";
    ctx.fillRect(0, 0, w, h);

    // 1. Grand Cine-Mall Atrium (-34 .. +2.2, Z: -18 .. +18)
    this.rect(ctx, -34.0, -18.0, 2.2, 18.0, w, h, "#131926", "#2c3750");

    // Atrium Fountain
    const [fx, fy] = this.toPx(-24.0, 0.0, w, h);
    ctx.fillStyle = "rgba(0, 180, 216, 0.25)";
    ctx.strokeStyle = "#00b4d8";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.arc(fx, fy, this.expanded ? 14 : 9, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Concessions (North +Z), Pixel Arcade & VIP Lounge (South -Z)
    this.rect(ctx, -20.0, 12.8, -12.0, 15.0, w, h, "#3a2a19", "#d4af37");
    this.rect(ctx, -20.8, -17.0, -14.2, -15.4, w, h, "#34142d", "#ff007f");
    this.rect(ctx, -11.5, -16.0, -6.5, -12.4, w, h, "#4d1222");

    // Grand Red Carpet Avenue -> IMAX Center Double Doors
    this.rect(ctx, -18.5, -1.9, 2.2, 1.9, w, h, "rgba(170, 18, 40, 0.65)", "#d4af37");

    // 2. Screen 1 IMAX Auditorium Shell (+2.2 .. +28.2, Z: -13.5 .. +13.5)
    this.rect(ctx, 2.2, -13.5, 28.2, 13.5, w, h, "#0b0f19", "#2c3750");

    // Rear Arrival Concourse (X: 2.2 .. 4.75) & Front Orchestra (X: 22.7 .. 27.7)
    this.rect(ctx, 2.2, -13.2, 4.75, 13.2, w, h, "#151d30");
    this.rect(ctx, 22.7, -13.2, 27.7, 13.2, w, h, "#151d30");

    // 10 Concentric Curved Stadium Tiers (sampled along circular arcs)
    const focalX = 48.0;
    for (let r = 0; r < 10; r++) {
      const rowX = 21.4 - (r / 9) * (21.4 - 5.2);
      const radius = focalX - rowX;
      ctx.strokeStyle = r === 9 ? "rgba(0, 180, 255, 0.45)" : "rgba(100, 130, 180, 0.35)";
      ctx.lineWidth = this.expanded ? 4 : 2.5;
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

    // Grand Center Aisle Staircase
    this.rect(ctx, 4.75, -0.9, 22.7, 0.9, w, h, "rgba(0, 162, 255, 0.25)");

    // Center Double Doors (Cyan) & Side Exit Doors (Green)
    this.rect(ctx, 1.9, -1.6, 2.5, 1.6, w, h, "#00e5ff");
    this.rect(ctx, 23.6, -13.7, 25.4, -13.3, w, h, "#22c55e");
    this.rect(ctx, 23.6, 13.3, 25.4, 13.7, w, h, "#22c55e");

    // Majestic Curved IMAX Screen (R = 45.8, circle center X = -18.3)
    const screenR = 45.8;
    const screenCx = -18.3;
    const halfA = Math.asin(12.0 / screenR);
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 3.5;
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
      const [lx, ly] = this.toPx(-26.5, -5.5, w, h);
      ctx.fillText("FOUNTAIN", lx, ly);
      const [cx, cy] = this.toPx(-18.5, 16.5, w, h);
      ctx.fillText("POPCORN & CO", cx, cy);
      const [ax, ay] = this.toPx(-20.0, -14.2, w, h);
      ctx.fillText("ARCADE", ax, ay);
      const [ix, iy] = this.toPx(11.0, -10.5, w, h);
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
