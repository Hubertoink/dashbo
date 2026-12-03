export type WeatherBannerStyle = 'landschaft' | 'urban' | 'aus';
export const WEATHER_BANNER_STYLE_KEY = 'dashbo_weather_banner_style';

export function getWeatherBannerStyle(): WeatherBannerStyle {
  const style = typeof localStorage !== 'undefined' && localStorage.getItem(WEATHER_BANNER_STYLE_KEY);
  return style === 'urban' || style === 'aus' ? style : 'landschaft';
}

export type WeatherImage = 'sonne' | 'bewoelkung' | 'nebel' | 'regen' | 'schnee' | 'gewitter' | 'keine-wetterdaten';
type WeatherGroup = { image: WeatherImage; icon: string; label: string };
const weatherGroups: (WeatherGroup & { codes: number[] })[] = [
  { codes: [0], image: 'sonne', icon: '☀', label: 'Sonnig' },
  { codes: [1, 2, 3], image: 'bewoelkung', icon: '⛅', label: 'Bewölkt' },
  { codes: [45, 48], image: 'nebel', icon: '🌫', label: 'Nebel' },
  { codes: [51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 80, 81, 82], image: 'regen', icon: '🌧', label: 'Regen' },
  { codes: [71, 73, 75, 77, 85, 86], image: 'schnee', icon: '❄', label: 'Schnee' },
  { codes: [95, 96, 99], image: 'gewitter', icon: '⛈', label: 'Gewitter' }
];
const unknownWeather: WeatherGroup = { image: 'keine-wetterdaten', icon: '○', label: 'Keine Wetterdaten' };

export function weatherGroup(code: number | null) {
  return weatherGroups.find(group => code !== null && group.codes.includes(code)) ?? unknownWeather;
}

const openWeatherImages: Record<string, WeatherImage> = {
  '01': 'sonne', '02': 'bewoelkung', '03': 'bewoelkung', '04': 'bewoelkung',
  '09': 'regen', '10': 'regen', '11': 'gewitter', '13': 'schnee', '50': 'nebel'
};

export function currentWeatherImage(weather: { code?: number | null; icon: string | null; description: string | null }): WeatherImage {
  if (weather.code != null) return weatherGroup(weather.code).image;
  const image = openWeatherImages[weather.icon?.slice(0, 2) ?? ''];
  if (image) return image;

  // Cached Open-Meteo responses from earlier versions only contain the German description.
  const text = weather.description?.toLowerCase() ?? '';
  if (text.includes('gewitter')) return 'gewitter';
  if (text.includes('schnee')) return 'schnee';
  if (/regen|schauer/.test(text)) return 'regen';
  if (text.includes('nebel')) return 'nebel';
  if (/bewölkt|bedeckt|überwiegend klar/.test(text)) return 'bewoelkung';
  if (/klar|sonnig/.test(text)) return 'sonne';
  return unknownWeather.image;
}
