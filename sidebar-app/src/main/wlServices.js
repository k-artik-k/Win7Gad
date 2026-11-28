const fs = require('fs');
const path = require('path');
const { app, net } = require('electron');
const { getUserDataDir } = require('./paths');

// Maps WMO Open-Meteo weather interpretation codes to MSN SkyCode (1..47)
// Reference icons in Weather.Gadget/images/1.png .. 47.png
function wmoToMsnSkyCode(wmoCode, isDay = true) {
  switch (Number(wmoCode)) {
    case 0:
      return isDay
        ? { code: 32, text: 'Sunny' }
        : { code: 31, text: 'Clear' };
    case 1:
      return isDay
        ? { code: 34, text: 'Mostly Sunny' }
        : { code: 33, text: 'Mostly Clear' };
    case 2:
      return isDay
        ? { code: 30, text: 'Partly Cloudy' }
        : { code: 29, text: 'Partly Cloudy' };
    case 3:
      return { code: 26, text: 'Cloudy' };
    case 45:
    case 48:
      return { code: 20, text: 'Foggy' };
    case 51:
    case 53:
    case 55:
      return { code: 9, text: 'Drizzle' };
    case 56:
    case 57:
      return { code: 8, text: 'Freezing Drizzle' };
    case 61:
      return { code: 11, text: 'Light Rain' };
    case 63:
    case 65:
      return { code: 12, text: 'Rain' };
    case 66:
    case 67:
      return { code: 10, text: 'Freezing Rain' };
    case 71:
    case 77:
      return { code: 13, text: 'Light Snow' };
    case 73:
      return { code: 14, text: 'Snow' };
    case 75:
      return { code: 16, text: 'Heavy Snow' };
    case 80:
    case 81:
    case 82:
      return isDay
        ? { code: 39, text: 'Showers' }
        : { code: 45, text: 'Showers' };
    case 85:
    case 86:
      return { code: 15, text: 'Snow Showers' };
    case 95:
      return { code: 4, text: 'Thunderstorms' };
    case 96:
    case 99:
      return { code: 3, text: 'Severe Thunderstorms' };
    default:
      return isDay
        ? { code: 30, text: 'Partly Cloudy' }
        : { code: 29, text: 'Partly Cloudy' };
  }
}

const DEFAULT_CURRENCY_LIST = [
  { Symbol: 'USD', Name: 'US Dollar', rate: 1.0 },
  { Symbol: 'EUR', Name: 'Euro', rate: 0.92 },
  { Symbol: 'GBP', Name: 'British Pound', rate: 0.79 },
  { Symbol: 'JPY', Name: 'Japanese Yen', rate: 151.5 },
  { Symbol: 'CAD', Name: 'Canadian Dollar', rate: 1.38 },
  { Symbol: 'AUD', Name: 'Australian Dollar', rate: 1.52 },
  { Symbol: 'CHF', Name: 'Swiss Franc', rate: 0.88 },
  { Symbol: 'CNY', Name: 'Chinese Yuan', rate: 7.24 },
  { Symbol: 'INR', Name: 'Indian Rupee', rate: 84.3 },
  { Symbol: 'HKD', Name: 'Hong Kong Dollar', rate: 7.78 },
  { Symbol: 'SGD', Name: 'Singapore Dollar', rate: 1.34 },
  { Symbol: 'NZD', Name: 'New Zealand Dollar', rate: 1.67 },
  { Symbol: 'KRW', Name: 'South Korean Won', rate: 1385.0 },
  { Symbol: 'MXN', Name: 'Mexican Peso', rate: 20.1 },
  { Symbol: 'BRL', Name: 'Brazilian Real', rate: 5.75 },
  { Symbol: 'SEK', Name: 'Swedish Krona', rate: 10.65 },
  { Symbol: 'NOK', Name: 'Norwegian Krone', rate: 10.95 },
  { Symbol: 'DKK', Name: 'Danish Krone', rate: 6.86 },
  { Symbol: 'ZAR', Name: 'South African Rand', rate: 17.9 },
  { Symbol: 'AED', Name: 'UAE Dirham', rate: 3.6725 },
  { Symbol: 'SAR', Name: 'Saudi Riyal', rate: 3.75 },
  { Symbol: 'THB', Name: 'Thai Baht', rate: 34.4 },
  { Symbol: 'TRY', Name: 'Turkish Lira', rate: 34.2 },
  { Symbol: 'PLN', Name: 'Polish Zloty', rate: 4.02 },
  { Symbol: 'IDR', Name: 'Indonesian Rupiah', rate: 15820.0 },
  { Symbol: 'MYR', Name: 'Malaysian Ringgit', rate: 4.44 },
  { Symbol: 'PHP', Name: 'Philippine Peso', rate: 58.6 },
  { Symbol: 'TWD', Name: 'Taiwan Dollar', rate: 32.3 },
  { Symbol: 'ILS', Name: 'Israeli Shekel', rate: 3.72 },
  { Symbol: 'CZK', Name: 'Czech Koruna', rate: 23.4 },
  { Symbol: 'HUF', Name: 'Hungarian Forint', rate: 379.0 },
  { Symbol: 'CLP', Name: 'Chilean Peso', rate: 965.0 },
  { Symbol: 'COP', Name: 'Colombian Peso', rate: 4380.0 },
  { Symbol: 'EGP', Name: 'Egyptian Pound', rate: 49.3 },
  { Symbol: 'VND', Name: 'Vietnamese Dong', rate: 25350.0 },
  { Symbol: 'RUB', Name: 'Russian Ruble', rate: 98.5 },
];

