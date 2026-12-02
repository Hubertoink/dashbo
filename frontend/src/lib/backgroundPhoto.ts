const grid = 32;
export type PhotoSample = { aspect: number; pixels: Uint8ClampedArray; tone: 'light' | 'dark' };

export async function samplePhoto(url: string): Promise<PhotoSample | null> {
  try {
    const image = new Image();
    image.crossOrigin = 'anonymous';
    image.decoding = 'async';
    image.src = url;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = grid;
    const ctx = canvas.getContext('2d', {willReadFrequently:true});
    if (!ctx) return null;
    ctx.drawImage(image, 0, 0, grid, grid);
    const pixels = ctx.getImageData(0, 0, grid, grid).data;
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i]! + 0.7152 * pixels[i + 1]! + 0.0722 * pixels[i + 2]!;
    }
    return {pixels, aspect:image.naturalWidth / image.naturalHeight, tone:sum / (grid * grid * 255) >= 0.62 ? 'dark' : 'light'};
  } catch {
    return null;
  }
}

// The dashboard uses background-size: cover and centers the photo. Sample the
// visible top strip, including after a maximize or a change in aspect ratio.
export function topEdgeColor(photo: PhotoSample, width: number, height: number) {
  const aspect = width / Math.max(1, height);
  const left = Math.min(grid / 2 - 1, Math.floor(grid * (1 - Math.min(1, aspect / photo.aspect)) / 2));
  const top = Math.min(grid / 2 - 1, Math.floor(grid * (1 - Math.min(1, photo.aspect / aspect)) / 2));
  let r = 0, g = 0, b = 0;
  for (let y = top; y < top + 2; y++) {
    for (let x = left; x < grid - left; x++) {
      const i = (y * grid + x) * 4;
      r += photo.pixels[i]!;
      g += photo.pixels[i + 1]!;
      b += photo.pixels[i + 2]!;
    }
  }
  const count = 2 * (grid - 2 * left);
  return Math.round(r / count) * 65536 + Math.round(g / count) * 256 + Math.round(b / count);
}
