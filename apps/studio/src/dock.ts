/** The Dock's icon in the colours worn, drawn here: the page may load no picture of its own making. The drawing is Mark.svelte's. */
import type { Look } from "./look.ts";

/** Then the Dock keeps the icon of the app as it is built. */
export const asBuilt = (look: Look) => !look.pair && look.mood === "dark" && look.edition === "orange";

export function draw(token: (name: string) => string, size = 512): HTMLCanvasElement {
  const icon = Object.assign(document.createElement("canvas"), { width: size, height: size });
  const x = icon.getContext("2d")!;
  x.scale(size / 256, size / 256);
  const side = token("side");
  x.beginPath();
  x.arc(128, 128, 113, 0, 2 * Math.PI);
  x.fillStyle = side;
  x.fill();
  x.strokeStyle = token("edge");
  x.lineWidth = 14;
  x.stroke();
  x.translate(128, 128);
  x.scale(0.84, 0.84);
  x.translate(-128, -128);
  x.lineJoin = x.lineCap = "round";
  x.strokeStyle = side;
  const citrus = new Path2D("M128 128V36A92 92 0 0 0 48.300 82ZM128 128 48.300 82A92 92 0 0 0 36 128ZM128 128H36A92 92 0 0 0 48.300 174ZM128 128 48.300 174A92 92 0 0 0 128 220Z");
  x.fillStyle = token("brand");
  x.fill(citrus);
  x.lineWidth = 7;
  x.stroke(citrus);
  x.fillStyle = token("text");
  x.fill(new Path2D("M128 36a92 92 0 0 1 0 184Z"));
  x.lineWidth = 8;
  x.stroke(new Path2D("M128 84h34v28h40M128 128h64M128 172h28v-22h32M128 36v184"));
  x.fillStyle = token("teal");
  for (const [cx, cy] of [[202, 112], [192, 128], [188, 150]]) {
    x.beginPath();
    x.arc(cx!, cy!, 8, 0, 2 * Math.PI);
    x.fill();
  }
  return icon;
}

/** As the Rust half takes it. */
export async function png(icon: HTMLCanvasElement): Promise<number[]> {
  const blob = await new Promise<Blob>((ok, no) => icon.toBlob((b) => (b ? ok(b) : no(new Error("no picture"))), "image/png"));
  return [...new Uint8Array(await blob.arrayBuffer())];
}
