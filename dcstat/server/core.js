'use strict';
/**
 * 数据层：上游抓取、快照存储、保留期滚动、匿名用户去标识、引擎事件。
 *
 * 只依赖 Node 内置模块；server.js 与 tools/dc.js 都通过 configure() 拿到同一
 * 份配置后复用这里的逻辑。读接口（server.js）只读不写；所有会改数据的操作
 * （清空 / 记录点 / 纵轴分界 / 强制采样）只在 CLI 里调用。
 *
 * 隐私口径（WFSim #46 最终答复）：公开署名的贡献者可以长期保留；匿名贡献者
 * 只进全站合计 g，不写任何个人记录——匿名身份不跨天，服务端也不做跨天拼接。
 * 「公开署名」就是在贡献榜上显示了名字，不需要第二个授权开关。
 */

const https = require('https');
const fs = require('fs');
const path = require('path');

const DEFAULT_KEEP_DAYS = 400;  // 快照（含逐人积分）的默认保留天数，过期滚动删除
const FINE_RAW_DAYS = 7;        // 7 天内保持采样密度
const HOURLY_DAYS = 90;         // 7~90 天按小时抽稀
const COARSE_MS = 6 * 3600e3;   // 更早按 6 小时抽稀
const DUP_HEARTBEAT_MS = 6 * 3600e3;
const CACHE_MS = 20e3;

const cfgDefaults = {
    dataFile: path.join(__dirname, 'data', 'dc-data.json'),
    logFile: path.join(__dirname, 'data', 'server.log'),
    upstream: 'https://cdn.wfsim.app/stats/contributors.json',
    engineUrl: 'https://wfsim.app/release.json',
    engineReleasesUrl: 'https://api.github.com/repos/superexboom/simfleet/releases?per_page=40',
    sampleMs: 60 * 60 * 1000,
    enginePollMs: 5 * 60 * 1000,
    engineEnabled: false,
    demo: false
};

let cfg = Object.assign({}, cfgDefaults);

function configure(next) {
    cfg = Object.assign({}, cfg, next || {});
    return cfg;
}

function config() { return cfg; }

/** 当前保留天数：配置里的 keepDays，缺省 400 天 */
function keepDays() {
    return Math.max(1, Math.round(Number(cfg.keepDays) || DEFAULT_KEEP_DAYS));
}

// ---------------------------------------------------------------- 日志

function log(...args) {
    const line = new Date().toISOString() + ' ' + args.map(a => (typeof a === 'string' ? a : JSON.stringify(a))).join(' ');
    console.log(line);
    try {
        const dir = path.dirname(cfg.logFile);
        fs.mkdirSync(dir, { recursive: true });
        if (fs.existsSync(cfg.logFile) && fs.statSync(cfg.logFile).size > 4 * 1024 * 1024) {
            fs.renameSync(cfg.logFile, cfg.logFile + '.1');
        }
        fs.appendFileSync(cfg.logFile, line + '\n');
    } catch (e) { /* 日志失败不影响主流程 */ }
}

// ---------------------------------------------------------------- 状态

function emptyState() {
    return {
        v: 4,
        nextId: 0,
        idMap: {},          // 上游 key -> 稳定整数 id
        profiles: {},       // 上游 profile -> 稳定整数 id（改名 / key 每日轮换都不会断）
        names: {},          // id -> 用户名（导出 v2 的 names 表；导入时以文件为准）
        leftmarks: {},      // 记录点（左界）：slot('rate|total' 等) -> 时间戳
        leftmarksAt: 0,
        logline: null,      // 增速纵轴「线性/对数」分界（分/分钟）
        loglineAt: 0,
        entries: [],        // 快照数组，按 t 升序
        engineEvents: [],
        engineInfo: null,
        engineUpdatedAt: 0,
        lastSampleAt: 0,
        lastError: null,
        upstreamAt: null,
        upstreamDay: null,
        createdAt: Date.now()
    };
}

const state = emptyState();

/**
 * 上游偶尔会返回「整张榜分数全是 0」的坏快照（站点故障产物），
 * 画出来是一条贴底的假线，而且会把增速 / 相对增速的窗口算歪，所以直接丢弃。
 */
function isZeroSnapshot(p) {
    if (!Array.isArray(p) || !p.length) return false;
    for (const v of p) if (Number(v) > 0) return false;
    return true;
}

