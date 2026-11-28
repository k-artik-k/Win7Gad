const os = require('os');
const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');
const { app, dialog, shell } = require('electron');

// Comprehensive Win32 TIME_ZONE_INFORMATION style catalog mapped to IANA zones
// Win32 Bias convention: UTC = local + Bias (so UTC-8 => +480, UTC+5:30 => -330)
const WIN_TIMEZONES = [
  { name: 'Dateline Standard Time', displayName: '(UTC-12:00) International Date Line West', bias: 720, iana: 'Etc/GMT+12' },
  { name: 'UTC-11', displayName: '(UTC-11:00) Coordinated Universal Time-11', bias: 660, iana: 'Pacific/Pago_Pago' },
  { name: 'Hawaiian Standard Time', displayName: '(UTC-10:00) Hawaii', bias: 600, iana: 'Pacific/Honolulu' },
  { name: 'Alaskan Standard Time', displayName: '(UTC-09:00) Alaska', bias: 540, iana: 'America/Anchorage' },
  { name: 'Pacific Standard Time', displayName: '(UTC-08:00) Pacific Time (US & Canada)', bias: 480, iana: 'America/Los_Angeles' },
  { name: 'Mountain Standard Time', displayName: '(UTC-07:00) Mountain Time (US & Canada)', bias: 420, iana: 'America/Denver' },
  { name: 'US Mountain Standard Time', displayName: '(UTC-07:00) Arizona', bias: 420, iana: 'America/Phoenix' },
  { name: 'Central Standard Time', displayName: '(UTC-06:00) Central Time (US & Canada)', bias: 360, iana: 'America/Chicago' },
  { name: 'Central Standard Time (Mexico)', displayName: '(UTC-06:00) Mexico City', bias: 360, iana: 'America/Mexico_City' },
  { name: 'Eastern Standard Time', displayName: '(UTC-05:00) Eastern Time (US & Canada)', bias: 300, iana: 'America/New_York' },
  { name: 'SA Pacific Standard Time', displayName: '(UTC-05:00) Bogota, Lima, Quito', bias: 300, iana: 'America/Bogota' },
  { name: 'Atlantic Standard Time', displayName: '(UTC-04:00) Atlantic Time (Canada)', bias: 240, iana: 'America/Halifax' },
  { name: 'SA Western Standard Time', displayName: '(UTC-04:00) Georgetown, La Paz, San Juan', bias: 240, iana: 'America/La_Paz' },
  { name: 'Newfoundland Standard Time', displayName: '(UTC-03:30) Newfoundland', bias: 210, iana: 'America/St_Johns' },
  { name: 'E. South America Standard Time', displayName: '(UTC-03:00) Brasilia', bias: 180, iana: 'America/Sao_Paulo' },
  { name: 'Argentina Standard Time', displayName: '(UTC-03:00) Buenos Aires', bias: 180, iana: 'America/Argentina/Buenos_Aires' },
  { name: 'UTC-02', displayName: '(UTC-02:00) Coordinated Universal Time-02', bias: 120, iana: 'Etc/GMT+2' },
  { name: 'Azores Standard Time', displayName: '(UTC-01:00) Azores', bias: 60, iana: 'Atlantic/Azores' },
  { name: 'UTC', displayName: '(UTC) Coordinated Universal Time', bias: 0, iana: 'UTC' },
  { name: 'GMT Standard Time', displayName: '(UTC+00:00) Dublin, Edinburgh, Lisbon, London', bias: 0, iana: 'Europe/London' },
  { name: 'Greenwich Standard Time', displayName: '(UTC+00:00) Monrovia, Reykjavik', bias: 0, iana: 'Atlantic/Reykjavik' },
  { name: 'W. Europe Standard Time', displayName: '(UTC+01:00) Amsterdam, Berlin, Bern, Rome, Stockholm, Vienna', bias: -60, iana: 'Europe/Berlin' },
  { name: 'Romance Standard Time', displayName: '(UTC+01:00) Brussels, Copenhagen, Madrid, Paris', bias: -60, iana: 'Europe/Paris' },
  { name: 'Central European Standard Time', displayName: '(UTC+01:00) Belgrade, Bratislava, Budapest, Prague', bias: -60, iana: 'Europe/Budapest' },
  { name: 'W. Central Africa Standard Time', displayName: '(UTC+01:00) West Central Africa', bias: -60, iana: 'Africa/Lagos' },
  { name: 'GTB Standard Time', displayName: '(UTC+02:00) Athens, Bucharest', bias: -120, iana: 'Europe/Athens' },
  { name: 'Egypt Standard Time', displayName: '(UTC+02:00) Cairo', bias: -120, iana: 'Africa/Cairo' },
  { name: 'South Africa Standard Time', displayName: '(UTC+02:00) Harare, Pretoria', bias: -120, iana: 'Africa/Johannesburg' },
  { name: 'Israel Standard Time', displayName: '(UTC+02:00) Jerusalem', bias: -120, iana: 'Asia/Jerusalem' },
  { name: 'FLE Standard Time', displayName: '(UTC+02:00) Helsinki, Kyiv, Riga, Sofia, Tallinn', bias: -120, iana: 'Europe/Helsinki' },
  { name: 'Russian Standard Time', displayName: '(UTC+03:00) Moscow, St. Petersburg', bias: -180, iana: 'Europe/Moscow' },
  { name: 'Arab Standard Time', displayName: '(UTC+03:00) Kuwait, Riyadh', bias: -180, iana: 'Asia/Riyadh' },
  { name: 'E. Africa Standard Time', displayName: '(UTC+03:00) Nairobi', bias: -180, iana: 'Africa/Nairobi' },
  { name: 'Iran Standard Time', displayName: '(UTC+03:30) Tehran', bias: -210, iana: 'Asia/Tehran' },
  { name: 'Arabian Standard Time', displayName: '(UTC+04:00) Abu Dhabi, Muscat', bias: -240, iana: 'Asia/Dubai' },
  { name: 'Afghanistan Standard Time', displayName: '(UTC+04:30) Kabul', bias: -270, iana: 'Asia/Kabul' },
  { name: 'Pakistan Standard Time', displayName: '(UTC+05:00) Islamabad, Karachi', bias: -300, iana: 'Asia/Karachi' },
  { name: 'India Standard Time', displayName: '(UTC+05:30) Chennai, Kolkata, Mumbai, New Delhi', bias: -330, iana: 'Asia/Kolkata' },
  { name: 'Sri Lanka Standard Time', displayName: '(UTC+05:30) Sri Jayawardenepura', bias: -330, iana: 'Asia/Colombo' },
  { name: 'Nepal Standard Time', displayName: '(UTC+05:45) Kathmandu', bias: -345, iana: 'Asia/Kathmandu' },
  { name: 'Bangladesh Standard Time', displayName: '(UTC+06:00) Dhaka', bias: -360, iana: 'Asia/Dhaka' },
  { name: 'Myanmar Standard Time', displayName: '(UTC+06:30) Yangon (Rangoon)', bias: -390, iana: 'Asia/Yangon' },
  { name: 'SE Asia Standard Time', displayName: '(UTC+07:00) Bangkok, Hanoi, Jakarta', bias: -420, iana: 'Asia/Bangkok' },
  { name: 'China Standard Time', displayName: '(UTC+08:00) Beijing, Chongqing, Hong Kong, Urumqi', bias: -480, iana: 'Asia/Shanghai' },
  { name: 'Singapore Standard Time', displayName: '(UTC+08:00) Kuala Lumpur, Singapore', bias: -480, iana: 'Asia/Singapore' },
  { name: 'W. Australia Standard Time', displayName: '(UTC+08:00) Perth', bias: -480, iana: 'Australia/Perth' },
  { name: 'Taipei Standard Time', displayName: '(UTC+08:00) Taipei', bias: -480, iana: 'Asia/Taipei' },
  { name: 'Tokyo Standard Time', displayName: '(UTC+09:00) Osaka, Sapporo, Tokyo', bias: -540, iana: 'Asia/Tokyo' },
  { name: 'Korea Standard Time', displayName: '(UTC+09:00) Seoul', bias: -540, iana: 'Asia/Seoul' },
  { name: 'Cen. Australia Standard Time', displayName: '(UTC+09:30) Adelaide', bias: -570, iana: 'Australia/Adelaide' },
  { name: 'AUS Eastern Standard Time', displayName: '(UTC+10:00) Canberra, Melbourne, Sydney', bias: -600, iana: 'Australia/Sydney' },
  { name: 'E. Australia Standard Time', displayName: '(UTC+10:00) Brisbane', bias: -600, iana: 'Australia/Brisbane' },
  { name: 'Central Pacific Standard Time', displayName: '(UTC+11:00) Solomon Is., New Caledonia', bias: -660, iana: 'Pacific/Guadalcanal' },
  { name: 'New Zealand Standard Time', displayName: '(UTC+12:00) Auckland, Wellington', bias: -720, iana: 'Pacific/Auckland' },
  { name: 'Tonga Standard Time', displayName: '(UTC+13:00) Nuku\'alofa', bias: -780, iana: 'Pacific/Tongatapu' },
];

