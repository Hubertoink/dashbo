import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';

export function isDesktop(): boolean {
  return typeof window !== 'undefined' && isTauri();
}

export async function desktopRequest<T>(path: string, init?: RequestInit): Promise<T> {
  const token = localStorage.getItem('dashbo_token');
  try {
    return await invoke<T>('desktop_request', {
      method: init?.method ?? 'GET', path, token,
      body: typeof init?.body === 'string' ? JSON.parse(init.body) : null
    });
  } catch (error) {
    throw new Error(String(error));
  }
}

export function mediaUrl(filename: string): string {
  if (!isDesktop()) return `/api/media/${filename}`;
  const sessionUrl = convertFileSrc(localStorage.getItem('dashbo_token') ?? '', 'dashbo-media');
  return `${sessionUrl}/${encodeURIComponent(filename)}`;
}

export async function uploadDesktopBackground(file: File, progress?: (done: number, total: number) => void) {
  if (file.size > 24 * 1024 * 1024) throw new Error('Die Datei darf maximal 24 MB groß sein.');
  const data = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error('Datei konnte nicht geöffnet werden.'));
    reader.onprogress = (e) => progress?.(e.loaded, file.size);
    reader.onload = () => resolve(String(reader.result).split(',')[1]);
    reader.readAsDataURL(file);
  });
  const filename = file.type === 'video/mp4' && !/\.mp4$/i.test(file.name) ? file.name + '.mp4' : file.name;
  return desktopRequest<{filename: string; url: string}>('/settings/background/upload', {
    method: 'POST', body: JSON.stringify({ filename, data })
  });
}