function sanitizeEngineEvents(events) {
    const list = Array.isArray(events) ? events : [];
    const nativeFirst = Object.create(null);
    for (const e of list) {
        if (!e || e.kind !== 'native' || !e.engine) continue;
        if (nativeFirst[e.engine] == null || e.t < nativeFirst[e.engine]) nativeFirst[e.engine] = e.t;
    }
    // native 已经先于该 upstream 事件发布时，这条 upstream 只是重启后的补记噪声
    return list.filter(e => !(e && e.kind === 'upstream' && e.engine &&
        nativeFirst[e.engine] != null && e.t > nativeFirst[e.engine]));
}

function loadState() {
    try {
        if (!fs.existsSync(cfg.dataFile)) return state;
        const raw = JSON.parse(fs.readFileSync(cfg.dataFile, 'utf8'));
        if (!raw || !Array.isArray(raw.entries)) return state;
        // v3 把每个匿名用户当独立成员存进快照（跨天可拼接），v4 起匿名不再进个人
        // 记录。旧存档按隐私口径不可继续使用，服务从空历史重新开始积累。
        if (Number(raw.v) !== 4) {
            log('[load] 旧版存档（v' + (raw.v || '?') + '）含跨天匿名记录，已忽略；历史从 0 开始');
            return state;
        }
        const before = raw.entries.length;
        state.entries = raw.entries.filter(e => e && typeof e.t === 'number' && Array.isArray(e.p) && !isZeroSnapshot(e.p));
        if (before !== state.entries.length) log('[load] 丢弃全 0 坏快照 ' + (before - state.entries.length) + ' 条');
        const loadedEngineEvents = Array.isArray(raw.engineEvents) ? raw.engineEvents.filter(e => e && e.id && typeof e.t === 'number') : [];
        state.engineEvents = sanitizeEngineEvents(loadedEngineEvents);
        if (loadedEngineEvents.length !== state.engineEvents.length) {
            log('[engine] 清理 ' + (loadedEngineEvents.length - state.engineEvents.length) + ' 条 native 已发布后的 upstream 补记');
        }
        state.engineInfo = raw.engineInfo && typeof raw.engineInfo === 'object' ? raw.engineInfo : null;
        state.engineUpdatedAt = Number(raw.engineUpdatedAt) || 0;
        state.idMap = raw.idMap && typeof raw.idMap === 'object' ? raw.idMap : {};
        state.profiles = raw.profiles && typeof raw.profiles === 'object' ? raw.profiles : {};
        state.names = raw.names && typeof raw.names === 'object' ? raw.names : {};
        state.leftmarks = raw.leftmarks && typeof raw.leftmarks === 'object' ? raw.leftmarks : {};
        state.leftmarksAt = Number(raw.leftmarksAt) || 0;
        state.logline = (raw.logline === 0 || (typeof raw.logline === 'number' && raw.logline > 0)) ? Number(raw.logline) : null;
        state.loglineAt = Number(raw.loglineAt) || 0;
        state.nextId = Math.max(Number(raw.nextId) || 0, ...state.entries.flatMap(e => (e.i || [])).filter(n => typeof n === 'number').map(n => n + 1), 0);
        state.lastSampleAt = Number(raw.lastSampleAt) || 0;
        state.upstreamAt = raw.upstreamAt || null;
        state.upstreamDay = raw.upstreamDay || null;
        state.lastError = raw.lastError || null;
        log('[load] 已载入历史 ' + state.entries.length + ' 条，id 水位 ' + state.nextId);
    } catch (e) {
        log('[load] 读取数据失败：' + e.message);
    }
    return state;
}

let saveTimer = null;
function save(now = false) {
    if (cfg.demo) return; // demo 只读：不覆盖随仓库发布的样本
    if (saveTimer && !now) return;
    if (!now) {
        saveTimer = setTimeout(() => { saveTimer = null; save(true); }, 800);
        return;
    }
    try {
        fs.mkdirSync(path.dirname(cfg.dataFile), { recursive: true });
        const payload = JSON.stringify({
            v: state.v,
            nextId: state.nextId,
            idMap: state.idMap,
            profiles: state.profiles,
            names: state.names,
            leftmarks: state.leftmarks,
            leftmarksAt: state.leftmarksAt || 0,
            logline: state.logline,
            loglineAt: state.loglineAt || 0,
            entries: state.entries,
            engineEvents: state.engineEvents,
            engineInfo: state.engineInfo,
            engineUpdatedAt: state.engineUpdatedAt,
            lastSampleAt: state.lastSampleAt,
            upstreamAt: state.upstreamAt,
            upstreamDay: state.upstreamDay,
            lastError: state.lastError
        });
        const tmp = cfg.dataFile + '.tmp';
        fs.writeFileSync(tmp, payload, 'utf8');
        fs.renameSync(tmp, cfg.dataFile);
    } catch (e) {
        log('[save] 写盘失败：' + e.message);
    }
}