class SystemServices {
  constructor() {
    this.prevCpuTimes = this.sampleRawCpuTimes();
    this.cachedCpuUsage = this.prevCpuTimes.map((c) => ({
      name: c.model,
      usagePercentage: 0,
    }));
    this.cachedAvailableMemMB = Math.round(os.freemem() / (1024 * 1024));
    this.cachedPower = {
      batteryStatus: 1,
      batteryCapacityTotal: 100,
      batteryPercentRemaining: 100,
      batteryCapacityRemaining: 100,
      isPowerLineConnected: true,
      isBatteryCharging: false,
    };

    this.startSamplers();
  }

  sampleRawCpuTimes() {
    return os.cpus().map((c) => {
      const t = c.times;
      const idle = t.idle || 0;
      const total = (t.user || 0) + (t.nice || 0) + (t.sys || 0) + (t.irq || 0) + idle;
      return { model: c.model || 'CPU', idle, total };
    });
  }

  updateCpuSample() {
    const now = this.sampleRawCpuTimes();
    const out = [];
    for (let i = 0; i < now.length; i++) {
      const cur = now[i];
      const prev = this.prevCpuTimes[i] || cur;
      const totalDiff = cur.total - prev.total;
      const idleDiff = cur.idle - prev.idle;
      const pct =
        totalDiff > 0
          ? Math.max(0, Math.min(100, ((totalDiff - idleDiff) / totalDiff) * 100))
          : (this.cachedCpuUsage[i]?.usagePercentage || 0);
      out.push({
        name: cur.model,
        usagePercentage: Number(pct.toFixed(1)),
      });
    }
    this.prevCpuTimes = now;
    this.cachedCpuUsage = out;
  }

