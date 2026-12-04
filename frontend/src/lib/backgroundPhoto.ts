const grid = 32;
export type PhotoSample = { aspect: number; pixels: Uint8ClampedArray; tone: 'light' | 'dark'; textBackdropOpacity: number };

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
    let darkest = 255, brightest = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i]!, g = pixels[i + 1]!, b = pixels[i + 2]!;
      sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
      darkest = Math.min(darkest, r, g, b);
      brightest = Math.max(brightest, r, g, b);
    }
    const tone = sum / (grid * grid * 255) >= 0.62 ? 'dark' : 'light';
    // Leave headroom for moving clouds and details lost in the thumbnail.
    const low = Math.max(0, darkest - 20);
    const high = Math.min(255, brightest + 20);
    // Solve the alpha blend for the weakest text colour in MinimalWeek:
    // lift the backdrop to at least 170 with the pale scrim (min channel 240),
    // or cap it at 92 with the dark scrim (max channel 18).
    const textBackdropOpacity = tone === 'dark'
      ? (170 - low) / Math.max(1, 240 - low)
      : (high - 92) / Math.max(1, high - 18);
    return {
      pixels,
      aspect: image.naturalWidth / image.naturalHeight,
      tone,
      textBackdropOpacity: Math.max(0, textBackdropOpacity)
    };
  } catch {
    return null;
  }
}

// Sample the visible top strip after background-size: cover and background-position.
export function topEdgeColor(photo: PhotoSample, width: number, height: number, focus = { x: 0.5, y: 0.5 }) {
  const aspect = width / Math.max(1, height);
  const cropX = grid * (1 - Math.min(1, aspect / photo.aspect));
  const cropY = grid * (1 - Math.min(1, photo.aspect / aspect));
  const left = Math.min(grid - 1, Math.floor(cropX * focus.x));
  const right = Math.max(left + 1, grid - Math.floor(cropX * (1 - focus.x)));
  const top = Math.min(grid - 2, Math.floor(cropY * focus.y));
  let r = 0, g = 0, b = 0;
  for (let y = top; y < top + 2; y++) {
    for (let x = left; x < right; x++) {
      const i = (y * grid + x) * 4;
      r += photo.pixels[i]!;
      g += photo.pixels[i + 1]!;
      b += photo.pixels[i + 2]!;
    }
  }
  const count = 2 * (right - left);
  return Math.round(r / count) * 65536 + Math.round(g / count) * 256 + Math.round(b / count);
}