// ---------------------------------------------------------------- 上游

function fetchJson(url, timeoutMs = 20000) {
    return new Promise((resolve, reject) => {
        let settled = false;
        let hard = null;
        const finish = (fn, value) => {
            if (settled) return;
            settled = true;
            if (hard) clearTimeout(hard);
            fn(value);
        };
        // 总时长兜底：GitHub 的 releases 可能不紧不慢地吐数据，socket idle timeout 不一定能打断
        hard = setTimeout(() => {
            try { req.destroy(); } catch (e) { /* ignore */ }
            finish(reject, new Error('上游请求超时（总时长）'));
        }, timeoutMs + 2000);
        const req = https.get(url, {
            headers: {
                'user-agent': 'Mozilla/5.0 (compatible; dc-wfsim-stats/1.0)',
                'accept': 'application/json,text/plain,*/*',
                'cache-control': 'no-cache'
            },
            timeout: timeoutMs
        }, res => {
            if (res.statusCode !== 200) {
                res.resume();
                return finish(reject, new Error('上游返回 HTTP ' + res.statusCode));
            }
            const chunks = [];
            res.on('data', c => chunks.push(c));
            res.on('end', () => {
                try { finish(resolve, JSON.parse(Buffer.concat(chunks).toString('utf8'))); }
                catch (e) { finish(reject, new Error('上游响应不是合法 JSON：' + e.message)); }
            });
        });
        req.on('timeout', () => {
            req.destroy();
            finish(reject, new Error('上游请求超时'));
        });
        req.on('error', e => finish(reject, e));
    });
}

let upCache = { at: 0, json: null };
async function getUpstream(force) {
    if (!force && upCache.json && Date.now() - upCache.at < CACHE_MS) return upCache.json;
    const json = await fetchJson(cfg.upstream);
    upCache = { at: Date.now(), json };
    return json;
}

/**
 * 上游一次抓取拆成两部分：
 *   - 公开署名的贡献者（上游给了名字）：进快照，按 profile 或 key 认领，长期保留；
 *   - 匿名贡献者（上游 name 为 null）：只累进全站合计 g（总 / 周 / 月），
 *     不保留任何个人轨迹，也不跨天拼接。
 */
function buildSnapshot(json) {
    const all = (json && json.rankings && json.rankings.all) || [];
    if (!Array.isArray(all) || !all.length) throw new Error('上游数据不完整（rankings.all 为空）');
    const rankMapOf = list => {
        const out = Object.create(null);
        if (!Array.isArray(list)) return out;
        for (let i = 0; i < list.length; i++) {
            const c = list[i];
            if (c && c.key != null) out[String(c.key)] = i + 1;
        }
        return out;
    };
    const rankings = (json && json.rankings) || {};
    const rankAll = rankMapOf(rankings.all);
    const rankWeek = rankMapOf(rankings.week);
    const rankRecent = rankMapOf(rankings.recent);

    const seen = Object.create(null);
    const people = [];
    for (const c of all) {
        if (!c || c.key == null) continue;
        const key = String(c.key);
        if (seen[key]) continue;
        seen[key] = 1;
        const publicName = typeof c.name === 'string' && !!c.name.trim();
        people.push({
            key,
            name: publicName ? c.name.trim() : '',
            publicName,
            profile: c.profile ? String(c.profile) : null,
            pts: Number(c.points) || 0,
            week: Number(c.week) || 0,
            recent: Number(c.recent) || 0,
            rankAll: rankAll[key] || null,
            rankWeek: rankWeek[key] || null,
            rankRecent: rankRecent[key] || null
        });
    }

    const g = { t: 0, w: 0, r: 0 };
    for (const p of people) { g.t += p.pts; g.w += p.week; g.r += p.recent; }

    const named = people.filter(p => p.publicName).sort((a, b) => b.pts - a.pts);
    // people 含匿名行：reconcileNamed 靠它发现「已记录的人转为匿名」，否则转匿名不会撤回。
    return { members: named, people, g, at: json.at || null, day: json.day || null };
}

// ---------------------------------------------------------------- 快照记录

const utcDay = t => new Date(t).toISOString().slice(0, 10);