  updateMemorySample() {
    if (process.platform === 'linux') {
      try {
        const meminfo = fs.readFileSync('/proc/meminfo', 'utf8');
        const m = meminfo.match(/^MemAvailable:\s+(\d+)\s+kB/m);
        if (m) {
          this.cachedAvailableMemMB = Math.round(parseInt(m[1], 10) / 1024);
          return;
        }
      } catch {
        // fallback below
      }
    } else if (process.platform === 'darwin') {
      execFile('vm_stat', [], (err, stdout) => {
        if (!err && stdout) {
          const pageMatch = stdout.match(/page size of (\d+) bytes/);
          const pageSize = pageMatch ? parseInt(pageMatch[1], 10) : 4096;
          const free = parseInt((stdout.match(/Pages free:\s+(\d+)/) || [, 0])[1], 10);
          const inactive = parseInt((stdout.match(/Pages inactive:\s+(\d+)/) || [, 0])[1], 10);
          const purgeable = parseInt((stdout.match(/Pages purgeable:\s+(\d+)/) || [, 0])[1], 10);
          const availBytes = (free + inactive + purgeable) * pageSize;
          if (availBytes > 0) {
            this.cachedAvailableMemMB = Math.round(availBytes / (1024 * 1024));
            return;
          }
        }
        this.cachedAvailableMemMB = Math.round(os.freemem() / (1024 * 1024));
      });
      return;
    }
    this.cachedAvailableMemMB = Math.round(os.freemem() / (1024 * 1024));
  }

  updatePowerSample() {
    if (process.platform === 'linux') {
      try {
        const psDir = '/sys/class/power_supply';
        if (fs.existsSync(psDir)) {
          const entries = fs.readdirSync(psDir);
          const bat = entries.find((e) => /^BAT/i.test(e));
          if (bat) {
            const cap = parseInt(fs.readFileSync(path.join(psDir, bat, 'capacity'), 'utf8').trim(), 10);
            const st = fs.readFileSync(path.join(psDir, bat, 'status'), 'utf8').trim().toLowerCase();
            this.cachedPower = {
              batteryStatus: st === 'charging' ? 6 : 1,
              batteryCapacityTotal: 100,
              batteryPercentRemaining: Number.isFinite(cap) ? cap : 100,
              batteryCapacityRemaining: Number.isFinite(cap) ? cap : 100,
              isPowerLineConnected: st === 'charging' || st === 'full',
              isBatteryCharging: st === 'charging',
            };
          }
        }
      } catch {
        // ignore
      }
    } else if (process.platform === 'darwin') {
      execFile('pmset', ['-g', 'batt'], (err, stdout) => {
        if (!err && stdout) {
          const pctM = stdout.match(/(\d+)%/);
          const onAc = /AC Power/i.test(stdout);
          const charging = /\bcharging;/i.test(stdout);
          const pct = pctM ? parseInt(pctM[1], 10) : 100;
          this.cachedPower = {
            batteryStatus: charging ? 6 : 1,
            batteryCapacityTotal: 100,
            batteryPercentRemaining: pct,
            batteryCapacityRemaining: pct,
            isPowerLineConnected: onAc,
            isBatteryCharging: charging,
          };
        }
      });
    }
  }

