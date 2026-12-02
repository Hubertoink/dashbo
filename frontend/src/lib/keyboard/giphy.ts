const storageKey = 'dashbo_keyboard_giphy_api_key';

export function readGiphyKey() {
  try { return localStorage.getItem(storageKey) || ''; } catch { return ''; }
}

export function saveGiphyKey(value: string) {
  if (value.trim()) localStorage.setItem(storageKey, value.trim());
  else localStorage.removeItem(storageKey);
}

export function giphyLink(value: string) {
  try {
    const url = new URL(value);
    if (url.protocol !== 'https:' || url.username || url.password || url.port) return null;
    const page = ['giphy.com', 'www.giphy.com'].includes(url.hostname) && /^\/gifs\/[^/]+\/?$/.test(url.pathname);
    const media = /^(media\d*|i)\.giphy\.com$/.test(url.hostname) && /\.(gif|webp)$/i.test(url.pathname);
    const short = url.hostname === 'gph.is' && url.pathname.length > 1;
    return page || media || short ? url.href : null;
  } catch { return null; }
}

export type GifResult = { url: string; title: string; preview: string; creator: string };
type GiphyItem = { url: string; title?: string; alt_text?: string; username?: string; images?: { fixed_width?: { url?: string } } };

export async function fetchGifs(key: string, query: string, language: string, signal: AbortSignal): Promise<GifResult[]> {
  const url = new URL('https://api.giphy.com/v1/gifs/' + (query ? 'search' : 'trending'));
  url.search = new URLSearchParams({api_key: key, limit: '18', rating: 'g', ...(query ? {q: query, lang: language} : {})}).toString();
  const response = await fetch(url, {signal, credentials: 'omit', referrerPolicy: 'no-referrer', cache: 'no-store'});
  if (response.status === 401 || response.status === 403) throw new Error('GIPHY hat diesen Schlüssel abgelehnt. Prüfe ihn in den Tastatureinstellungen.');
  if (response.status === 429) throw new Error('Das GIPHY-Limit ist erreicht. Versuche es später erneut.');
  if (!response.ok) throw new Error('GIPHY ist gerade nicht erreichbar.');
  const {data} = await response.json() as {data: GiphyItem[]};
  return data.flatMap(item => {
    const link = giphyLink(item.url);
    const preview = giphyLink(item.images?.fixed_width?.url || '');
    return link && preview ? [{url: link, preview, title: item.alt_text || item.title || 'GIF', creator: item.username || ''}] : [];
  });
}