function arraysEqual(a, b) {
    if (!a || !b || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
    return true;
}

function pointsEqual(a, b) {
    if (!a || !b || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
        const x = a[i], y = b[i];
        if (x == null && y == null) continue;
        if (x !== y) return false;
    }
    return true;
}

/** 清榜时刻（本地时间：周一 08:00 / 每月 1 日 08:00） */
function resetTimes(nowMs) {
    const d = new Date(nowMs);
    const week = new Date(d);
    week.setHours(8, 0, 0, 0);
    const dow = week.getDay();
    week.setDate(week.getDate() - (dow === 0 ? 6 : dow - 1));
    let weekT = week.getTime();
    if (nowMs < weekT) weekT -= 7 * 86400e3;

    const month = new Date(d);
    month.setHours(8, 0, 0, 0);
    month.setDate(1);
    let monthT = month.getTime();
    if (nowMs < monthT) {
        month.setMonth(month.getMonth() - 1);
        monthT = month.getTime();
    }
    return { weekT, monthT };
}

function detectResets(last, members, now) {
    const { weekT, monthT } = resetTimes(now);
    let dropped = 0;
    let isWeekCrossed = false, isMonthCrossed = false;
    let weekVerified = false, monthVerified = false;
    let weekHadData = false, monthHadData = false;

    if (last && Array.isArray(last.p) && Array.isArray(last.i) && last.i.length) {
        isWeekCrossed = last.t < weekT && now >= weekT;
        isMonthCrossed = last.t < monthT && now >= monthT;
        // 按 id 对齐上一条快照：成员按分数排序后名次会互换，位置下标不再代表同一个人
        const prev = new Map();
        for (let k = 0; k < last.i.length; k++) {
            prev.set(last.i[k], {
                p: last.p[k],
                w: last.w ? last.w[k] : null,
                r: last.r ? last.r[k] : null
            });
        }
        for (const m of members) {
            const id = state.idMap[m.key];
            if (typeof id !== 'number' || !prev.has(id)) continue;
            const old = prev.get(id);
            if (m.pts < old.p) dropped++;
            if (old.w != null) {
                weekHadData = true;
                if (isWeekCrossed && old.w > 1000 && m.week < old.w * 0.5) weekVerified = true;
            }
            if (old.r != null) {
                monthHadData = true;
                if (isMonthCrossed && old.r > 1000 && m.recent < old.r * 0.5) monthVerified = true;
            }
        }
    }
    return {
        dropped,
        clearWeek: weekVerified || (isWeekCrossed && !weekHadData),
        clearMonth: monthVerified || (isMonthCrossed && !monthHadData)
    };
}

/**
 * 给快照成员分配稳定 id。
 * 已知 key 直接用 map 里的 id；未知 key 先尝试按「分数最接近上一条快照里的成员」继承旧 id，
 * 这样导入历史之后，服务端继续采样时能跟历史里的 id 接上（个人历史不串人）。
 */
function allocateIds(top, lastEntry) {
    const out = new Array(top.length).fill(null);
    const used = Object.create(null);

    // 第一轮：profile 已知的人先认领 id。上游 profile 是稳定的用户 id，
    //   改名、key 每日轮换都不变，比「名字 / 分数接近」可靠得多。
    for (let j = 0; j < top.length; j++) {
        const pf = top[j].profile ? ('p:' + top[j].profile) : null;
        if (!pf) continue;
        const known = state.profiles[pf];
        if (typeof known === 'number' && used[known] == null) {
            out[j] = known;
            used[known] = 1;
        }
    }

    // 第二轮：已知 key 沿用原 id，其余发新 id；绝不按「分数接近」去猜身份
    for (let j = 0; j < top.length; j++) {
        if (out[j] != null) continue;
        const person = top[j];
        let id = state.idMap[person.key];
        if (id != null && used[id] != null) id = null;   // 已被别的 profile 认领，改走分数继承
        // dc: 不再用「分数最接近」去认人。分数相邻的两个人（比如都冻结在同一个分数上）
        //     会被张冠李戴，2026-12-02 00:01 那次 16 ↔ 111 互换就是这么来的。
        //     现在只认 profile（稳定用户 id）和 key，都没有就发新 id。
        if (id == null || used[id] != null) id = state.nextId++;
        used[id] = 1;
        out[j] = id;
    }

    // 第三轮：写回 key / profile / 用户名映射
    for (let j = 0; j < top.length; j++) {
        const person = top[j];
        const id = out[j];
        state.idMap[person.key] = id;
        if (person.profile) state.profiles['p:' + person.profile] = id;
        if (person.name) state.names[id] = person.name;
    }
    return out;
}

/**
 * 撤回检查：转匿名或删号的人在上游表现为「不再具名」，下一次采样就停记并清掉
 * 这个人的名字、认人表、快照里的逐人点（个人历史都藏在快照里，没有单独的曲线表）。
 */
function reconcileNamed(people) {
    const presentP = Object.create(null);
    const presentN = Object.create(null);
    const activeIds = new Set();
    for (const p of people) {
        if (!p || !p.publicName) continue;
        if (p.profile) presentP[p.profile] = 1;
        if (p.name) presentN[p.name.trim()] = 1;
        let id = p.profile ? state.profiles['p:' + p.profile] : undefined;
        if (id == null) id = state.idMap[p.key];
        if (id != null) activeIds.add(Number(id));
    }
    for (const k of Object.keys(state.names)) {
        const id = Number(k);
        if (!activeIds.has(id) && presentN[state.names[k]]) activeIds.add(id);
    }
    const known = new Set();
    for (const id of Object.values(state.profiles)) if (id != null) known.add(Number(id));
    for (const id of Object.values(state.idMap)) if (id != null) known.add(Number(id));
    for (const k of Object.keys(state.names)) known.add(Number(k));
    let withdrawn = 0;
    for (const id of known) {
        if (activeIds.has(id)) continue;
        purgePerson(id);
        withdrawn++;
    }
    if (withdrawn) log('[withdraw] 撤回 ' + withdrawn + ' 人的个人历史（上游已不具名），对应历史已清除');
    return withdrawn;
}

/**
 * 撤回一个人：名字、快照里的逐人点、认人表一起清掉。
 * 已经汇总进全站合计 g 的数字不动（#46 明确不要求回改）。
 */
function purgePerson(id) {
    if (id == null || !isFinite(id)) return;
    for (const e of state.entries) {
        if (!Array.isArray(e.i) || e.i.indexOf(id) < 0) continue;
        const drop = e.i.map((v, k) => (v === id ? k : -1)).filter(k => k >= 0);
        for (const f of ['p', 'w', 'r', 'i', 'ra', 'rw', 'rm']) {
            if (!Array.isArray(e[f])) continue;
            e[f] = e[f].filter((_, k) => drop.indexOf(k) < 0);
        }
    }
    delete state.names[id];
    for (const k of Object.keys(state.idMap)) if (state.idMap[k] === id) delete state.idMap[k];
    for (const k of Object.keys(state.profiles)) if (state.profiles[k] === id) delete state.profiles[k];
}

/** 用一次上游快照更新历史；返回 {added, updated} */
function recordSnapshot(snap, opts = {}) {
    const now = opts.t || Date.now();
    const members = snap.members || snap.top || [];
    // 只记录公开署名的用户；匿名用户天然无法跨天对应，其数据只进入当次合计，
    // 不落个人轨迹。
    const recorded = members.filter(m => m && m.publicName);
    const p = recorded.map(r => r.pts);
    const w = recorded.map(r => r.week);
    const r = recorded.map(r => r.recent);
    const ra = recorded.map(r => (r.rankAll == null ? null : r.rankAll));
    const rw = recorded.map(r => (r.rankWeek == null ? null : r.rankWeek));
    const rm = recorded.map(r => (r.rankRecent == null ? null : r.rankRecent));
    if (!recorded.length) log('[sample] 没有允许记录的公开用户，本次快照只保留合计');
    const last = state.entries[state.entries.length - 1];

    const withdrawn = snap.people ? reconcileNamed(snap.people) : 0;

    if (snap.g ? snap.g.t === 0 : isZeroSnapshot(p)) {
        log('[sample] 上游返回全 0 榜单（疑似站点故障），本次快照丢弃');
        state.lastError = '上游返回全 0 榜单，已丢弃';
        save();
        return { added: false, updated: false, skipped: 'zero', withdrawn };
    }

    const sameTop = last && Array.isArray(last.p) && last.p.length === p.length && pointsEqual(last.p, p);

    if (sameTop && !opts.forceNew && now - last.t < DUP_HEARTBEAT_MS) {
        // 上游还没刷新：不新增快照，只把周榜/月榜/全站字段就地更新
        let dirty = false;
        if (!arraysEqual(last.w, w)) { last.w = w; dirty = true; }
        if (!arraysEqual(last.r, r)) { last.r = r; dirty = true; }
        if (!arraysEqual(last.ra, ra)) { last.ra = ra; dirty = true; }
        if (!arraysEqual(last.rw, rw)) { last.rw = rw; dirty = true; }
        if (!arraysEqual(last.rm, rm)) { last.rm = rm; dirty = true; }
        if (snap.g) {
            const ng = { t: snap.g.t, w: snap.g.w, r: snap.g.r };
            if (!last.g || last.g.t !== ng.t || last.g.w !== ng.w || last.g.r !== ng.r) { last.g = ng; dirty = true; }
        }
        if (dirty || withdrawn) save();
        return { added: false, updated: dirty, withdrawn };
    }

    const resets = detectResets(last, recorded, now);
    const ids = allocateIds(recorded, last);

    const entry = { t: now, p, w, r, i: ids, ra, rw, rm };
    if (snap.g) entry.g = { t: snap.g.t, w: snap.g.w, r: snap.g.r };
    if (resets.dropped > 2) entry.x = 1;
    if (resets.clearWeek) entry.xw = 1;
    if (resets.clearMonth) entry.xr = 1;
    if (last && last.t && utcDay(last.t) !== utcDay(now)) entry.nf = 1;

    state.entries.push(entry);
    state.lastSampleAt = now;
    state.upstreamAt = snap.at;
    state.upstreamDay = snap.day;
    state.lastError = null;
    compact();
    save();
    return { added: true, updated: false, withdrawn };
}

/** 保留期滚动删除：keepDays 窗口内的快照全部保留，不做抽稀分层 */
function compact() {
    const now = Date.now();
    const days = keepDays();
    const cut = now - days * 86400e3;
    const es = state.entries;
    const out = es.filter(e => e.t >= cut);
    if (out.length !== es.length) {
        state.entries = out;
        log('[compact] ' + days + ' 天滚动：删除 ' + (es.length - out.length) + ' 条，剩 ' + out.length);
    }
    thinOldEntries(now);
    pruneNames();
}

/** 90 天以前的快照按 6 小时抽稀，避免长期保留把存档撑成几百 MB */
function thinOldEntries(now) {
    const cut = now - HOURLY_DAYS * 86400e3;
    const es = state.entries;
    const kept = [];
    let bucket = null;
    let dropped = 0;
    for (const e of es) {
        if (e.t >= cut) { kept.push(e); continue; }
        const b = Math.floor(e.t / COARSE_MS);
        if (b === bucket) { kept[kept.length - 1] = e; dropped++; continue; }
        bucket = b;
        kept.push(e);
    }
    if (dropped) {
        state.entries = kept;
        log('[compact] 90 天前按 6 小时抽稀：合并 ' + dropped + ' 条，剩 ' + kept.length);
    }
}

/** 只取最近 days 天（0 / 非正数 = 全部） */
function entriesWithin(days) {
    const es = state.entries;
    if (!(days > 0)) return es;
    const cut = Date.now() - days * 86400e3;
    let i = 0;
    while (i < es.length && es[i].t < cut) i++;
    return es.slice(i);
}

/** 按采样间隔抽稀：同一个 stepMs 桶里只留最后一条（导出用） */
function thinByInterval(entries, stepMs) {
    const out = [];
    let bucket = null;
    for (let i = 0; i < entries.length; i++) {
        const b = Math.floor(entries[i].t / stepMs);
        if (b === bucket) { out[out.length - 1] = entries[i]; continue; }
        bucket = b;
        out.push(entries[i]);
    }
    return out;
}

/** 从 URL 取 days 参数：没传用 defaultDays，0 表示全部 */
function queryDays(query, defaultDays) {
    if (!query.has('days')) return defaultDays;
    const n = Number(query.get('days'));
    if (!isFinite(n) || n < 0) return defaultDays;
    return Math.min(keepDays(), Math.round(n));
}

/** names 只留「历史里出现过 / 当前映射还在用」的 id，避免无限膨胀 */
function pruneNames() {
    const keys = Object.keys(state.names);
    if (keys.length <= 1200) return;
    const alive = Object.create(null);
    for (const e of state.entries) for (const id of (e.i || [])) alive[id] = 1;
    for (const k of Object.keys(state.idMap)) alive[state.idMap[k]] = 1;
    let removed = 0;
    for (const id of keys) if (!alive[id]) { delete state.names[id]; removed++; }
    if (removed) log('[names] 剪枝 ' + removed + ' 条，剩 ' + Object.keys(state.names).length + ' 条');
}

async function sampleOnce(opts = {}) {
    const json = await getUpstream(true);
    const snap = buildSnapshot(json);
    return recordSnapshot(snap, opts);
}

// ---------------------------------------------------------------- 采样循环

let sampling = false;
let sampleTimer = null;
let lastAttemptAt = 0;
let started = false;

async function tickSample() {
    if (sampling) return;
    sampling = true;
    lastAttemptAt = Date.now();
    let nextDelay = cfg.sampleMs;
    try {
        const res = await sampleOnce();
        log('[sample] ' + (res.added ? '新增快照' : res.updated ? '上游未变，就地更新周/月/全站' : '上游未变，跳过') +
            '，历史 ' + state.entries.length + ' 条');
    } catch (e) {
        state.lastError = e.message;
        save();
        nextDelay = 60e3;   // 失败后 1 分钟重试，别干等 10 分钟
        log('[sample] 失败：' + e.message + '，60 秒后重试');
    } finally {
        sampling = false;
        clearTimeout(sampleTimer);
        sampleTimer = setTimeout(tickSample, nextDelay);
        if (sampleTimer.unref) sampleTimer.unref();
    }
}

function lastAttempt() { return lastAttemptAt || null; }

/** 最近一次成功从上游取到数据的时间；0 表示从未成功 */
function lastFeedAt() {
    return state.lastSampleAt || 0;
}

/** 上游多久没成功刷新就按「数据源失联」处理：至少 2 小时，或两个采样间隔 */
function feedStale(now = Date.now()) {
    const at = lastFeedAt();
    if (!at) return true;
    return now - at > Math.max(2 * cfg.sampleMs, 2 * 3600e3);
}

// ---------------------------------------------------------------- 计算引擎事件

/**
 * 两路数据源：
 *   1) wfsim.app/release.json —— 上游当前 engine/wasm/data，权威且轻量
 *   2) GitHub simfleet releases 的 engine-<12hex> —— native 构建是否已发布，带 exact published_at
 * 只把「native 发布」当精确时间点；上游换了但 native 还没发布时，按首次观察到的时间记一条回退事件。
 */
let engineTimer = null;
let engineBusy = false;

function engineDisabled() {
    return cfg.engineEnabled === false || !(Number(cfg.enginePollMs) > 0);
}

function shortEngine(id) { return String(id || '').slice(0, 12); }

function addEngineEvent(events, ev) {
    if (!ev || !ev.id || !isFinite(ev.t)) return false;
    if (events.some(x => x.id === ev.id)) return false;
    events.push(ev);
    return true;
}

async function fetchNativeReleases(engine) {
    let list = null;
    // 优先只查当前上游对应的精确 tag：比全量 releases 小得多，轮询时不会被 293KB 拖到超时
    if (engine && /^[0-9a-f]{12}$/i.test(String(engine))) {
        try {
            const one = await fetchJson('https://api.github.com/repos/superexboom/simfleet/releases/tags/engine-' +
                encodeURIComponent(engine), 15000);
            if (one && one.tag_name) list = [one];
        } catch (e) {
            if (/HTTP 404/.test(String(e && e.message))) {
                // 当前上游还没发布 native：不要为了一个不存在的 tag 去拉 293KB 全量列表
                log('[engine] 当前上游 ' + shortEngine(engine) + ' 的 native 尚未发布');
                if (state.engineEvents && state.engineEvents.length) list = [];
            } else {
                log('[engine] 精确 tag 查询失败，回退全量列表：' + (e && e.message));
            }
        }
    }
    if (!list) list = await fetchJson(cfg.engineReleasesUrl, 25000);
    if (!Array.isArray(list)) throw new Error('GitHub releases 不是数组');
    const out = [];
    for (const r of list) {
        if (!r || r.draft) continue;
        const m = /^engine-([0-9a-f]{12})$/i.exec(String(r.tag_name || ''));
        if (!m) continue;
        const t = Date.parse(r.published_at || r.created_at || '');
        if (!isFinite(t)) continue;
        out.push({
            id: 'native:engine-' + m[1],
            kind: 'native',
            engine: m[1],
            t,
            tag: r.tag_name,
            url: r.html_url || ''
        });
    }
    return out;
}

async function pollEngine() {
    if (cfg.demo || engineDisabled()) return;
    if (engineBusy) return;
    engineBusy = true;
    try {
        let rel = null, natives = null;
        try { rel = await fetchJson(cfg.engineUrl, 20000); } catch (e) { log('[engine] release.json 失败：' + e.message); }

        const now = Date.now();
        const prevEngine = state.engineInfo && state.engineInfo.upstream && state.engineInfo.upstream.engine;
        let changed = false;

        let up = null;
        if (rel && /^[0-9a-f]{12}$/i.test(String(rel.engine || ''))) {
            up = {
                engine: rel.engine,
                wasm: rel.wasm || null,
                data: rel.data || null,
                release: rel.release || null,
                commit: rel.commit || null,
                protocols: Array.isArray(rel.protocols_served) ? rel.protocols_served : null,
                seenAt: now
            };
        }

        // 拿到上游版本后再查 native：精确 tag 只需几 KB，避免全量 releases 超时
        try { natives = await fetchNativeReleases(up && up.engine); } catch (e) { log('[engine] GitHub releases 失败：' + e.message); }

        if (natives) {
            for (const ev of natives) {
                if (addEngineEvent(state.engineEvents, ev)) changed = true;
            }
        }

        const currentNative = up && natives ? (natives.find(x => x.engine === up.engine) || null) : null;
        // 只有 upstream 已切换且 native 尚未发布时才记「官方回退」；已发布 native 的引擎不补 upstream 噪声
        if (up && natives && !currentNative && prevEngine !== up.engine) {
            if (addEngineEvent(state.engineEvents, {
                id: 'upstream:' + up.engine,
                kind: 'upstream',
                engine: up.engine,
                t: now,
                wasm: up.wasm,
                data: up.data,
                release: up.release
            })) changed = true;
        }

        if (up || natives) {
            const sorted = state.engineEvents.slice().sort((a, b) => a.t - b.t);
            const cutoff = now - 400 * 86400e3;
            state.engineEvents = sorted.filter(e => e.t >= cutoff).slice(-600);
            const latestNative = state.engineEvents.filter(e => e.kind === 'native').slice(-1)[0] || null;
            state.engineInfo = {
                upstream: up,
                native: latestNative,
                fallback: up && natives ? !currentNative : null,
                nativeKnown: !!natives,
                checkedAt: now
            };
            state.engineUpdatedAt = now;
            changed = true;
        }

        if (changed) {
            save();
            const evs = state.engineEvents.filter(e => e.kind === 'native');
            log('[engine] 事件 ' + state.engineEvents.length + ' 条（native ' + evs.length + '），当前上游 ' +
                (up ? shortEngine(up.engine) : '?') + '，native 最新 ' +
                (state.engineInfo && state.engineInfo.native ? shortEngine(state.engineInfo.native.engine) : '无'));
        }
    } catch (e) {
        log('[engine] 检查失败：' + (e && e.message));
    } finally {
        engineBusy = false;
        clearTimeout(engineTimer);
        if (!engineDisabled()) {
            engineTimer = setTimeout(pollEngine, cfg.enginePollMs);
            if (engineTimer.unref) engineTimer.unref();
        }
    }
}

function engineOlderThan(ms) {
    return Date.now() - Number((state.engineInfo && state.engineInfo.checkedAt) || 0) > ms;
}

/** 启动后台循环；demo 模式不启动（只读样本，不碰上游、不写盘） */
function start() {
    if (started) return;
    started = true;
    if (cfg.demo) return;
    tickSample();
    if (!engineDisabled()) pollEngine();
}

// ---------------------------------------------------------------- 清空

function resetHistory() {
    const n = state.entries.length;
    state.entries = [];
    state.idMap = {};
    state.profiles = {};
    state.names = {};
    state.nextId = 0;
    state.lastSampleAt = 0;
    state.upstreamAt = null;
    state.upstreamDay = null;
    state.lastError = null;
    save(true);
    log('[reset] 已清空 ' + n + ' 条历史');
    return { cleared: n };
}

/** 记录点（左界）：CLI 写入，服务端只读 */
function setLeftmarks(marks, now = Date.now()) {
    state.leftmarks = marks;
    state.leftmarksAt = now;
    save(true);
    log('[leftmarks] 更新记录点 ' + Object.keys(marks).length + ' 条');
    return { marks: state.leftmarks, updatedAt: state.leftmarksAt };
}

/** 纵轴分界：CLI 写入，服务端只读 */
function setLogline(value, now = Date.now()) {
    state.logline = value;
    state.loglineAt = now;
    save(true);
    log('[logline] 更新纵轴分界 = ' + (value == null ? '关闭' : value));
    return { value: state.logline, updatedAt: state.loglineAt };
}

module.exports = {
    configure,
    config,
    state,
    loadState,
    save,
    log,
    getUpstream,
    buildSnapshot,
    recordSnapshot,
    compact,
    entriesWithin,
    thinByInterval,
    queryDays,
    sampleOnce,
    start,
    lastAttempt,
    pollEngine,
    engineDisabled,
    engineOlderThan,
    resetHistory,
    setLeftmarks,
    setLogline,
    utcDay,
    isZeroSnapshot,
    lastFeedAt,
    feedStale,
    keepDays
};