  startSamplers() {
    this.cpuTimer = setInterval(() => {
      this.updateCpuSample();
      this.updateMemorySample();
    }, 900);
    this.powerTimer = setInterval(() => this.updatePowerSample(), 15000);
    setTimeout(() => {
      this.updateCpuSample();
      this.updateMemorySample();
      this.updatePowerSample();
    }, 150);
  }

  stop() {
    if (this.cpuTimer) clearInterval(this.cpuTimer);
    if (this.powerTimer) clearInterval(this.powerTimer);
  }

  getMachineInfo() {
    const totalMemMB = Math.round(os.totalmem() / (1024 * 1024));
    return {
      totalMemory: totalMemMB,
      availableMemory: Math.min(totalMemMB, Math.max(0, this.cachedAvailableMemMB)),
      processorArchitecture: process.arch,
      cpus: this.cachedCpuUsage,
      powerStatus: this.cachedPower,
    };
  }

  getTimeZonesData() {
    const hostIana = Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
    const hostOffsetMin = -new Date().getTimezoneOffset(); // +330 for IST, -480 for PST
    const hostBias = -hostOffsetMin;

    const zones = WIN_TIMEZONES.map((z) => ({
      name: z.name,
      displayName: z.displayName,
      standardDisplayName: z.displayName,
      DSTDisplayName: z.displayName,
      bias: z.bias,
      standardBias: 0,
      DSTBias: -60,
      ianaZone: z.iana,
    }));

    let currentIdx = zones.findIndex(
      (z) => z.ianaZone.toLowerCase() === hostIana.toLowerCase()
    );
    if (currentIdx === -1) {
      // Try matching by current standard bias
      const altName = `(UTC${hostOffsetMin >= 0 ? '+' : '-'}${String(Math.floor(Math.abs(hostOffsetMin) / 60)).padStart(2, '0')}:${String(Math.abs(hostOffsetMin) % 60).padStart(2, '0')}) ${hostIana}`;
      const matchBias = zones.findIndex((z) => z.bias === hostBias);
      if (matchBias >= 0) {
        currentIdx = matchBias;
      } else {
        zones.push({
          name: hostIana,
          displayName: altName,
          standardDisplayName: altName,
          DSTDisplayName: altName,
          bias: hostBias,
          standardBias: 0,
          DSTBias: -60,
          ianaZone: hostIana,
        });
        currentIdx = zones.length - 1;
      }
    }

    return {
      zones,
      currentZone: zones[currentIdx],
    };
  }

  getLocalTimeString(ianaOrBias) {
    const now = new Date();
    let timeZone = 'UTC';
    if (typeof ianaOrBias === 'string' && ianaOrBias) {
      timeZone = ianaOrBias;
    } else if (ianaOrBias && typeof ianaOrBias === 'object') {
      timeZone = ianaOrBias.ianaZone || 'UTC';
    }
    try {
      const dtf = new Intl.DateTimeFormat('en-US', {
        timeZone,
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hourCycle: 'h23',
      });
      const parts = {};
      for (const p of dtf.formatToParts(now)) {
        parts[p.type] = p.value;
      }
      // Standard sortable local wall-clock format parseable by V8 new Date(...) without timezone shift
      return `${parts.year}/${parts.month}/${parts.day} ${parts.hour}:${parts.minute}:${parts.second}`;
    } catch {
      const bias = Number(ianaOrBias?.bias || 0);
      const shifted = new Date(now.getTime() - bias * 60000);
      const pad = (n) => String(n).padStart(2, '0');
      return `${shifted.getUTCFullYear()}/${pad(shifted.getUTCMonth() + 1)}/${pad(shifted.getUTCDate())} ${pad(shifted.getUTCHours())}:${pad(shifted.getUTCMinutes())}:${pad(shifted.getUTCSeconds())}`;
    }
  }