const DEFAULT_FEEDS = [
  {
    name: 'BBC News - World',
    url: 'https://feeds.bbci.co.uk/news/world/rss.xml',
  },
  {
    name: 'NASA Breaking News',
    url: 'https://www.nasa.gov/rss/dyn/breaking_news.rss',
  },
  {
    name: 'Hacker News',
    url: 'https://hnrss.org/frontpage',
  },
  {
    name: 'NPR Top Stories',
    url: 'https://feeds.npr.org/1001/rss.xml',
  },
];

async function fetchJsonWithTimeout(url, timeoutMs = 8000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const resp = await net.fetch(url, { signal: controller.signal });
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    return await resp.json();
  } finally {
    clearTimeout(timer);
  }
}

async function fetchTextWithTimeout(url, timeoutMs = 8000) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const resp = await net.fetch(url, { signal: controller.signal });
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    return await resp.text();
  } finally {
    clearTimeout(timer);
  }
}

function decodeHtmlAndXmlEntities(s) {
  return String(s || '')
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, '$1')
    .replace(/&#(\d+);/g, (_, d) => String.fromCharCode(Number(d)))
    .replace(/&#x([0-9a-f]+);/gi, (_, h) => String.fromCharCode(parseInt(h, 16)))
    .replace(/&quot;/g, '"')
    .replace(/&apos;|&#039;/g, "'")
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&');
}

function stripTags(html) {
  return decodeHtmlAndXmlEntities(String(html || '').replace(/<[^>]+>/g, ' '))
    .replace(/\s+/g, ' ')
    .trim();
}

function parseRssOrAtomXml(xmlText, fallbackTitle, feedUrl) {
  const items = [];
  const getTag = (block, tag) => {
    const re = new RegExp(`<${tag}\\b[^>]*>([\\s\\S]*?)<\\/${tag}>`, 'i');
    const m = block.match(re);
    return m ? decodeHtmlAndXmlEntities(m[1]).trim() : '';
  };

  const isAtom = /<feed\b/i.test(xmlText) && !/<channel\b/i.test(xmlText);
  const channelTitle = stripTags(getTag(xmlText, 'title')) || fallbackTitle;
  const linkMatch = xmlText.match(/<link\b[^>]*href=["']([^"']+)["'][^>]*>/i);
  const channelLink = isAtom
    ? (linkMatch ? linkMatch[1] : feedUrl)
    : (stripTags(getTag(xmlText, 'link')) || feedUrl);

  const entryRe = isAtom
    ? /<entry\b[\s\S]*?<\/entry>/gi
    : /<item\b[\s\S]*?<\/item>/gi;

  let m;
  while ((m = entryRe.exec(xmlText)) !== null && items.length < 40) {
    const block = m[0];
    const title = stripTags(getTag(block, 'title')) || 'Untitled';
    let itemLink = '';
    if (isAtom) {
      const lm = block.match(/<link\b[^>]*href=["']([^"']+)["'][^>]*>/i);
      itemLink = lm ? decodeHtmlAndXmlEntities(lm[1]) : channelLink;
    } else {
      itemLink = stripTags(getTag(block, 'link')) || channelLink;
    }
    const rawDesc =
      getTag(block, 'description') ||
      getTag(block, 'summary') ||
      getTag(block, 'content') ||
      getTag(block, 'content:encoded') ||
      '';
    const description = rawDesc; // gadgets display/sanitize item Description in flyout
    const pubDate =
      stripTags(getTag(block, 'pubDate')) ||
      stripTags(getTag(block, 'published')) ||
      stripTags(getTag(block, 'updated')) ||
      new Date().toUTCString();
    const guid = stripTags(getTag(block, 'guid') || getTag(block, 'id')) || `${itemLink}::${title}`;

    items.push({
      Title: title,
      Link: itemLink,
      Description: description,
      PubDate: pubDate,
      Guid: guid,
      IsRead: false,
    });
  }

  return {
    title: channelTitle,
    link: channelLink,
    items,
  };
}

class WebAndMediaServices {
  constructor() {
    this.cacheDir = path.join(getUserDataDir(), 'service-cache');
    fs.mkdirSync(this.cacheDir, { recursive: true });
    this.weatherCachePath = path.join(this.cacheDir, 'weather-cache.json');
    this.currencyCachePath = path.join(this.cacheDir, 'currency-cache.json');
    this.feedsStorePath = path.join(getUserDataDir(), 'feeds-store.json');

    this.weatherCache = this.readJsonSafe(this.weatherCachePath, {});
    this.currencyCache = this.readJsonSafe(this.currencyCachePath, null);
    this.feedsStore = this.loadOrInitFeedsStore();
  }

  readJsonSafe(p, fallback) {
    try {
      if (fs.existsSync(p)) {
        return JSON.parse(fs.readFileSync(p, 'utf8'));
      }
    } catch {
      // ignore
    }
    return fallback;
  }

  writeJsonSafe(p, obj) {
    try {
      fs.writeFileSync(p, JSON.stringify(obj, null, 2), 'utf8');
    } catch {
      // ignore
    }
  }

  async resolveAutoLocation() {
    if (this.weatherCache._autoLoc && Date.now() - this.weatherCache._autoLoc.ts < 6 * 3600 * 1000) {
      return this.weatherCache._autoLoc;
    }
    try {
      const geo = await fetchJsonWithTimeout('https://ipwho.is/', 5000);
      if (geo && geo.success !== false && Number.isFinite(geo.latitude) && Number.isFinite(geo.longitude)) {
        const loc = {
          name: geo.city || 'Seattle',
          fullname: [geo.city, geo.region, geo.country].filter(Boolean).join(', '),
          lat: Number(geo.latitude),
          lon: Number(geo.longitude),
          ts: Date.now(),
        };
        this.weatherCache._autoLoc = loc;
        this.writeJsonSafe(this.weatherCachePath, this.weatherCache);
        return loc;
      }
    } catch {
      // fallback
    }
    return {
      name: 'Redmond, WA',
      fullname: 'Redmond, Washington, United States',
      lat: 47.674,
      lon: -122.1215,
    };
  }

  async fetchOpenMeteoWeather(lat, lon, displayName, fullName, codeKey, celsius) {
    const unit = celsius ? 'celsius' : 'fahrenheit';
    const url =
      `https://api.open-meteo.com/v1/forecast?latitude=${encodeURIComponent(lat)}&longitude=${encodeURIComponent(lon)}` +
      `&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day` +
      `&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset` +
      `&temperature_unit=${unit}&wind_speed_unit=${celsius ? 'kmh' : 'mph'}&timezone=auto&forecast_days=5`;

    const data = await fetchJsonWithTimeout(url, 8000);
    const cur = data.current || {};
    const daily = data.daily || {};
    const isDay = cur.is_day !== 0;
    const curSky = wmoToMsnSkyCode(cur.weather_code ?? 1, isDay);

    const dayNames = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
    const forecasts = [];
    const dates = daily.time || [];
    for (let i = 0; i < Math.min(4, dates.length); i++) {
      const sky = wmoToMsnSkyCode(daily.weather_code?.[i] ?? 1, true);
      const d = new Date(`${dates[i]}T12:00:00`);
      forecasts.push({
        Low: Math.round(daily.temperature_2m_min?.[i] ?? 50),
        High: Math.round(daily.temperature_2m_max?.[i] ?? 68),
        SkyText: sky.text,
        SkyCode: sky.code,
        Date: dates[i],
        Day: dayNames[d.getDay()],
      });
    }

    const sunrise = (daily.sunrise?.[0] || '06:30').split('T')[1] || '06:30';
    const sunset = (daily.sunset?.[0] || '18:30').split('T')[1] || '18:30';

    const item = {
      ZipCode: '',
      Location: displayName,
      Provider: 'Open-Meteo',
      LocationCode: codeKey,
      Url: `https://www.msn.com/en-us/weather`,
      Latitude: String(lat),
      Longitude: String(lon),
      Temperature: Math.round(cur.temperature_2m ?? (celsius ? 18 : 65)),
      SkyText: curSky.text,
      SkyCode: curSky.code,
      ObservationTime: new Date().toLocaleTimeString(),
      ObservationPoint: displayName,
      Feelslike: Math.round(cur.apparent_temperature ?? cur.temperature_2m ?? (celsius ? 18 : 65)),
      Humidity: Math.round(cur.relative_humidity_2m ?? 55),
      Windspeed: Math.round(cur.wind_speed_10m ?? 6),
      Sunrise: sunrise,
      Sunset: sunset,
      Fullname: fullName || displayName,
      SearchLocation: displayName,
      SearchDistance: '0',
      SearchScore: '100',
      Alert: '',
      Attribution: 'Weather data by Open-Meteo.com',
      Attribution2: '',
      ForecastCount: forecasts.length,
      forecasts,
    };

    return item;
  }

  buildOfflineWeatherFallback(displayName, fullName, codeKey, celsius) {
    const temp = celsius ? 20 : 68;
    const low = celsius ? 15 : 59;
    const high = celsius ? 23 : 73;
    const dayNames = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
    const forecasts = [];
    for (let i = 0; i < 4; i++) {
      const d = new Date(Date.now() + i * 86400000);
      forecasts.push({
        Low: low,
        High: high,
        SkyText: 'Partly Cloudy',
        SkyCode: 30,
        Date: d.toISOString().slice(0, 10),
        Day: dayNames[d.getDay()],
      });
    }
    return {
      ZipCode: '',
      Location: displayName,
      Provider: 'Offline Cache',
      LocationCode: codeKey,
      Url: 'https://www.msn.com/en-us/weather',
      Latitude: '47.674',
      Longitude: '-122.1215',
      Temperature: temp,
      SkyText: 'Partly Cloudy',
      SkyCode: 30,
      ObservationTime: new Date().toLocaleTimeString(),
      ObservationPoint: displayName,
      Feelslike: temp,
      Humidity: 52,
      Windspeed: 5,
      Sunrise: '06:30',
      Sunset: '18:45',
      Fullname: fullName || displayName,
      SearchLocation: displayName,
      SearchDistance: '0',
      SearchScore: '100',
      Alert: '',
      Attribution: 'Cached Weather',
      Attribution2: '',
      ForecastCount: forecasts.length,
      forecasts,
    };
  }

  async weatherSearchByCode(code, celsius) {
    const rawCode = String(code || '').trim();
    const cacheKey = `${rawCode}::${celsius ? 'C' : 'F'}`;
    try {
      let lat, lon, displayName, fullName;
      // Custom encoded coordinates format: `loc:lat,lon|Display|Full`
      const m = rawCode.match(/^loc:(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?)\|([^|]*)\|(.*)$/);
      if (m) {
        lat = Number(m[1]);
        lon = Number(m[2]);
        displayName = m[3] || 'Seattle, WA';
        fullName = m[4] || displayName;
      } else {
        const auto = await this.resolveAutoLocation();
        lat = auto.lat;
        lon = auto.lon;
        displayName = auto.name;
        fullName = auto.fullname;
      }
      const key = `loc:${lat},${lon}|${displayName}|${fullName}`;
      const item = await this.fetchOpenMeteoWeather(lat, lon, displayName, fullName, key, Boolean(celsius));
      this.weatherCache[cacheKey] = { ts: Date.now(), item };
      this.writeJsonSafe(this.weatherCachePath, this.weatherCache);
      return {
        RetCode: 200,
        Timestamp: new Date().toISOString(),
        Cached: false,
        items: [item],
      };
    } catch {
      const cached = this.weatherCache[cacheKey];
      if (cached && cached.item) {
        return {
          RetCode: 1507,
          Timestamp: new Date(cached.ts).toISOString(),
          Cached: true,
          items: [cached.item],
        };
      }
      return {
        RetCode: 1507,
        Timestamp: new Date().toISOString(),
        Cached: true,
        items: [this.buildOfflineWeatherFallback('Seattle, WA', 'Seattle, Washington, United States', rawCode || 'loc:47.6062,-122.3321|Seattle, WA|Seattle, WA', Boolean(celsius))],
      };
    }
  }

  async weatherSearchByLocation(query, celsius) {
    const q = String(query || '').trim();
    if (!q || q.toLowerCase() === 'auto') {
      return this.weatherSearchByCode('', celsius);
    }

    // Coordinates passed directly by Weather.js auto-location
    const coordMatch = q.match(/^(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)$/);
    if (coordMatch) {
      const lat = Number(coordMatch[1]);
      const lon = Number(coordMatch[2]);
      const locKey = `loc:${lat},${lon}|Local Weather|${lat.toFixed(2)}, ${lon.toFixed(2)}`;
      return this.weatherSearchByCode(locKey, celsius);
    }

    try {
      const geoUrl = `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(q)}&count=6&language=en&format=json`;
      const geo = await fetchJsonWithTimeout(geoUrl, 8000);
      const results = (geo && geo.results) || [];
      if (results.length === 0) {
        return { RetCode: 404, Timestamp: new Date().toISOString(), Cached: false, items: [] };
      }

      // Fetch full weather for the first item, and lightweight search entries for candidates
      const items = [];
      for (let i = 0; i < results.length; i++) {
        const r = results[i];
        const shortLoc = [r.name, r.admin1 || r.country_code].filter(Boolean).join(', ');
        const fullLoc = [r.name, r.admin1, r.country].filter(Boolean).join(', ');
        const locCode = `loc:${r.latitude},${r.longitude}|${shortLoc}|${fullLoc}`;
        if (i === 0) {
          const w = await this.fetchOpenMeteoWeather(r.latitude, r.longitude, shortLoc, fullLoc, locCode, Boolean(celsius));
          items.push(w);
        } else {
          items.push({
            ...items[0],
            Location: shortLoc,
            Fullname: fullLoc,
            LocationCode: locCode,
            Latitude: String(r.latitude),
            Longitude: String(r.longitude),
            SearchLocation: shortLoc,
          });
        }
      }
      return {
        RetCode: 200,
        Timestamp: new Date().toISOString(),
        Cached: false,
        items,
      };
    } catch {
      return this.weatherSearchByCode('', celsius);
    }
  }

  async getCurrencies() {
    const isFresh =
      this.currencyCache &&
      Array.isArray(this.currencyCache.items) &&
      Date.now() - this.currencyCache.ts < 12 * 3600 * 1000;

    if (!isFresh) {
      try {
        const fx = await fetchJsonWithTimeout('https://open.er-api.com/v6/latest/USD', 8000);
        if (fx && fx.result === 'success' && fx.rates) {
          const prevRates = {};
          if (this.currencyCache && Array.isArray(this.currencyCache.items)) {
            for (const c of this.currencyCache.items) prevRates[c.Symbol] = c.Last;
          }
          const items = DEFAULT_CURRENCY_LIST.map((base) => {
            const rate = Number(fx.rates[base.Symbol] || base.rate);
            const prev = prevRates[base.Symbol] || rate;
            const chg = rate - prev;
            const pct = prev ? (chg / prev) * 100 : 0;
            return {
              Symbol: base.Symbol,
              Name: base.Name,
              Last: Number(rate.toFixed(6)),
              Change: Number(chg.toFixed(4)),
              Percent: `${pct >= 0 ? '+' : ''}${pct.toFixed(2)}%`,
            };
          });
          this.currencyCache = { ts: Date.now(), items };
          this.writeJsonSafe(this.currencyCachePath, this.currencyCache);
          return { RetCode: 200, Timestamp: new Date().toISOString(), Cached: false, items };
        }
      } catch {
        // fallback below
      }
    }

    if (this.currencyCache && Array.isArray(this.currencyCache.items)) {
      return {
        RetCode: isFresh ? 200 : 1507,
        Timestamp: new Date(this.currencyCache.ts).toISOString(),
        Cached: true,
        items: this.currencyCache.items,
      };
    }

    const fallbackItems = DEFAULT_CURRENCY_LIST.map((c) => ({
      Symbol: c.Symbol,
      Name: c.Name,
      Last: c.rate,
      Change: 0,
      Percent: '0.00%',
    }));
    this.currencyCache = { ts: Date.now(), items: fallbackItems };
    return {
      RetCode: 1507,
      Timestamp: new Date().toISOString(),
      Cached: true,
      items: fallbackItems,
    };
  }

  loadOrInitFeedsStore() {
    const existing = this.readJsonSafe(this.feedsStorePath, null);
    if (existing && Array.isArray(existing.feeds)) {
      return existing;
    }
    const store = {
      feeds: DEFAULT_FEEDS.map((f) => ({
        name: f.name,
        url: f.url,
        link: f.url,
        description: '',
        lastDownloadTime: null,
        lastDownloadError: 0,
        items: [],
      })),
    };
    this.writeJsonSafe(this.feedsStorePath, store);
    return store;
  }

  saveFeedsStore() {
    this.writeJsonSafe(this.feedsStorePath, this.feedsStore);
  }

  async syncAllFeeds(targetUrl = null) {
    for (const feed of this.feedsStore.feeds) {
      if (targetUrl && feed.url !== targetUrl) continue;
      try {
        const xml = await fetchTextWithTimeout(feed.url, 8000);
        const parsed = parseRssOrAtomXml(xml, feed.name, feed.url);
        const readGuids = new Set((feed.items || []).filter((i) => i.IsRead).map((i) => i.Guid));
        feed.link = parsed.link || feed.url;
        feed.items = parsed.items.map((it) => ({
          ...it,
          IsRead: readGuids.has(it.Guid),
        }));
        feed.lastDownloadTime = new Date().toISOString();
        feed.lastDownloadError = 0;
      } catch {
        feed.lastDownloadError = 1;
        if (!feed.items || feed.items.length === 0) {
          feed.items = [
            {
              Title: `${feed.name} (Offline Preview)`,
              Link: feed.url,
              Description: `Unable to reach ${feed.url} while offline. Headlines update automatically once internet connectivity is available.`,
              PubDate: new Date().toUTCString(),
              Guid: `${feed.url}::offline`,
              IsRead: false,
            },
          ];
        }
      }
    }
    this.saveFeedsStore();
    return this.feedsStore;
  }

  markFeedReadState(feedName, itemGuid, isRead = true, all = false) {
    const feed = this.feedsStore.feeds.find((f) => f.name === feedName || f.url === feedName);
    if (!feed) return this.feedsStore;
    for (const item of feed.items || []) {
      if (all || item.Guid === itemGuid) {
        item.IsRead = Boolean(isRead);
      }
    }
    this.saveFeedsStore();
    return this.feedsStore;
  }

  addCustomFeed(name, url) {
    const cleanUrl = String(url || '').trim();
    const cleanName = String(name || cleanUrl).trim();
    if (!cleanUrl) return this.feedsStore;
    if (!this.feedsStore.feeds.some((f) => f.url === cleanUrl)) {
      this.feedsStore.feeds.push({
        name: cleanName,
        url: cleanUrl,
        link: cleanUrl,
        description: '',
        lastDownloadTime: null,
        lastDownloadError: 0,
        items: [],
      });
      this.saveFeedsStore();
    }
    return this.feedsStore;
  }

  removeCustomFeed(urlOrName) {
    this.feedsStore.feeds = this.feedsStore.feeds.filter(
      (f) => f.url !== urlOrName && f.name !== urlOrName
    );
    this.saveFeedsStore();
    return this.feedsStore;
  }

  getMediaCenterData(gadgetId) {
    // Scan OS Music, Videos, and Pictures briefly for real media items alongside classic Media Center sources
    const scanMedia = (dirPath, exts, limit = 9) => {
      const out = [];
      try {
        if (!dirPath || !fs.existsSync(dirPath)) return out;
        for (const f of fs.readdirSync(dirPath)) {
          const ext = path.extname(f).toLowerCase();
          if (exts.includes(ext)) {
            out.push({
              title: path.basename(f, ext),
              fullPath: path.join(dirPath, f),
              ext,
            });
          }
          if (out.length >= limit) break;
        }
      } catch {
        // ignore
      }
      return out;
    };

    const vids = scanMedia(app.getPath('videos'), ['.mp4', '.mkv', '.mov', '.avi', '.webm', '.wmv', '.m4v'], 6);
    const pics = scanMedia(app.getPath('pictures'), ['.jpg', '.jpeg', '.png', '.webp', '.gif'], 6);
    const fallbackThumb = 'images/default_thumb.jpg';

    const sources = [];
    const recordedItems = vids.map((v) => ({
      Title: v.title,
      SubTitle: 'Local Video Library',
      Description: `Play ${v.title}${v.ext} from your Videos library.`,
      Rating: '4.5',
      Duration: '',
      ThumbnailUrl: fallbackThumb,
      LaunchUrl: v.fullPath,
    }));

    if (recordedItems.length === 0) {
      recordedItems.push(
        {
          Title: 'Windows Media Center',
          SubTitle: 'Desktop Media Showcase',
          Description: 'Browse your desktop Videos, Music, and Pictures directly from the Windows 7 Sidebar.',
          Rating: '5.0',
          Duration: '02:30',
          ThumbnailUrl: 'images/default_thumb.jpg',
          LaunchUrl: 'builtin://media-showcase/intro',
        },
        {
          Title: 'Sample Wildlife Theater',
          SubTitle: 'HD Cinema Collection',
          Description: 'Classic Windows 7 sample theater showcase card.',
          Rating: '4.5',
          Duration: '01:45',
          ThumbnailUrl: 'images/default_thumb.jpg',
          LaunchUrl: 'builtin://media-showcase/wildlife',
        },
        {
          Title: 'Channel Guide Highlights',
          SubTitle: 'Music & Live Radio',
          Description: 'Launch Internet radio, Podcasts, or your Music folder.',
          Rating: '4.0',
          Duration: 'Live',
          ThumbnailUrl: 'images/default_thumb.jpg',
          LaunchUrl: 'builtin://media-showcase/music',
        }
      );
    }

    sources.push({
      SourceName: 'Recorded TV',
      SourceType: 'RecordedTV',
      LaunchUrl: app.getPath('videos'),
      Items: recordedItems,
    });

    if (pics.length > 0) {
      sources.push({
        SourceName: 'Picture Library',
        SourceType: 'BroadbandContent',
        LaunchUrl: app.getPath('pictures'),
        Items: pics.map((p) => ({
          Title: p.title,
          SubTitle: 'Pictures',
          Description: p.fullPath,
          Rating: '4.5',
          Duration: '',
          ThumbnailUrl: `gimage:///${encodeURIComponent(p.fullPath)}?width=90&height=65`,
          LaunchUrl: p.fullPath,
        })),
      });
    } else {
      sources.push({
        SourceName: 'Internet TV Classics',
        SourceType: 'BroadbandContent',
        LaunchUrl: 'builtin://media-showcase/internet-tv',
        Items: [
          {
            Title: 'Evening News Digest',
            SubTitle: 'Broadband Clips',
            Description: 'Top world news stories and technology updates.',
            Rating: '4.5',
            Duration: '05:10',
            ThumbnailUrl: 'images/default_thumb.jpg',
            LaunchUrl: 'builtin://media-showcase/news',
          },
          {
            Title: 'Science & Space Reel',
            SubTitle: 'Broadband Clips',
            Description: 'Orbital imagery and mission updates from NASA.',
            Rating: '5.0',
            Duration: '03:20',
            ThumbnailUrl: 'images/default_thumb.jpg',
            LaunchUrl: 'builtin://media-showcase/space',
          },
          {
            Title: 'Nature & Scenic Tour',
            SubTitle: 'Broadband Clips',
            Description: 'High-definition scenic landscapes Showcase.',
            Rating: '4.5',
            Duration: '04:00',
            ThumbnailUrl: 'images/default_thumb.jpg',
            LaunchUrl: 'builtin://media-showcase/scenic',
          },
        ],
      });
    }

    return {
      isTVSetupDone: true,
      sources,
      strings: [
        'Windows Media Center', // 0
        'Music', // 1
        'Pictures', // 2
        'Videos', // 3
        'Recorded TV', // 4
        'Internet TV', // 5
        'Click to open', // 6
        'No content available', // 7
        'Loading...', // 8
        'Play', // 9
        'Please select what to display.', // 10
        'New TV recordings.', // 11
        'Recordings to list.', // 12
        '3', // 13
        'All available channels', // 14
        'Options', // 15
        'Internet TV.', // 16
        'Shows per channel to list.', // 17
      ],
    };
  }
}

module.exports = { WebAndMediaServices };
