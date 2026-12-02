export type WeatherBannerStyle = 'landschaft' | 'urban';
export const WEATHER_BANNER_STYLE_KEY = 'dashbo_weather_banner_style';

export function getWeatherBannerStyle(): WeatherBannerStyle {
  return typeof localStorage !== 'undefined' && localStorage.getItem(WEATHER_BANNER_STYLE_KEY) === 'urban'
    ? 'urban'
    : 'landschaft';
}

const weatherGroups = [
  { codes: [0], image: 'sonne', icon: '☀', label: 'Sonnig' },
  { codes: [1, 2, 3], image: 'bewoelkung', icon: '⛅', label: 'Bewölkt' },
  { codes: [45, 48], image: 'nebel', icon: '🌫', label: 'Nebel' },
  { codes: [51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 80, 81, 82], image: 'regen', icon: '🌧', label: 'Regen' },
  { codes: [71, 73, 75, 77, 85, 86], image: 'schnee', icon: '❄', label: 'Schnee' },
  { codes: [95, 96, 99], image: 'gewitter', icon: '⛈', label: 'Gewitter' }
];
const unknownWeather = { image: 'keine-wetterdaten', icon: '○', label: 'Keine Wetterdaten' };

export function weatherGroup(code: number | null) {
  return weatherGroups.find(group => code !== null && group.codes.includes(code)) ?? unknownWeather;
}