  getEnvironmentVar(name) {
    const key = String(name || '').toLowerCase();
    if (key === 'public') {
      if (process.platform === 'win32' && process.env.PUBLIC) {
        return process.env.PUBLIC;
      }
      if (process.env.HOME) return process.env.HOME;
    }
    if (process.env[name]) return process.env[name];
    const matchKey = Object.keys(process.env).find((k) => k.toLowerCase() === key);
    return matchKey ? process.env[matchKey] : '';
  }

  resolveKnownFolder(nameOrGuid) {
    const k = String(nameOrGuid || '').toLowerCase();
    if (
      k === 'pictures' ||
      k === 'mypictures' ||
      k === '{33e28130-4e1e-4676-835a-98395c3bc3bb}' ||
      k === '{a990ae9f-a03b-4e80-94bc-9912d7504104}'
    ) {
      return app.getPath('pictures');
    }
    if (k === 'documents' || k === 'mydocuments') return app.getPath('documents');
    if (k === 'desktop') return app.getPath('desktop');
    if (k === 'music' || k === 'mymusic') return app.getPath('music');
    if (k === 'videos' || k === 'myvideos' || k === 'recordedtv') return app.getPath('videos');
    if (k === 'downloads') return app.getPath('downloads');
    if (k === 'profile' || k === 'home') return app.getPath('home');
    return app.getPath('pictures');
  }

  inspectShellItem(targetPath) {
    if (!targetPath) return null;
    try {
      if (!fs.existsSync(targetPath)) return null;
      const stat = fs.statSync(targetPath);
      const isDir = stat.isDirectory();
      return {
        path: targetPath,
        name: path.basename(targetPath),
        isFolder: isDir,
        isLink: false,
        isFileSystem: true,
        modifyDate: stat.mtime.toISOString(),
        size: stat.size,
        type: isDir ? 'File folder' : path.extname(targetPath).slice(1).toUpperCase() || 'File',
      };
    } catch {
      return null;
    }
  }

  listDirectoryItems(dirPath) {
    try {
      if (!dirPath || !fs.existsSync(dirPath)) return [];
      const entries = fs.readdirSync(dirPath, { withFileTypes: true });
      const items = [];
      for (const e of entries) {
        if (e.name.startsWith('.')) continue;
        const full = path.join(dirPath, e.name);
        try {
          const stat = fs.statSync(full);
          const isDir = e.isDirectory();
          items.push({
            path: full,
            name: e.name,
            isFolder: isDir,
            isLink: false,
            isFileSystem: true,
            modifyDate: stat.mtime.toISOString(),
            size: stat.size,
            type: isDir ? 'File folder' : path.extname(e.name).slice(1).toUpperCase() || 'File',
          });
        } catch {
          // skip unreadable entries
        }
        if (items.length >= 400) break;
      }
      return items;
    } catch {
      return [];
    }
  }

  chooseFolder(parentWin, title) {
    const res = dialog.showOpenDialogSync(parentWin || undefined, {
      title: title || 'Select Folder',
      properties: ['openDirectory'],
    });
    if (!res || res.length === 0) return null;
    return this.inspectShellItem(res[0]);
  }

  chooseFile(parentWin, forOpen, filterStr, initDir, title) {
    if (forOpen) {
      const res = dialog.showOpenDialogSync(parentWin || undefined, {
        title: title || 'Select File',
        defaultPath: initDir || undefined,
        properties: ['openFile'],
      });
      if (!res || res.length === 0) return null;
      return this.inspectShellItem(res[0]);
    }
    const res = dialog.showSaveDialogSync(parentWin || undefined, {
      title: title || 'Save File',
      defaultPath: initDir || undefined,
    });
    if (!res) return null;
    return { path: res, name: path.basename(res), isFolder: false, isLink: false, isFileSystem: true };
  }

  executeTarget(file, args, dir) {
    const str = String(file || '').trim();
    if (!str) return false;
    if (/^https?:\/\//i.test(str) || /^mailto:/i.test(str)) {
      shell.openExternal(str).catch(() => {});
      return true;
    }
    if (fs.existsSync(str)) {
      shell.openPath(str).catch(() => {});
      return true;
    }
    return false;
  }
}

module.exports = { SystemServices, WIN_TIMEZONES };
