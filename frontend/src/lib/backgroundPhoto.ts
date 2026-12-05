const grid = 32;
type Focus = { x: number; y: number };
export type PhotoSample = { aspect: number; focus: Focus; pixels: Uint8ClampedArray; tone: 'light' | 'dark'; textBackdropOpacity: number };

function requiredOpacity(tone: PhotoSample['tone'], brightness: number) {
  const alpha = tone === 'dark'
    ? (170 - brightness) / Math.max(1, 240 - brightness)
    : (brightness - 92) / Math.max(1, brightness - 18);
  return Math.max(0, alpha);
}

export async function samplePhoto(url: string, focus: Focus = {x:0.5, y:0.5}): Promise<PhotoSample | null> {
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
    return {
      pixels, focus,
      aspect: image.naturalWidth / image.naturalHeight,
      tone,
      textBackdropOpacity: requiredOpacity(tone, tone === 'dark' ? low : high)
    };
  } catch {
    return null;
  }
}

function visibleCrop(photo: PhotoSample, width: number, height: number) {
  const aspect = width / Math.max(1, height);
  const cropX = grid * (1 - Math.min(1, aspect / photo.aspect));
  const cropY = grid * (1 - Math.min(1, photo.aspect / aspect));
  return {x:cropX * photo.focus.x, y:cropY * photo.focus.y, w:grid - cropX, h:grid - cropY};
}

export function headerBackdrops(photo: PhotoSample, width: number, height: number, headerBottom: number,
  overlayLeft: number, overlayRight: number) {
  const crop = visibleCrop(photo, width, height);
  const bottom = Math.min(grid, Math.ceil(crop.y + crop.h * headerBottom / height));
  const pale = photo.tone === 'dark';
  function opacity(from: number, to: number) {
    const values: number[] = [];
    for (let x = Math.floor(crop.x + from * crop.w); x < Math.ceil(crop.x + to * crop.w); x++) {
      const position = Math.max(0, Math.min(1, (x + 0.5 - crop.x) / crop.w));
      const overlay = overlayLeft + (overlayRight - overlayLeft) * position;
      for (let y = Math.floor(crop.y); y < bottom; y++) {
        const i = (y * grid + x) * 4;
        const brightness = 0.2126 * photo.pixels[i]! + 0.7152 * photo.pixels[i+1]! + 0.0722 * photo.pixels[i+2]!;
        values.push(brightness * (1 - overlay) + (pale ? 255 : 0) * overlay);
      }
    }
    values.sort((a,b) => a - b);
    // Ignore isolated highlights/shadows and allow for small movements of the background.
    const local = values[Math.round((values.length - 1) * (pale ? 0.05 : 0.95))]!;
    return requiredOpacity(photo.tone, pale ? Math.max(0, local - 8) : Math.min(255, local + 8));
  }
  return {clock:opacity(0, 0.42), weather:opacity(0.7, 1)};
}

// Sample the visible top strip after background-size: cover and background-position.
export function topEdgeColor(photo: PhotoSample, width: number, height: number) {
  const crop = visibleCrop(photo, width, height);
  const left = Math.min(grid - 1, Math.floor(crop.x));
  const right = Math.max(left + 1, Math.ceil(crop.x + crop.w));
  const top = Math.min(grid - 2, Math.floor(crop.y));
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
