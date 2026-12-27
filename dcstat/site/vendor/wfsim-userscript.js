// ==UserScript==
// @name         WFSim 贡献者积分统计
// @namespace    wfsim-diff
// @match        https://wfsim.app/contributors
// @run-at       document-idle
// @grant        GM_xmlhttpRequest
// @connect      cdn.wfsim.app
// @version      1.78
// @description  贡献者积分统计，包含增速、分差等维度。轮询官方接口https://cdn.wfsim.app/stats/contributors.json获取数据
// ==/UserScript==

// ================= 版本约定 =================
// 文件名保持不变（避免浏览器内容监听失效、以及被当成另一个脚本重复导入）；
// 版本号只维护 @version，每次改动递增 0.01。当前 @version: 1.78
// ============================================


// ================= 配置区 =================
var CONFIG = {
    MAX_POINTS: 2400,
    HARD_CAP: 3600,
    TOP_N: 20,                    // 记录前X名用户
    TOP_N_FULL: 2000,   // ★ 饼图专用：拉取完整榜单（接口最大 2000）
    MAX_LINES: 20,                // 积分/增速最多同屏 20 条
    RATE_HALF_MS: 10 * 60 * 1000,
    RATE_HALF_MAX_MS: 6 * 3600 * 1000,
    RATE_MIN_PTS: 3,
    RATE_STEP_CAP_PER_MIN: 2000,  // 非榜一「孤立」单段每分钟增量上限；邻段也高速时视为真实持续增速，保留
    DROP_THRESHOLD: 2,            // 多少人下降算「异常」
    RETRY_BASE_MS: 60000,         // 首次等待 1 分钟
    RETRY_MAX_MS: 30 * 60 * 1000, // 最长等 30 分钟
    RETRY_MAX_STREAK: 5,          // 连续异常超过这个次数就强制记录
    KEEP_DAYS: 0,
    MERGE_GAP_MS: 0,
    RECONNECT_TOLERANCE: 2000,
    RECONNECT_RANK_WEIGHT: 5000,
    DENSE_BEFORE_MIN: 2,
    DENSE_AFTER_MIN: 2,
    DENSE_INTERVAL_MS: 60 * 1000,

    // ★ 图像平滑配置：像素容差 = 绘图区高度 plotH 的比例（界面百分数：15 = 0.15 = 15% 的图高）
    //   默认由底部「图像平滑」总滑块按档位和当前选区长度派生；逐项改动后按单项值生效。
    //   曲线模式用它作为保边平滑的范围尺度；折线模式用它作为弦误差去抖预算（0 = 原始折线）。
    RATE_SMOOTH_TOLERANCE_PCT: 0.0,   // 数值容差已不参与显示，保留字段以兼容旧存档
    RATE_SMOOTH_TOLERANCE_PX: 0.0,   // 增速

    RATIO_SMOOTH_TOLERANCE_PCT: 0.0,
    RATIO_SMOOTH_TOLERANCE_PX: 0.10,  // 相对增速

    DIFF_SMOOTH_TOLERANCE_PX: 0.02,   // 分差

    GLOBAL_SMOOTH_TOLERANCE_PCT: 0.0,
    GLOBAL_SMOOTH_TOLERANCE_PX: 0.0,   // 全站

    // ★ 虚线连接阈值（时间间隔超过该值时用虚线）
    // 只在分差 (diff) 和积分 (pts) 模式启用虚线
    DASH_GAP_MS: 180 * 60 * 1000,      // 180 分钟 = 3 小时：能匹配到用户且间隔达 3 小时时用虚线连接
    // ★ 分差图：最近 1 小时固定占用绘图区宽度的比例（0 = 不分割，恢复纯线性时间轴），
    //   剩余宽度按时间平均分给更早的部分。两者之间画一条竖线分界。
    RATE_RECENT_WIDTH_PCT: 0.1,

    // ★ 清榜冷却：清榜后的一段时间内，周榜/月榜数值从 0 开始且名次大幅抖动，
    // 这段时间不记录周榜/月榜字段（总榜照常记录），避免画出贴底的噪声曲线。
    // 默认 0（关闭）：尽量保留历史数据，清榜点由 xw/xr 标记断线。
    RESET_COOLDOWN_MS: 0, // 0 = 关闭

    // ★ 活跃画像：滚动窗口长度。每个采样点只看它前面这一段的活跃情况，
    //   窗口越长越平滑、越短越能看出「一阵一阵」的起伏。采样间隔 30 分钟时 3 小时比较合适。
    ACTIVITY_WINDOW_MS: 3 * 3600 * 1000,       // 基准窗口 3 小时
    // 出现「非0 → 0 → 非0」时自动放大窗口，最多放大到这个上限
    ACTIVITY_WINDOW_MAX_MS: 24 * 3600 * 1000,  // 上限 24 小时

    // ★ 活跃画像：同屏散点总数上限。默认范围（前 6 名）时每人能画满采样点数；
    //   一旦把用户范围拉宽，总额仍不超过这个数，多出来的名额从名次靠后的用户身上扣，
    //   保证前几名的主力曲线依然清楚（越靠后的人只留少量趋势点）。
    ACTIVITY_MAX_POINTS: 120,

    RATE_SMOOTH_ENABLED: true,
    RATIO_SMOOTH_ENABLED: true,
    GLOBAL_SMOOTH_ENABLED: true
};
// ==========================================
var lastFullLeaderboard = null; // ★ 积分分布/全站求和：内存里存最新的完整榜单
var lastGlobalTotals = null;   // { total, week, recent } 来自完整榜单求和
var VIEW_MAX_MS = 3 * 86400e3;   // 最长显示 3 天
var VIEW_MAX_PX = 1000;          // 画布最宽 1000px（超过则窗口=3天）
var viewEndT = null;             // 可见窗右端（null=跟随最新）
var viewSpanMs = VIEW_MAX_MS;    // 当前窗口跨度
var curViewT0 = null, curViewT1 = null;
var viewSpanMs = VIEW_MAX_MS;    // 当前窗口跨度（可被左右把手改）
var viewEndT = null;             // 窗口右端；null = 跟随最新
var followLatest = true;         // 新快照是否自动贴右
var dcUtcDayView = false;        // dc: 「查看当前UTC日」视图（时间轴固定为当前 UTC 日）


(function () {
    'use strict';

    var MAX_POINTS = CONFIG.MAX_POINTS;
    var HARD_CAP = CONFIG.HARD_CAP;
    var TOP_N = CONFIG.TOP_N;
    var MAX_LINES = CONFIG.MAX_LINES;
    var TOP_N_FULL = CONFIG.TOP_N_FULL;
    var RATE_HALF_MS = CONFIG.RATE_HALF_MS;
    var RATE_HALF_MAX_MS = CONFIG.RATE_HALF_MAX_MS;
    var RATE_MIN_PTS = CONFIG.RATE_MIN_PTS;
    var DROP_THRESHOLD = CONFIG.DROP_THRESHOLD;
    var RETRY_BASE_MS = CONFIG.RETRY_BASE_MS;
    var RETRY_MAX_MS = CONFIG.RETRY_MAX_MS;
    var RETRY_MAX_STREAK = CONFIG.RETRY_MAX_STREAK;
    var KEEP_DAYS = CONFIG.KEEP_DAYS;
    var MERGE_GAP_MS = CONFIG.MERGE_GAP_MS;
    var RECONNECT_TOLERANCE = CONFIG.RECONNECT_TOLERANCE;
    var RECONNECT_RANK_WEIGHT = CONFIG.RECONNECT_RANK_WEIGHT;
    var DENSE_BEFORE_MIN = CONFIG.DENSE_BEFORE_MIN;
    var DENSE_AFTER_MIN = CONFIG.DENSE_AFTER_MIN;
    var DENSE_INTERVAL_MS = CONFIG.DENSE_INTERVAL_MS;
    var RATE_SMOOTH_TOLERANCE_PCT = CONFIG.RATE_SMOOTH_TOLERANCE_PCT;
    var RATE_SMOOTH_TOLERANCE_PX = CONFIG.RATE_SMOOTH_TOLERANCE_PX;
    var RATE_SMOOTH_MAX_WINDOW_MS = CONFIG.RATE_SMOOTH_MAX_WINDOW_MS;
    var RATE_SMOOTH_ENABLED = CONFIG.RATE_SMOOTH_ENABLED;

    var RATIO_SMOOTH_TOLERANCE_PCT = CONFIG.RATIO_SMOOTH_TOLERANCE_PCT;
    var RATIO_SMOOTH_TOLERANCE_PX = CONFIG.RATIO_SMOOTH_TOLERANCE_PX;
    var RATIO_SMOOTH_MAX_WINDOW_MS = CONFIG.RATIO_SMOOTH_MAX_WINDOW_MS;
    var RATIO_SMOOTH_ENABLED = CONFIG.RATIO_SMOOTH_ENABLED;

    var GLOBAL_SMOOTH_TOLERANCE_PCT = CONFIG.GLOBAL_SMOOTH_TOLERANCE_PCT;
    var GLOBAL_SMOOTH_TOLERANCE_PX = CONFIG.GLOBAL_SMOOTH_TOLERANCE_PX;
    var GLOBAL_SMOOTH_MAX_WINDOW_MS = CONFIG.GLOBAL_SMOOTH_MAX_WINDOW_MS;
    var GLOBAL_SMOOTH_ENABLED = CONFIG.GLOBAL_SMOOTH_ENABLED;
    var DIFF_SMOOTH_TOLERANCE_PX = CONFIG.DIFF_SMOOTH_TOLERANCE_PX;

    // ★ 图像平滑总控：一个滑块同时决定像素容差、增速平滑窗口、规则配比和画线方式。
    //   0 = 原始折线；1..20 的整数越大越平顺。选中更长时间段时容差才放大；时间窗最长不超过选区的 1/5。
    //   逐项修改任意一项后，数字旁标「已改单项」；再动总滑块，就按总档位重新统一四项。
    var READABILITY_KEY = 'wfsim-hist-readability-v1';
    var DC_READ_MAX = 20;
    var DC_READ_REF_MAX = 10;   // 窗口与规则配比在这档到满；总滑块的后半段继续把容差预算推到 40% 上限
    var dcReadLevel = 4;
    var dcReadAuto = true;
    var dcReadAdvanced = false;
    var dcReadCurve = true;
    var rateSmoothWindowH = 4;
    var rateSmoothRuleMix = 0;   // 0 = symmetric, 1 = fully forward; the master slider blends continuously between them
    function dcReadRuleLabel() {
        if (rateSmoothRuleMix >= 0.999) return '向后';
        if (rateSmoothRuleMix <= 0.001) return '对称';
        return '联动';
    }
    (function () {
        var rd = null;
        try { rd = JSON.parse(localStorage.getItem(READABILITY_KEY) || 'null'); } catch (e) {}
        if (!rd || typeof rd !== 'object') return;
        if (typeof rd.level === 'number' && isFinite(rd.level)) {
            dcReadLevel = Math.max(0, Math.min(DC_READ_MAX, Math.round(rd.level)));
        }
        if (rd.auto === false) dcReadAuto = false;
        if (rd.advanced === true) dcReadAdvanced = true;
        if (dcReadAuto) return;
        if (rd.curve === false) dcReadCurve = false;
        if (typeof rd.windowH === 'number' && isFinite(rd.windowH)) {
            rateSmoothWindowH = Math.max(0, Math.min(12, rd.windowH));
        }
        if (typeof rd.ruleMix === 'number' && isFinite(rd.ruleMix)) {
            rateSmoothRuleMix = Math.max(0, Math.min(1, rd.ruleMix));
        } else if (rd.rule === 'fwd' || rd.rule === 'sym') {
            rateSmoothRuleMix = rd.rule === 'fwd' ? 1 : 0;
        }
        if (rd.tol && typeof rd.tol === 'object') {
            var tolKeys = [['rate', 'RATE'], ['ratio', 'RATIO'], ['global', 'GLOBAL'], ['diff', 'DIFF']];
            for (var ti = 0; ti < tolKeys.length; ti++) {
                var tv = rd.tol[tolKeys[ti][0]];
                if (typeof tv !== 'number' || !isFinite(tv)) continue;
                tv = Math.max(0, Math.min(0.40, tv));
                if (tolKeys[ti][1] === 'RATE') RATE_SMOOTH_TOLERANCE_PX = tv;
                else if (tolKeys[ti][1] === 'RATIO') RATIO_SMOOTH_TOLERANCE_PX = tv;
                else if (tolKeys[ti][1] === 'GLOBAL') GLOBAL_SMOOTH_TOLERANCE_PX = tv;
                else DIFF_SMOOTH_TOLERANCE_PX = tv;
            }
        }
    })();
    function dcReadSave() {
        try {
            localStorage.setItem(READABILITY_KEY, JSON.stringify({
                v: 1, level: dcReadLevel, auto: dcReadAuto, advanced: dcReadAdvanced, curve: dcReadCurve,
                windowH: rateSmoothWindowH, ruleMix: rateSmoothRuleMix,
                tol: {
                    rate: RATE_SMOOTH_TOLERANCE_PX, ratio: RATIO_SMOOTH_TOLERANCE_PX,
                    global: GLOBAL_SMOOTH_TOLERANCE_PX, diff: DIFF_SMOOTH_TOLERANCE_PX
                }
            }));
        } catch (e) {}
    }
    /// The linked preset for a visible span: a pixel error budget in plot-height
    /// units, a growth-rate window that never spans more than a fifth of the view,
    /// and the look-ahead rule once that window is long. Pure; the caller applies it.
    function dcReadAutoPlan(spanMs) {
        var level = Math.max(0, Math.min(DC_READ_MAX, Math.round(Number(dcReadLevel) || 0)));
        var spanH = Number(spanMs) / 3600e3;
        if (!(spanH > 0) || !isFinite(spanH)) spanH = 72;
        if (level <= 0) return { tol: 0, windowH: 0, ruleMix: 0, curve: false };
        var u = level / DC_READ_REF_MAX;
        var spanFactor = Math.max(0.35, Math.min(1, (spanH - 2) / 30));
        // 0..20 的每一档都拉开容差；顶档在长时间选区内到达单项滑块允许的 40% 上限。
        var tol = Math.min(0.40, 0.20 * Math.pow(u, 1.05) * spanFactor);
        var baseWin = 0.5 + 11.5 * Math.pow(u, 1.25);
        var cap = Math.max(0.5, spanH * 0.20);
        var winH = Math.max(0.5, Math.min(12, baseWin, cap));
        // Below the default the window looks both ways; as the slider reaches
        // stronger settings the blend leans toward later confirmations without a switch point.
        var ruleMix = Math.max(0, Math.min(1, (u - 0.4) / 0.5));
        return { tol: tol, windowH: winH, ruleMix: ruleMix, curve: true };
    }
    var dcReadUiSync = null;
    function dcApplyReadability(spanMs) {
        if (dcReadAuto) {
            var plan = dcReadAutoPlan(spanMs);
            RATE_SMOOTH_TOLERANCE_PX = plan.tol;
            RATIO_SMOOTH_TOLERANCE_PX = plan.tol;
            GLOBAL_SMOOTH_TOLERANCE_PX = plan.tol;
            DIFF_SMOOTH_TOLERANCE_PX = plan.tol;
            CONFIG.RATE_SMOOTH_TOLERANCE_PX = plan.tol;
            CONFIG.RATIO_SMOOTH_TOLERANCE_PX = plan.tol;
            CONFIG.GLOBAL_SMOOTH_TOLERANCE_PX = plan.tol;
            CONFIG.DIFF_SMOOTH_TOLERANCE_PX = plan.tol;
            rateSmoothWindowH = plan.windowH;
            rateSmoothRuleMix = plan.ruleMix;
            dcReadCurve = plan.curve;
        }
        if (dcReadUiSync) dcReadUiSync();
    }

    // ★ 图表「绘图采样间隔」（分钟）：只对绘图用的历史做前端抽稀，不改服务端采集与
    //   保存的原始快照。10 = 每个原始快照都参与计算；20 = 隔一组取后一个；依此类推。
    //   取值 10~120（每 10 分钟一档），存本机 localStorage，各浏览器独立。
    //   实际跳几帧按真实采样间隔换算：官方每小时采样时 10~60 分钟都用每个快照，
    //   70 分钟起每 2 个快照取后一个。
    var DC_COMPUTE_STEP_KEY = 'wfsim-hist-compute-step-v1';
    var DC_COMPUTE_STEP_MAX = 120;
    var dcComputeStepMin = 10;
    try {
        var _dcCs0 = parseInt(localStorage.getItem(DC_COMPUTE_STEP_KEY), 10);
        if (isFinite(_dcCs0) && _dcCs0 >= 10 && _dcCs0 <= DC_COMPUTE_STEP_MAX) dcComputeStepMin = Math.round(_dcCs0 / 10) * 10;
    } catch (e) {}
    function dcSaveComputeStep() {
        try { localStorage.setItem(DC_COMPUTE_STEP_KEY, String(dcComputeStepMin)); } catch (e) {}
    }
    var STORE_KEY = 'wfsim-contrib-history-v2';
    var STORE_KEY_OLD = 'wfsim-contrib-history-v1';
    var KEYS_KEY = 'wfsim-contrib-keys-v1';
    var PROFILES_KEY = 'wfsim-contrib-profiles-v1';   // dc: 上游 profile → id（改名、key 轮换都不断）
    var PANEL_ID = 'wfsim-hist-panel';
    var lastPeopleList = [];
    var lastDiffStats = null;
    var lastDiffAnchor = null;   // { a, b, idA, idB }：分差图例按 id 锚定显示名字

    // ★ 降采样分层（compact 触发时生效）：
    //   字符串格式「小时,分钟」用 ; 分隔，小时可以写 3*24 这样的表达式。
    //   语义：比该小时数更早的数据，采样间隔劣化成该分钟数。最前面那一条之前的数据原样保留。
    //   默认：1 小时内原始 → 1~24h 10 分钟 → 1~3 天 20 分钟 → 3~14 天 30 分钟
    //        → 14~99 天 60 分钟 → 99 天以前 120 分钟
    var TIER_STR_DEFAULT = '1,10;24,20;3*24,30;14*24,60;99*24,120';
    var tierStr = TIER_STR_DEFAULT;
    var tierList = [];      // [{ fromMs, step }]，按 fromMs 升序

    // 只允许数字、* ( ) . 和 –，避免 eval 任意代码
    function evalHours(txt) {
        var s = String(txt == null ? '' : txt).replace(/\s+/g, '');
        if (!/^[0-9()+*.\-]+$/.test(s)) return NaN;
        var v = NaN;
        try { v = Function('"use strict";return (' + s + ')')(); } catch (e) { return NaN; }
        return (typeof v === 'number' && isFinite(v)) ? v : NaN;
    }
    function parseTierStr(str) {
        var out = [];
        var parts = String(str || '').split(/[;；\n]+/);
        for (var i = 0; i < parts.length; i++) {
            var p = parts[i].trim();
            if (!p) continue;
            var seg = p.split(/[,，:：]+/);
            if (seg.length < 2) continue;
            var h = evalHours(seg[0]);
            var m = parseFloat(seg[1]);
            if (!isFinite(h) || !isFinite(m) || h < 0 || m <= 0) continue;
            out.push({ fromMs: h * 3600e3, step: Math.max(60e3, m * 60e3) });
        }
        out.sort(function (a, b) { return a.fromMs - b.fromMs; });
        return out;
    }
    try {
        var _uiTier = loadUI();
        if (_uiTier && typeof _uiTier.tiers === 'string' && _uiTier.tiers.replace(/\s/g, '')) {
            tierStr = _uiTier.tiers;
        }
    } catch (e) {}
    tierList = parseTierStr(tierStr);
    if (!tierList.length) { tierStr = TIER_STR_DEFAULT; tierList = parseTierStr(tierStr); }

    var retryDelay = 0;
    var retryCount = 0;
    var weekCooldownUntil = 0;    // 周榜清榜冷却截止时间
    var monthCooldownUntil = 0;   // 月榜清榜冷却截止时间

    var bustCache = false;
    var bustSeq = 0;
    var SHOW_PANEL_HERE = true;   // dc: 同源挂载路径由反代决定，不再按根路径判断

    // ★ 调色板用代码生成：黄金角均匀取色 + 明度/饱和度交替，保证相邻色区分度
    function hslToHex(h, s, l) {
        s /= 100; l /= 100;
        var c = (1 - Math.abs(2 * l - 1)) * s;
        var x = c * (1 - Math.abs((h / 60) % 2 - 1));
        var m = l - c / 2;
        var r = 0, g = 0, b = 0;
        if (h < 60) { r = c; g = x; }
        else if (h < 120) { r = x; g = c; }
        else if (h < 180) { g = c; b = x; }
        else if (h < 240) { g = x; b = c; }
        else if (h < 300) { r = x; b = c; }
        else { r = c; b = x; }
        function two(v) {
            var n = Math.round((v + m) * 255);
            if (n < 0) n = 0; if (n > 255) n = 255;
            return ('0' + n.toString(16)).slice(-2);
        }
        return '#' + two(r) + two(g) + two(b);
    }
    // ================= dc: 深色（赛博）/ 浅色主题 =================
    var DC_THEME_TOKENS_DARK = {"plane":"#0e1014","surface":"#171a21","panel2":"#1e222b","panel3":"#12151b","panel-head":"#14171d","card-2":"#1a1e26","text":"#f2f4f8","text-2":"#a6adbb","muted":"#6b7280","muted-dim":"#8a919e","line":"rgba(255,255,255,.09)","line-strong":"rgba(255,255,255,.18)","line-soft":"rgba(255,255,255,.05)","accent":"#4a9eff","accent-2":"#e87ba4","accent-rgb":"74,158,255","accent-ink":"#0b1017","good":"#3ddc84","gold":"#e8c37a","critical":"#e05656","danger-soft":"#f08a8a","hover":"#232833","glow":"rgba(74,158,255,.35)","glow-soft":"rgba(74,158,255,.12)","glow-bg":"rgba(74,158,255,.08)","tooltip-bg":"#12151b","grid-line":"rgba(255,255,255,.06)","cv-muted":"#8b93a3","cv-text-2":"#a6adbb","cv-text":"#f2f4f8","cv-accent":"#4a9eff","cv-accent-22":"rgba(74,158,255,.22)","cv-accent-55":"rgba(74,158,255,.55)","cv-accent-90":"rgba(74,158,255,.9)","cv-muted-dim":"#6b7280","cv-gold":"#e8c37a","cv-danger":"#e05656","cv-danger-bg":"rgba(224,86,86,.82)","cv-danger-text":"#ffb4b4","cv-grid-zero":"rgba(74,158,255,.6)","cv-grid":"rgba(255,255,255,.10)","cv-grid-2":"rgba(255,255,255,.06)","cv-grid-soft":"rgba(255,255,255,.04)","cv-divider-50":"rgba(255,255,255,.5)","cv-divider-58":"rgba(255,255,255,.58)","cv-zoom-bg":"rgba(18,21,27,.86)","cv-tooltip-stroke":"rgba(18,21,27,.86)","cv-cell-picked":"rgba(74,158,255,.18)","cv-cell-hover":"rgba(74,158,255,.08)","cv-muted-75":"rgba(166,173,187,.75)","cv-gray-80":"rgba(139,147,163,.8)","cv-fill-06":"rgba(255,255,255,.07)","cv-stroke-soft":"rgba(255,255,255,.35)","cv-stroke-100":"rgba(255,255,255,.85)","cv-engine-native":"74,158,255","cv-engine-upstream":"232,195,122"};
    var DC_THEME_TOKENS_LIGHT = {"plane":"#f5f5f2","surface":"#ffffff","panel2":"#f0efea","panel3":"#f7f7f4","panel-head":"#efefe9","card-2":"#fafaf7","text":"#0b0b0b","text-2":"#52514e","muted":"#898781","muted-dim":"#a6a49e","line":"rgba(11,11,11,.12)","line-strong":"rgba(11,11,11,.24)","line-soft":"rgba(11,11,11,.06)","accent":"#2a78d6","accent-2":"#e87ba4","accent-rgb":"42,120,214","accent-ink":"#ffffff","good":"#0ca30c","gold":"#a9781f","critical":"#d03b3b","danger-soft":"#d03b3b","hover":"#e6e5df","glow":"rgba(42,120,214,.25)","glow-soft":"rgba(42,120,214,.10)","glow-bg":"rgba(42,120,214,.07)","tooltip-bg":"#ffffff","grid-line":"rgba(11,11,11,.06)","cv-muted":"#8a8883","cv-text-2":"#52514e","cv-text":"#0b0b0b","cv-accent":"#2a78d6","cv-accent-22":"rgba(42,120,214,.22)","cv-accent-55":"rgba(42,120,214,.55)","cv-accent-90":"rgba(42,120,214,.9)","cv-muted-dim":"#a6a49e","cv-gold":"#a9781f","cv-danger":"#d03b3b","cv-danger-bg":"rgba(208,59,59,.85)","cv-danger-text":"#7a1010","cv-grid-zero":"rgba(42,120,214,.6)","cv-grid":"rgba(11,11,11,.12)","cv-grid-2":"rgba(11,11,11,.08)","cv-grid-soft":"rgba(11,11,11,.05)","cv-divider-50":"rgba(11,11,11,.5)","cv-divider-58":"rgba(11,11,11,.58)","cv-zoom-bg":"rgba(245,245,242,.88)","cv-tooltip-stroke":"rgba(245,245,242,.88)","cv-cell-picked":"rgba(42,120,214,.16)","cv-cell-hover":"rgba(42,120,214,.08)","cv-muted-75":"rgba(82,81,78,.75)","cv-gray-80":"rgba(11,11,11,.7)","cv-fill-06":"rgba(11,11,11,.07)","cv-stroke-soft":"rgba(11,11,11,.3)","cv-stroke-100":"rgba(11,11,11,.55)","cv-engine-native":"42,120,214","cv-engine-upstream":"169,120,31"};
    var dcCvCache = { theme: null, map: {} };
    function dcIsLight() {
        try { return document.documentElement.getAttribute('data-theme') !== 'dark'; } catch (e) { return true; }
    }
    function dcThemeName() { return dcIsLight() ? 'light' : 'dark'; }
    function dcCvTokens() { return dcIsLight() ? DC_THEME_TOKENS_LIGHT : DC_THEME_TOKENS_DARK; }
    function dcCv(key) {
        var name = dcThemeName();
        if (dcCvCache.theme !== name) dcCvCache = { theme: name, map: {} };
        if (dcCvCache.map[key] != null) return dcCvCache.map[key];
        var m = dcCvTokens();
        var v = m['cv-' + key];
        if (v == null) v = m['cv-muted'] || '#6c8cb0';
        dcCvCache.map[key] = v;
        return v;
    }
    function dcRgba(key, alpha) {
        var raw = dcCv(key);
        if (raw.indexOf('rgb') === 0) return raw;
        return 'rgba(' + raw + ',' + alpha + ')';
    }
    function dcThemeCss() {
        function block(sel, map) {
            var out = sel + '{';
            for (var k in map) {
                if (!Object.prototype.hasOwnProperty.call(map, k)) continue;
                out += '--' + k + ':' + map[k] + ';';
            }
            return out + '}';
        }
        var d = ':root[data-theme="dark"] #wfsim-hist-panel,:root[data-theme="dark"] [id^="wfsim-hist-panel-"]';
        var l = ':root[data-theme="light"] #wfsim-hist-panel,:root[data-theme="light"] [id^="wfsim-hist-panel-"]';
        return block(d, DC_THEME_TOKENS_DARK) + block(l, DC_THEME_TOKENS_LIGHT) +
            d + '{color-scheme:dark}' + l + '{color-scheme:light}' +
            // 眼睛按钮（当前UTC日）激活态：用 !important 压过 shim 注入的普通按钮样式
            '#wfsim-hist-panel .dc-foot > span:last-child > button[aria-pressed="true"]{' +
            'background:var(--accent)!important;color:var(--accent-ink)!important;' +
            'border-color:var(--accent)!important;box-shadow:0 0 12px var(--glow)!important;font-weight:700!important}';
    }
    function dcInjectThemeStyle() {
        try {
            if (document.getElementById('wfsim-dc-theme-css')) return;
            if (!document.head) return;
            var st = document.createElement('style');
            st.id = 'wfsim-dc-theme-css';
            st.textContent = dcThemeCss();
            document.head.appendChild(st);
        } catch (e) {}
    }
    function dcSyncThemeMenu() {
        try {
            var mi = document.querySelector('#' + PANEL_ID + '-datamenu [data-mi="theme"]');
            if (!mi) return;
            var light = dcIsLight();
            mi.textContent = '主题：' + (light ? '浅色' : '深色');
            mi.title = '点击切换：浅色 / 深色';
        } catch (e) {}
    }
    function dcApplyTheme(theme, persist) {
        theme = theme === 'light' ? 'light' : 'dark';
        try { document.documentElement.setAttribute('data-theme', theme); } catch (e) {}
        if (persist !== false) { try { localStorage.setItem('wfsim-theme', theme); } catch (e) {} }
        dcCvCache = { theme: null, map: {} };
        dcRefreshPalette();
        dcSyncThemeMenu();
        try {
            if (typeof render === 'function') {
                if (lastRenderHistory && lastRenderHistory.length) render(lastRenderHistory);
                else { var hh = loadHistory(); if (hh && hh.length) render(hh); }
            }
        } catch (e) {}
    }
    function dcInitTheme() {
        var t = null;
        try { t = localStorage.getItem('wfsim-theme'); } catch (e) {}
        if (t !== 'light' && t !== 'dark') {
            try { t = document.documentElement.getAttribute('data-theme'); } catch (e) {}
        }
        if (t !== 'light' && t !== 'dark') {
            try { t = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'; } catch (e) { t = 'light'; }
        }
        try { document.documentElement.setAttribute('data-theme', t); } catch (e) {}
        dcInjectThemeStyle();
        dcCvCache = { theme: null, map: {} };
        dcSyncThemeMenu();
    }
    dcInitTheme();
    function generatePalette(n) {
        // 候选：色相每 10°、六档明度、三档饱和度（深色用更亮的霓虹色，浅色用更深的实色）
        var dcLight = dcIsLight();
        var cands = [], seen = {};
        for (var h = 0; h < 360; h += 10) {
            for (var li = 0; li < 6; li++) {
                for (var si = 0; si < 3; si++) {
                    var c = dcLight
                        ? hslToHex(h, 55 + si * 15, 34 + li * 5)
                        : hslToHex(h, 70 + si * 15, 52 + li * 6);
                    if (seen[c]) continue;
                    seen[c] = 1;
                    cands.push(c);
                }
            }
        }
        function hexRgb(c) {
            return [parseInt(c.substr(1, 2), 16), parseInt(c.substr(3, 2), 16), parseInt(c.substr(5, 2), 16)];
        }
        // 加权 RGB 距离（人眼对绿更敏感）
        function dist(a, b) {
            var x = hexRgb(a), y = hexRgb(b);
            var dr = x[0] - y[0], dg = x[1] - y[1], db = x[2] - y[2];
            return Math.sqrt(2 * dr * dr + 4 * dg * dg + 3 * db * db);
        }
        // 贪心最远点采样：每次选「离已选颜色最远」的那个，保证整体区分度最大
        // dc: 深色（赛博）/ 浅色主题的系列主色
        var chosen = dcLight
            ? ['#2a78d6', '#eb6834', '#1baf7a', '#eda100', '#e87ba4', '#008300', '#4a3aa7', '#e34948']
            : ['#3987e5', '#d95926', '#199e70', '#c98500', '#d55181', '#008300', '#9085e9', '#e66767'];
        while (chosen.length < n && chosen.length < cands.length) {
            var best = null, bestD = -1;
            for (var i = 0; i < cands.length; i++) {
                var c2 = cands[i];
                if (chosen.indexOf(c2) >= 0) continue;
                var m = Infinity;
                for (var j = 0; j < chosen.length; j++) {
                    var d = dist(c2, chosen[j]);
                    if (d < m) m = d;
                }
                if (m > bestD) { bestD = m; best = c2; }
            }
            if (!best) break;
            chosen.push(best);
        }
        return chosen;
    }
    var COLOR_A = generatePalette(24);
    var COLOR_UP = dcIsLight() ? '#0077cc' : '#22d3ee';
    var COLOR_OTHER = dcIsLight() ? '#94a3b8' : '#475569';
    function dcRefreshPalette() {
        COLOR_A = generatePalette(24);
        COLOR_UP = dcIsLight() ? '#0077cc' : '#22d3ee';
        COLOR_OTHER = dcIsLight() ? '#94a3b8' : '#475569';
    }

    // ★ 颜色按用户 id 固定：换筛选、换模式后同一个人颜色不变
    function userColorHash(id) {
        var x = (Number(id) | 0) * 2654435761;
        return (x >>> 0);
    }
    // 给一组 id 分配颜色：先按 id 哈希取色，撞色时顺延到下一个未用的颜色
    function assignColors(ids) {
        var n = COLOR_A.length;
        var used = {}, out = {};
        for (var i = 0; i < ids.length; i++) {
            var id = ids[i];
            var h = userColorHash(id) % n;
            var k = 0;
            while (k < n && used[(h + k) % n]) k++;
            var idx = (k < n) ? (h + k) % n : h;
            used[idx] = 1;
            out[id] = COLOR_A[idx];
        }
        return out;
    }

    var UI_KEY = 'wfsim-hist-ui-v2';
    // ★ 时间滑块「默认左边界」：点一次按钮把当前左把手的时间记下来，之后每次刷新网页
    //   都以这个时间作为左把手的起点（右端跟随最新数据，所以跨度会随时间变长）。
    //   只对 增速(rate)/相对增速(ratio)/分差(diff)/积分(pts)/活跃画像(activity) 生效；
    //   区间柱(bars)有自己的窗口记忆，积分分布(pie)没有时间轴，这两个模式不受影响。
    //
    // ★ 按「页签 × 榜单」分开记：
    //   总榜是匿名重置前的老账号堆出来的、周榜/月榜是按周按月清零的，想让「左界」有意义时，
    //   不同的页签/榜单往往要记不同的时刻。所以存档是一个 map：
    //   LEFT_MARK_KEY 下存 { v: 2, marks: { 'rate|total': 1712345678901, ... } }。
    //   读旧版单条存档（{t, vm}）时会自动迁移到 '速率|total' 那一格。页脚按钮显示「当前页签」那一格。
    var LEFT_MARK_KEY = 'wfsim-hist-leftmark-v1';
    var LEFT_MARK_ALL_KEY = 'wfsim-hist-leftmark-v1-all';
    var leftMarkT = null;                // 当前页签那一格的时间戳（null = 当前页签没记）
    var leftMarkTemp = {};               // 本次会话里拖出来的临时左界：slot → t（不落盘）
    var leftMarkAutoCleared = false;     // 存档时刻已贴着最新数据被自动作废过（页脚提示一次）
    var leftMarkClearedTab = null;       // 刚被手动清除的页签钥匙（避免同一帧里又被写回去）

    // ★ 左界按「两组 × 榜单」存，不再是每个页签一格：
    //   rate/ratio/activity/global 都属于「速率」这一组（这些页签看的是同一批增长数据，
    //   从同一个时刻起看最直观）；diff/pts 属于「对比」这一组。
    var LEFT_MARK_GROUP_A = 'rate';   // 增速 · 相对增速 · 活跃画像 · 全站算力
    var LEFT_MARK_GROUP_B = 'diff';   // 分差 · 积分
    function leftMarkGroup(mode) {
        switch (mode) {
            case 'ratio':
            case 'activity':
            case 'global':
            case 'rate': return LEFT_MARK_GROUP_A;
            case 'pts':
            case 'diff':
            case 'bars':
            case 'pie': return LEFT_MARK_GROUP_B;
        }
        return LEFT_MARK_GROUP_A;
    }
    // 旧存档按「页签|榜单」存在，槽位名与新的组名天然兼容（rate|total、diff|month…），
    // 只是读的时候改成按组取，于是同组页签立刻共用一份。
    function leftMarkSlot(mode, scope) { return leftMarkGroup(mode) + '|' + scope; }
    function leftMarkSlotNow() { return leftMarkSlot(viewMode, scopeMode); }

    function loadLeftMarkAll() {
        var marks = {};
        try {
            var raw = localStorage.getItem(LEFT_MARK_KEY);
            if (raw) {
                var o = JSON.parse(raw);
                if (o && o.marks && typeof o.marks === 'object') {
                    marks = o.marks;
                } else if (o && typeof o.t === 'number' && isFinite(o.t) && o.t > 0) {
                    // ★ 旧版单条存档 {t, vm}：迁到「速率|总榜」那一格
                    marks[leftMarkSlot(o.vm || 'rate', 'total')] = o.t;
                    saveLeftMarkAll(marks);
                }
            }
        } catch (e) {}
        // 兼容更早的独立 key（如果存在）
        try {
            var legacy = localStorage.getItem(LEFT_MARK_ALL_KEY);
            if (legacy) {
                var lo = JSON.parse(legacy);
                if (lo && lo.marks) {
                    for (var k in lo.marks) if (!(k in marks)) marks[k] = lo.marks[k];
                }
            }
        } catch (e) {}
        if (!marks || typeof marks !== 'object') marks = {};
        return marks;
    }
    function saveLeftMarkAll(marks) {
        try { localStorage.setItem(LEFT_MARK_KEY, JSON.stringify({ v: 2, marks: marks })); } catch (e) {}
    }
    function loadLeftMark(mode, scope) {
        var m = loadLeftMarkAll();
        var slot = leftMarkSlot(mode || viewMode, scope || scopeMode);
        var t = m[slot];
        return (typeof t === 'number' && isFinite(t) && t > 0) ? t : null;
    }
    function setLeftMark(mode, scope, t) {
        var m = loadLeftMarkAll();
        var slot = leftMarkSlot(mode || viewMode, scope || scopeMode);
        if (t == null) delete m[slot]; else m[slot] = t;
        saveLeftMarkAll(m);
    }
    function clearLeftMark(mode, scope) {
        setLeftMark(mode, scope, null);
    }
    function leftMarkCount() {
        var m = loadLeftMarkAll();
        var n = 0;
        for (var k in m) if (typeof m[k] === 'number') n++;
        return n;
    }

    var viewMode = 'rate';
    var scopeMode = 'week';   // dc: 默认周榜

    var showFrom = 1;
    var showTo = 5;   // dc: 增速类默认展示 1~5 名
    var diffFrom = 1;
    var diffTo = 2;
    //var pieFrom = 1;
    //var pieTo = 50;

    var lastRenderHistory = [];
    var lastNames = [];   // dc: 不再用 test1/test2 占位（名字还没到就先显示「第N名」）
    var lastRecent = [];
    var lastWeek = [];
    var memHistory = null;
    var keyState = { day: '', next: 0, map: {} };
    var trackIdentity = true;

    // dc: 计算引擎更新标记（服务端 /api/engine-events 下发）
    var engineEvents = [];
    var engineInfo = null;

    function utcDay(t) { return new Date(t).toISOString().slice(0, 10); }

    // ---------- 匿名用户备注 ----------
    var REMARKS_KEY = 'wfsim-contrib-remarks-v1';

    // ---------- 加速豁免名单 ----------
    // 增速/相对增速会把「单段增量折成每分钟 > 2000 分」的跳变判为故障补分/错配并丢掉。
    // 但榜首那类人本来就可能跑得比上限快，所以留一份豁免名单：
    //   · auto = true 时自动豁免「当前榜单第 1 名」
    //   · ids 里是手动加入的 id（+x 添加 / -x 取消），永久豁免
    var EXEMPT_KEY = 'wfsim-contrib-exempt-v1';
    var exemptCache = null;
    var exemptMenuCountFn = null;   // buildPanel 里挂上来，豁免窗口改完名单后回刷菜单计数

    function loadExemptCfg() {
        if (exemptCache) return exemptCache;
        var cfg = { auto: true, ids: {} };
        try {
            var o = JSON.parse(localStorage.getItem(EXEMPT_KEY) || 'null');
            if (o && typeof o === 'object') {
                if (typeof o.auto === 'boolean') cfg.auto = o.auto;
                if (o.ids && typeof o.ids === 'object') cfg.ids = o.ids;
            }
        } catch (e) {}
        exemptCache = cfg;
        return cfg;
    }
    function saveExemptCfg(cfg) {
        exemptCache = cfg;
        try { localStorage.setItem(EXEMPT_KEY, JSON.stringify(cfg)); } catch (e) {}
    }
    // 这个 id 是否豁免「每分钟 2000 分」的上限
    // dc: 加速豁免功能已隐藏 —— 默认所有用户都豁免。
    // 原来只有「榜单第 1 名 + 手动名单」不受「2000 分/分钟」上限约束；
    // 实测这条豁免的影响面比预期大（谁被算进去、算进去多少，取决于名单维护），
    // 而增速本身已有窗口加权 + 平台平滑，去掉这层区分对曲线观感影响很小。
    // 所以直接让所有人走同一条路径：不做上限剔除，补分段仍按局部节奏压回去。
    function isExemptId(id, rank) {
        return true;
    }

    // ---------- id → 用户名 映射（跨天匹配用） ----------
    // 历史快照里只存分数和 id，不存名字；跨天重新匹配时必须知道"昨天的某个 id 叫什么"。
    // 之前错用 lastNames[j]（= 今天第 j 位的名字），名次一变就张冠李戴。
    var NAMES_KEY = 'wfsim-contrib-names-v1';
    var idNameMap = null;
    var idNamesRaw = null;

    // dc: 匿名用户一律只显示「匿名」两个字（去掉 _xxxx 尾巴）；其它名字保留
    function dcShowName(n) {
        if (n == null) return '';
        var s = String(n).trim();
        if (!s) return '';
        if (s === '匿名' || s.indexOf('匿名') === 0) return '匿名';
        return s;
    }
    // dc: 统一显示名解析：传入名 → id→名字表 → 「匿名」，绝不回落成 #id
    function dcNameForId(id, name) {
        var nm = dcShowName(name);
        if (nm) return nm;
        if (id != null) {
            var m = loadIdNames();
            nm = dcShowName(m[id] != null ? m[id] : m[String(id)]);
            if (nm) return nm;
        }
        return '匿名';
    }

    function loadIdNames() {
        var raw = null;
        try { raw = localStorage.getItem(NAMES_KEY); } catch (e) { raw = null; }
        if (idNameMap && raw === idNamesRaw) return idNameMap;
        try { idNameMap = raw ? (JSON.parse(raw) || {}) : {}; } catch (e) { idNameMap = {}; }
        idNamesRaw = raw;
        for (var dcK in idNameMap) {
            if (Object.prototype.hasOwnProperty.call(idNameMap, dcK)) idNameMap[dcK] = dcShowName(idNameMap[dcK]);
        }
        return idNameMap;
    }
    function saveIdNames(m) {
        try {
            var raw = JSON.stringify(m);
            localStorage.setItem(NAMES_KEY, raw);
            idNamesRaw = raw;
        } catch (e) {}
        idNameMap = m;
    }
    function rememberIdNames(top, ids, history) {
        if (!top || !ids) return;
        var m = loadIdNames();
        var changed = false;
        for (var i = 0; i < ids.length && i < top.length; i++) {
            var nm = dcShowName(top[i].name);
            if (nm && ids[i] != null && m[ids[i]] !== nm) {
                m[ids[i]] = nm;
                changed = true;
            }
        }
        // 防止无限增长：超过 600 条时只保留历史里出现过的 id
        var keys = Object.keys(m);
        if (keys.length > 600) {
            var alive = {};
            if (history) {
                for (var q = 0; q < history.length; q++) {
                    var ei = history[q].i;
                    if (!ei) continue;
                    for (var w = 0; w < ei.length; w++) alive[ei[w]] = 1;
                }
            }
            for (var q2 = 0; q2 < ids.length; q2++) alive[ids[q2]] = 1;
            var pruned = {};
            for (var k in m) {
                if (alive[k]) pruned[k] = m[k];
            }
            m = pruned;
            changed = true;
        }
        if (changed) saveIdNames(m);
    }

    // ★ 跨天重新匹配后，把「今日 key → 旧 id」写回当日映射表。
    // 否则下一条快照又会用当天新分配的 id，接续只补了一个点，线还是会断。
    function rebindTodayKeys(top, ids) {
        if (!top || !ids) return;
        var day = utcDay(Date.now());
        var ks = loadKeyState(day);
        if (ks.day !== day) return;      // 映射表已切到别的日子，不动
        var changed = false;
        for (var i = 0; i < top.length && i < ids.length; i++) {
            var k = top[i].key;
            if (k != null && ids[i] != null && ks.map[k] !== ids[i]) {
                ks.map[k] = ids[i];
                changed = true;
            }
        }
        if (changed) saveKeyState();
    }

    function loadRemarks() {
        try { return JSON.parse(localStorage.getItem(REMARKS_KEY)) || {}; } catch (e) { return {}; }
    }
    function saveRemarks(r) {
        try { localStorage.setItem(REMARKS_KEY, JSON.stringify(r)); } catch (e) {}
    }
    function isAnonName(n) { return !n || n === '匿名' || n.indexOf('匿名') === 0; }

    // ★ 备注重匹配（类似跨天匹配）：备注绑定的 id 消失（匿名 key 轮换 / 用户改名）后，
    // 按「分数连续性」在当前前 20 名里找回同一个人。
    // 依据：新分数必须落在 [lastPts - 100, lastPts + 经过分钟数×2000 + 200]（用户积分每分钟最多涨 2000）
    function maintainRemarks(top, ids, now) {
        if (!top || !ids) return;
        var remarks = loadRemarks();
        var changed = false;
        var idIdx = {};
        for (var i = 0; i < ids.length; i++) idIdx[ids[i]] = i;

        for (var key in remarks) {
            var r = remarks[key];
            if (!r || typeof r.id !== 'number') continue;
            var curIdx = idIdx[r.id];

            if (curIdx !== undefined) {
                // 还在榜上：更新跟踪信息
                r.lastPts = top[curIdx].pts;
                r.lastT = now;
                r.rank = curIdx + 1;
                r.name = top[curIdx].name || r.name;
                r.named = !isAnonName(top[curIdx].name);
                r.lost = false;
                continue;
            }

            // 绑定的 id 消失：按分数连续性重新匹配
            // dc: 匿名用户不跨 UTC 日找回（隐私口径：匿名记录只在当日内有效）
            if (r.lastT && utcDay(r.lastT) !== utcDay(now) && (r.named === false || isAnonName(r.name))) {
                r.lost = true;
                continue;
            }
            var elapsedMin = r.lastT ? Math.max(0, (now - r.lastT) / 60000) : 0;
            var maxGain = elapsedMin * 2000 + 200;
            var cands = [];
            for (var j = 0; j < top.length && j < 20; j++) {
                var pts = top[j].pts;
                if (pts == null) continue;
                if (pts >= r.lastPts - 100 && pts <= r.lastPts + maxGain) cands.push(j);
            }
            if (cands.length === 1) {
                var c = cands[0];
                r.id = ids[c];
                r.lastPts = top[c].pts;
                r.lastT = now;
                r.rank = c + 1;
                r.name = top[c].name || r.name;
                r.named = !isAnonName(top[c].name);
                r.rematched = true;
                r.lost = false;
                changed = true;
                console.log('[WFSim] 备注已重新匹配: "' + r.text + '" → 第' + r.rank + '名 ' + r.name);
            } else {
                r.lost = true;
            }
        }
        if (changed) {
            saveRemarks(remarks);
            presetToast('匿名备注已重新匹配，请展开列表查看');
        }
    }

    function loadProfiles() {
        try {
            var saved = JSON.parse(localStorage.getItem(PROFILES_KEY));
            return (saved && typeof saved === 'object') ? saved : {};
        } catch (e) { return {}; }
    }
    function saveProfiles(pm) {
        try { localStorage.setItem(PROFILES_KEY, JSON.stringify(pm)); } catch (e) {}
    }

    function loadKeyState(day) {
        if (keyState.day === day) return keyState;
        var saved = null;
        try { saved = JSON.parse(localStorage.getItem(KEYS_KEY)); } catch (e) { saved = null; }
        // dc: 匿名 key 按 UTC 日轮换：日界后 key→id 映射清空，新 key 发新 id；id 计数器跨天延续，避免撞号
        keyState = (saved && saved.day === day && saved.map)
            ? { day: day, next: saved.next || 0, map: saved.map }
            : { day: day, next: (saved && saved.next) || 0, map: {} };
        return keyState;
    }
    function saveKeyState() {
        try { localStorage.setItem(KEYS_KEY, JSON.stringify(keyState)); } catch (e) {}
    }

    function idsOf(top, t) {
        if (!trackIdentity) return null;
        var day = utcDay(t);
        var fresh = loadKeyState(day);
        var ids = [];
        for (var i = 0; i < top.length; i++) {
            var k = top[i].key;
            if (k == null) return null;
            if (!(k in fresh.map)) { fresh.map[k] = fresh.next++; }
            ids.push(fresh.map[k]);
        }
        saveKeyState();
        return ids;
    }

    function num(el) {
        return el ? parseFloat(el.textContent.replace(/[^0-9.]/g, '')) : NaN;
    }
    function fmtDay(ts) {
        var d = new Date(ts);
        return (d.getMonth() + 1) + '/' + d.getDate();
    }
    function fmtDayTime(ts) {
        var d = new Date(ts);
        var h = d.getHours(), m = d.getMinutes();
        return (d.getMonth() + 1) + '/' + d.getDate() + ' ' +
            (h < 10 ? '0' : '') + h + ':' + (m < 10 ? '0' : '') + m;
    }
    function fmtHour(ts) {
        var d = new Date(ts);
        var h = d.getHours();
        return (d.getMonth() + 1) + '/' + d.getDate() + ' ' + (h < 10 ? '0' : '') + h + ':00';
    }
    function fmtAxis(v) {
        if (v === 0) return '0';
        if (v >= 10000) return (Math.round(v / 1000) / 10) + '万';
        if (v >= 1000) return (Math.round(v / 100) / 10) + 'k';
        return String(Math.round(v));
    }

    function fmtDiff(v) {
        if (v === 0) return '0';
        var isNeg = v < 0;
        var str = String(Math.abs(Math.round(v)));
        var res = '';
        while (str.length > 4) {
            res = ' ' + str.slice(-4) + res;
            str = str.slice(0, -4);
        }
        res = str + res;
        return isNeg ? '-' + res : res;
    }

    function diffToPix(v, minV, maxV, plotH) {
        var absV = Math.abs(v);
        var sign = v < 0 ? -1 : 1;
        var linMax = 1600;

        if (Math.max(Math.abs(maxV), Math.abs(minV)) <= linMax) {
            return ((v - minV) / (maxV - minV)) * plotH;
        }

        var linPortion = 0.8;
        var logPortion = 1-linPortion;
        var logMax = Math.max(Math.abs(maxV), Math.abs(minV)) * 1.1;
        var logMin = linMax;

        var yVal;
        if (absV <= linMax) {
            yVal = (absV / linMax) * linPortion;
        } else {
            var lt = Math.log10(absV / logMin) / Math.log10(logMax / logMin);
            yVal = linPortion + lt * logPortion;
        }
        return yVal * plotH * sign;
    }

    function ratioToPix(v, maxV, plotH) {
        var linMax = 50;
        if (maxV <= linMax) {
            return (v / maxV) * plotH;
        }
        var linPortion = 0.8;
        var logPortion = 1-linPortion;
        var logMax = maxV;
        var logMin = linMax;

        if (v <= linMax) {
            return (v / linMax) * linPortion * plotH;
        } else {
            var lt = Math.log10(v / logMin) / Math.log10(logMax / logMin);
            return (linPortion + lt * logPortion) * plotH;
        }
    }

    function presetToast(msg) {
        var el = document.createElement('div');
        el.textContent = msg;
        el.style.cssText =
            'position:fixed;left:50%;bottom:24px;transform:translateX(-50%);z-index:100000;' +
            'background:var(--panel-head,#1a1e26);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:8px;' +
            'padding:6px 14px;font:12px system-ui,sans-serif;box-shadow:0 4px 14px rgba(0,0,0,.5)';
        document.documentElement.appendChild(el);
        setTimeout(function () { el.remove(); }, 1800);
    }
    // ★ 轮询间隔直接跟着「最近一档采样间隔」走（采样间隔表里 fromMs 最小的那一档）。
    //   理由：最新数据本来就按这个粒度入库，轮询得比它更密只会反复拿到同一条快照
    //   （record() 里会去重，白费请求）。改了采样间隔后会自动按新值重新排期。
    //   下限 60 秒，避免手贱把间隔写成 0 时把接口打爆。
    function pollMs() {
        var step = (tierList && tierList.length) ? tierList[0].step : 600e3;
        if (!(step >= 60e3)) step = 60e3;
        return step;
    }
    function pollLabel() {
        var ms = pollMs();
        if (ms >= 3600e3 && ms % 3600e3 === 0) return (ms / 3600e3) + ' 小时';
        return Math.round(ms / 60e3) + ' 分钟';
    }
    // dc: 网页版用服务端下发的真实采样间隔（window.__dcSampleMs），不要误写成轮询间隔
    function dcSampleLabel() {
        var ms = Number(window.__dcSampleMs) || 0;
        if (!(ms > 0)) return pollLabel();
        if (ms >= 3600e3 && ms % 3600e3 === 0) return (ms / 3600e3) + ' 小时';
        return Math.round(ms / 60e3) + ' 分钟';
    }

    function loadUI() {
        try { return JSON.parse(localStorage.getItem(UI_KEY)) || null; }
        catch (e) { return null; }
    }
    function saveUI(o) {
        try { localStorage.setItem(UI_KEY, JSON.stringify(o)); } catch (e) {}
    }
// dc: 记住用户手选的「视图 / 榜单」，下次打开面板时还原
    function dcSaveTabs() {
        var u = loadUI() || {};
        u.v = viewMode;
        u.s = scopeMode;
        saveUI(u);
    }

    // ---------- 时间滑块「默认左边界」 ----------
    // 存一个时间戳（= 记下那一刻左把手对应的时间）+ 当时所在页签。
    var FETCH_TIMEOUT_MS = 15000;

    function fetchTop() {
        return new Promise(function (resolve) {
            var url = 'https://cdn.wfsim.app/stats/contributors.json';
            if (bustCache) url += '?_=' + Date.now() + '_' + Math.random();

            GM_xmlhttpRequest({
                method: 'GET',
                url: url,
                timeout: FETCH_TIMEOUT_MS,
                onload: function (res) {
                    if (res.status !== 200) return resolve(null);
                    try {
                        var j = JSON.parse(res.responseText);
                        if (!j || !j.rankings || !Array.isArray(j.rankings.all)) return resolve(null);
                        var list = j.rankings.all;
                        if (list.length < TOP_N) return resolve(null);
                        resolve(list.slice(0, TOP_N).map(function (c) {
                            return {
                                name: dcNameForId(null, c.name),
                                pts: c.points,
                                recent: c.recent,
                                week: c.week,
                                key: c.key,
                                profile: c.profile || null
                            };
                        }));
                    } catch (e) { resolve(null); }
                },
                onerror: function () { resolve(null); },
                ontimeout: function () { resolve(null); }
            });
        });
    }

    function fetchTopFull() {
        return new Promise(function (resolve) {
            var url = 'https://cdn.wfsim.app/stats/contributors.json';
            if (bustCache) url += '?_=' + Date.now() + '_' + (++bustSeq);

            GM_xmlhttpRequest({
                method: 'GET',
                url: url,
                timeout: FETCH_TIMEOUT_MS,
                onload: function (res) {
                    if (res.status !== 200) return resolve(null);
                    try {
                        var j = JSON.parse(res.responseText);
                        if (!j || !j.rankings || !Array.isArray(j.rankings.all)) return resolve(null);

                        var list = j.rankings.all.map(function (c, idx) {
                            return {
                                rank: idx + 1,
                                name: dcNameForId(null, c.name),
                                pts: c.points,
                                week: c.week || 0,
                                recent: c.recent || 0,
                                key: c.key,
                                profile: c.profile || null
                            };
                        });

                        var sumTotal = 0, sumWeek = 0, sumRecent = 0;
                        for (var i = 0; i < list.length; i++) {
                            if (typeof list[i].pts === 'number') sumTotal += list[i].pts;
                            if (typeof list[i].week === 'number') sumWeek += list[i].week;
                            if (typeof list[i].recent === 'number') sumRecent += list[i].recent;
                        }
                        lastGlobalTotals = { total: sumTotal, week: sumWeek, recent: sumRecent };
                        resolve(list);
                    } catch (e) { resolve(null); }
                },
                onerror: function () { resolve(null); },
                ontimeout: function () { resolve(null); }
            });
        });
    }
    function scrapeTop() {
        var rows = document.querySelectorAll('.rank-list .rank-row:not(.rank-head)');
        if (rows.length < TOP_N) return null;
        var out = [];
        for (var i = 0; i < TOP_N; i++) {
            var nameEl = rows[i].querySelector('.rank-name');
            var name = nameEl ? dcShowName(nameEl.textContent.trim()) : '';
            if (!name) name = '匿名';
            var pts = num(rows[i].querySelector('.rank-pts'));
            if (isNaN(pts)) return null;
            out.push({ name: name, pts: pts });
        }
        return out;
    }

    function validEntry(e) {
        return e && typeof e.t === 'number' &&
            (Array.isArray(e.p) || Array.isArray(e.snap));
    }

    function loadHistory() {
        if (memHistory) return memHistory;
        var arr = null;
        try { arr = JSON.parse(localStorage.getItem(STORE_KEY)); } catch (e) { arr = null; }

        if (!Array.isArray(arr)) {
            var old = null;
            try { old = JSON.parse(localStorage.getItem(STORE_KEY_OLD)); } catch (e) { old = null; }
            if (Array.isArray(old)) {
                arr = old.filter(function (e) {
                    return e && typeof e.t === 'number' && Array.isArray(e.snap);
                }).map(function (e) {
                    return {
                        t: e.t,
                        p: e.snap.map(function (r) { return r.pts; }),
                        n: e.snap.map(function (r) { return r.name; })
                    };
                });
                var newest = arr[arr.length - 1];
                if (newest && newest.n) lastNames = newest.n.map(function (x) { return dcShowName(x); });
            }
        }

        if (!Array.isArray(arr)) arr = [];
        arr = arr.filter(validEntry).map(function (e) {
            if (Array.isArray(e.p)) {
                var o = { t: e.t, p: e.p };
                if (e.i) o.i = e.i;
                if (e.x) o.x = e.x;
                if (e.xw) o.xw = e.xw;
                if (e.xr) o.xr = e.xr;
                if (e.nf) o.nf = e.nf;   // ★ 跨天标记必须持久化，否则重载后匿名用户断线失效
                if (e.w) o.w = e.w;
                if (e.r) o.r = e.r;
                if (e.ra) o.ra = e.ra;
                if (e.rw) o.rw = e.rw;
                if (e.rm) o.rm = e.rm;
                if (e.g) o.g = e.g;
                return o;
            }
            return { t: e.t, p: e.snap.map(function (r) { return r.pts; }) };
        });
        memHistory = arr;
        return memHistory;
    }

    function saveHistory(h) {
        memHistory = h;
        try {
            if (KEEP_DAYS > 0) {
                var cutoff = Date.now() - KEEP_DAYS * 86400000;
                h = h.filter(function (e) { return e.t >= cutoff; });
            }
            if (MERGE_GAP_MS > 0) {
                var merged = [];
                for (var i = 0; i < h.length; i++) {
                    if (merged.length && h[i].t - merged[merged.length - 1].t < MERGE_GAP_MS) {
                        merged[merged.length - 1] = h[i];
                    } else merged.push(h[i]);
                }
                h = merged;
            }
            if (h.length > MAX_POINTS) {
                h = compact(h);
                presetToast('历史已分层压缩，保留了更长的跨度');
            }
            if (h.length > HARD_CAP) h = h.slice(h.length - HARD_CAP);
            memHistory = h;
            localStorage.setItem(STORE_KEY, JSON.stringify(h));
        } catch (e) {
            try {
                h = h.slice(Math.floor(h.length / 2));
                memHistory = h;
                localStorage.setItem(STORE_KEY, JSON.stringify(h));
                presetToast('存储写满了，已丢弃最早的一半');
            } catch (e2) {}
        }
    }

    function resample(h, fromT, toT, step) {
        var out = [];
        var bKey = null, bLast = null, bX = 0, bXw = 0, bXr = 0, bNf = 0;
        function flush() {
            if (!bLast) return;
            // ★ 保留桶内「最后一条」完整快照（含 i/w/r），只把时间改成桶起点。
            //   原来是把 p 求平均、丢掉 i/w/r/g 之外的一切 → 压缩一次周榜/月榜/身份全没了，
            //   周榜月榜图和增速图就会「凭空清空」。
            var o = { t: bKey };
            if (bLast.p) o.p = bLast.p;
            if (bLast.i) o.i = bLast.i;
            if (bLast.w) o.w = bLast.w;
            if (bLast.r) o.r = bLast.r;
            if (bLast.ra) o.ra = bLast.ra;
            if (bLast.rw) o.rw = bLast.rw;
            if (bLast.rm) o.rm = bLast.rm;
            if (bLast.g) o.g = bLast.g;
            if (bX) o.x = 1;
            if (bXw) o.xw = 1;
            if (bXr) o.xr = 1;
            if (bNf) o.nf = 1;
            out.push(o);
        }
        for (var i = 0; i < h.length; i++) {
            var e = h[i];
            if (e.t < fromT || e.t >= toT) continue;
            var k = Math.floor(e.t / step) * step;
            if (bKey !== null && k !== bKey) { flush(); bKey = null; bLast = null; }
            if (bKey === null) { bKey = k; bX = 0; bXw = 0; bXr = 0; bNf = 0; }
            bLast = e;
            if (e.x) bX = 1;
            if (e.xw) bXw = 1;
            if (e.xr) bXr = 1;
            if (e.nf) bNf = 1;
        }
        flush();
        return out;
    }

    function compact(h) {
        if (!h.length) return h;
        var newest = h[h.length - 1];
        var t1 = newest.t;
        var tiers = tierList.length ? tierList : parseTierStr(TIER_STR_DEFAULT);
        var out = [];

        // 比第一档还新的数据：原样保留（不重新分桶，保住最新一条的 i/w/r/g）
        var firstFrom = tiers[0].fromMs;
        for (var i = 0; i < h.length; i++) {
            if (h[i].t >= t1 - firstFrom) out.push(h[i]);
        }
        // 各档：lo（更早边界） ~ hi（更新边界），按该档的 step 分桶
        for (var j = 0; j < tiers.length; j++) {
            var hi = t1 - tiers[j].fromMs;
            var lo = (j + 1 < tiers.length) ? t1 - tiers[j + 1].fromMs : -Infinity;
            if (hi <= lo) continue;
            out = out.concat(resample(h, lo, hi, tiers[j].step));
        }

        out.sort(function (a, b) { return a.t - b.t; });
        // 段落边界可能重合：同一时刻只留后一条（信息更全）
        var dedup = [];
        for (var d = 0; d < out.length; d++) {
            if (dedup.length && dedup[dedup.length - 1].t === out[d].t) dedup[dedup.length - 1] = out[d];
            else dedup.push(out[d]);
        }
        return dedup;
    }

    // 获取当前模式下对应的数据字段
    function getCurrentField() {
        if (viewMode === 'global') return 'g';
        // 活跃画像始终用总榜（活跃度=总分的产出）
        if (viewMode === 'activity') return 'p';
        if (viewMode === 'pts' || viewMode === 'rate' || viewMode === 'diff' || viewMode === 'ratio' || viewMode === 'bars') {
            if (scopeMode === 'week') return 'w';
            if (scopeMode === 'month') return 'r';
            return 'p';
        }
        return 'p'; // 饼图默认清总榜
    }

    // 根据字段名获取中文描述
    function getFieldName(field) {
        return field === 'g' ? '全站' : field === 'w' ? '周榜' : field === 'r' ? '月榜' : '总榜';
    }

    // ★ 当前「页签 × 榜单」的中文名（页脚按钮提示、toast 用）。
    //   与顶部按钮文字保持一致，别在别处再写一份，改名字只改这里。
    var VIEW_NAME = {
        rate: '增速', ratio: '相对增速', diff: '分差', pts: '积分',
        bars: '区间柱', pie: '积分分布', activity: '活跃画像', global: '全站算力'
    };
    function tabLabel() {
        var v = VIEW_NAME[viewMode] || viewMode;
        // 全站算力/积分分布/活跃画像 没有榜单之分（顶部榜单按钮是隐藏的）
        if (viewMode === 'global' || viewMode === 'pie' || viewMode === 'activity') return v;
        var s = scopeMode === 'week' ? '周榜' : scopeMode === 'month' ? '月榜' : '总榜';
        return v + '·' + s;
    }
    // ★ 剔除字段：总榜 p 是快照本体（validEntry 靠它判定有效），不能整个 delete——
    // 否则该快照缺 p，相对增速读取 entry.p.length 会报 undefined 错误，重载后整条快照还会被丢弃。
    // 改为把 p 的每个元素置 null（绘图时按空数据处理）；周榜/月榜/全站字段直接删。
    function removeFieldValue(e, f) {
        if (f === 'p') {
            if (Array.isArray(e.p)) {
                for (var i = 0; i < e.p.length; i++) e.p[i] = null;
            }
        } else {
            delete e[f];
        }
    }

    function trimByFraction(frac, fromEnd) {
        var h = loadHistory();
        if (h.length < 2) return;

        var field = getCurrentField();
        var fName = getFieldName(field);

        // ★ 1. 收集所有「含有该字段数据」的有效索引
        var validIndices = [];
        for (var i = 0; i < h.length; i++) {
            if (h[i][field] !== undefined) {
                validIndices.push(i);
            }
        }

        if (validIndices.length === 0) {
            presetToast(fName + '没有数据需要清除');
            return;
        }

        // ★ 2. 按当前有效数据的总量计算需要删掉多少条
        var keepCount = Math.max(1, Math.floor(validIndices.length * (1 - frac)));
        var removeCount = validIndices.length - keepCount;
        if (removeCount <= 0) {
            presetToast('数据量太少，无法清理');
            return;
        }

        var removed = 0;
        // ★ 3. 执行清理（只删字段，不删快照）
        if (fromEnd) {
            // 从尾部（最新）往前删
            for (var i = validIndices.length - 1; i >= keepCount; i--) {
                removeFieldValue(h[validIndices[i]], field);
                removed++;
            }
        } else {
            // 从头部（最早）往后删
            for (var i = 0; i < removeCount; i++) {
                removeFieldValue(h[validIndices[i]], field);
                removed++;
            }
        }

        saveHistory(h);
        render(loadHistory());
        presetToast('已清除 ' + removed + ' 条' + fName + '数据');
    }

    // ★ 按序号剔除：序号 1 = 最新的一条，序号 2 = 倒数第二条……
    // 输入格式：逗号分隔，「减号」表示范围，如 "1,3,5-7"
    function trimByIndexList() {
        var h = loadHistory();
        var field = getCurrentField();
        var fName = getFieldName(field);

        // 收集有效索引（含该字段数据的快照）
        var validIndices = [];
        for (var i = 0; i < h.length; i++) {
            if (h[i][field] !== undefined) validIndices.push(i);
        }
        if (!validIndices.length) {
            presetToast(fName + '没有数据需要清除');
            return;
        }

        var total = validIndices.length;
        var input = window.prompt(
            '当前「' + fName + '」共 ' + total + ' 条数据。\n' +
            '序号 1 = 最新的一条，序号 ' + total + ' = 最早的一条。\n\n' +
            '输入要剔除的序号（逗号分隔，减号表示范围）：\n' +
            '例如  1,3,5-7',
            ''
        );
        if (input == null) return;                 // 点了取消
        input = String(input).trim();
        if (!input) { presetToast('未输入序号'); return; }

        // 统一分隔符：中英文逗号、顿号、分号、空格；全角/其他减号统一成半角
        var tokens = input.replace(/[，、；;\s]+/g, ',').split(',');
        var picked = {};      // 序号 -> true
        var bad = [];         // 无法识别或越界的项

        tokens.forEach(function (tk) {
            if (!tk) return;
            var norm = tk.replace(/[－—–−~～至]/g, '-');
            var m = norm.match(/^(\d+)\s*(?:-\s*(\d+))?$/);
            if (!m) { bad.push(tk); return; }
            var a = parseInt(m[1], 10);
            var b = (m[2] != null) ? parseInt(m[2], 10) : a;
            if (a > b) { var t = a; a = b; b = t; }
            for (var n = a; n <= b; n++) {
                if (n >= 1 && n <= total) picked[n] = true;
                else if (bad.indexOf('#' + n) === -1) bad.push('#' + n);
            }
        });

        var order = Object.keys(picked).map(Number).sort(function (x, y) { return x - y; });
        if (!order.length) {
            presetToast('没有可用的序号' + (bad.length ? '（' + bad.join('、') + ' 无效或超出 1~' + total + '）' : ''));
            return;
        }

        // 从新到旧逐个剔除
        var removed = 0;
        for (var k = 0; k < order.length; k++) {
            var idx = validIndices[total - order[k]];   // 序号 1 -> 最后一个有效索引
            if (idx !== undefined && h[idx] && h[idx][field] !== undefined) {
                removeFieldValue(h[idx], field);
                removed++;
            }
        }

        saveHistory(h);
        render(loadHistory());
        presetToast('已剔除 ' + removed + ' 条' + fName + '数据（序号 ' + order.join(',') + '）' +
                    (bad.length ? '，忽略：' + bad.join('、') : ''));
    }

    // ---------- 公用：图像平滑引擎（增速 / 相对增速 / 全站 / 分差共用） ----------
    /// Return the indexes of a continuous run that survive a vertical pixel budget.
    /// The longest possible chord is chosen from each kept point; every skipped
    /// point stays within tolPx of that chord. Zero tolerance keeps every point.
    function dcChordKeep(points, tolPx) {
        var n = points.length;
        if (n < 3 || !(tolPx > 0)) {
            var all = [];
            for (var a = 0; a < n; a++) all.push(a);
            return all;
        }
        var keep = new Array(n).fill(false);
        keep[0] = true;
        var p = 0;
        while (p < n - 1) {
            var far = p + 1;
            for (var q = n - 1; q >= p + 2; q--) {
                var x1 = points[p].x, y1 = points[p].y;
                var x2 = points[q].x, y2 = points[q].y;
                var dx = x2 - x1;
                if (!(Math.abs(dx) > 1e-9)) continue;
                var fits = true;
                for (var k = p + 1; k < q; k++) {
                    var expected = y1 + (y2 - y1) * (points[k].x - x1) / dx;
                    if (Math.abs(points[k].y - expected) > tolPx) { fits = false; break; }
                }
                if (fits) { far = q; break; }
            }
            keep[far] = true;
            p = far;
        }
        var idx = [];
        for (var i = 0; i < n; i++) if (keep[i]) idx.push(i);
        return idx;
    }

    /// Trace a run as a straight polyline or a shape-preserving cubic through its
    /// kept points. PCHIP tangents go flat at turning points, so a smoothed peak
    /// never rises above its anchors. The path starts with moveTo.
    function dcReadTrace(ctx, points, curve) {
        if (!points.length) return;
        // A point just outside the view clamps onto the same pixel as the first
        // inside point. Keep the later sample at a shared x, then x is strictly increasing.
        var clean = [];
        for (var c = 0; c < points.length; c++) {
            if (!clean.length || points[c].x > clean[clean.length - 1].x + 1e-9) clean.push(points[c]);
            else clean[clean.length - 1] = points[c];
        }
        points = clean;
        ctx.moveTo(points[0].x, points[0].y);
        var n = points.length;
        if (n === 1) return;
        if (!curve || n === 2) {
            for (var z = 1; z < n; z++) ctx.lineTo(points[z].x, points[z].y);
            return;
        }
        var hs = new Array(n - 1), ds = new Array(n - 1);
        for (var i = 0; i < n - 1; i++) {
            hs[i] = points[i + 1].x - points[i].x;
            if (!(hs[i] > 1e-9)) {
                for (var z2 = 1; z2 < n; z2++) ctx.lineTo(points[z2].x, points[z2].y);
                return;
            }
            ds[i] = (points[i + 1].y - points[i].y) / hs[i];
        }
        var m = new Array(n);
        for (var j = 1; j < n - 1; j++) {
            if (ds[j - 1] * ds[j] <= 0) { m[j] = 0; continue; }
            var w1 = 2 * hs[j] + hs[j - 1], w2 = hs[j] + 2 * hs[j - 1];
            m[j] = (w1 + w2) / (w1 / ds[j - 1] + w2 / ds[j]);
        }
        m[0] = ds[0];
        m[n - 1] = ds[n - 2];
        for (var b = 0; b < n - 1; b++) {
            var h = hs[b] / 3;
            ctx.bezierCurveTo(points[b].x + h, points[b].y + m[b] * h,
                points[b + 1].x - h, points[b + 1].y - m[b + 1] * h, points[b + 1].x, points[b + 1].y);
        }
    }

    /// Smooth a continuous run in pixel space without choosing or dropping anchors:
    /// nearby-in-time samples within about the pixel tolerance pull on each other,
    /// larger deviations keep their own weight. Every value moves continuously with
    /// tolerance and window, so dragging the slider deforms the line instead of
    /// flipping it between anchor sets. Returns new point objects; input untouched.
    function dcReadSoftenRun(run, tolPx) {
        var n = run.length;
        if (n < 3 || !(tolPx > 0)) return run;
        var windowMs = Math.max(0, Math.min(12, rateSmoothWindowH)) * 3600e3;
        var half = windowMs / 2;
        if (!(half > 0)) return run;
        var rangeSigma = Math.max(1.5, tolPx * 0.75);
        var out = new Array(n);
        var lo = 0, hi = 0;
        for (var i = 0; i < n; i++) {
            var ti = run[i].t, yi = run[i].y, num = 0, den = 0;
            while (lo < n && run[lo].t < ti - half) lo++;
            if (hi < lo) hi = lo;
            while (hi < n && run[hi].t <= ti + half) hi++;
            for (var j = lo; j < hi; j++) {
                var ws = 1 - Math.abs(run[j].t - ti) / half;
                var dy = (run[j].y - yi) / rangeSigma;
                var w = ws * ws * Math.exp(-dy * dy);
                num += run[j].y * w;
                den += w;
            }
            out[i] = {
                x: run[i].x, y: den > 0 ? num / den : yi, t: run[i].t, raw: run[i].raw, edge: run[i].edge
            };
        }
        return out;
    }

    /// Draw an ordered visible sequence with shared simplification and curves.
    /// Each entry is {x, y, edge}; edge describes the link from the previous
    /// entry: curve (same smoothed run), straight (raw/missing gap), dash (long
    /// data gap), or break (a real discontinuity: nothing is drawn across it).
    function dcReadDrawSeq(ctx, seq, opts) {
        if (!seq.length) return;
        var tolPx = Math.max(0, opts.tolPx || 0);
        var useCurve = !!opts.curve;
        var radius = opts.dotRadius == null ? 1.8 : opts.dotRadius;
        ctx.save();
        ctx.strokeStyle = opts.color;
        ctx.fillStyle = opts.color;
        ctx.lineWidth = opts.lineWidth || 2;
        ctx.lineJoin = 'round';
        ctx.lineCap = 'round';
        var i = 0;
        while (i < seq.length) {
            var first = seq[i];
            if (i > 0) {
                var prevLast = seq[i - 1];
                if (first.edge === 'dash') {
                    ctx.save();
                    ctx.setLineDash([4, 2]);
                    ctx.beginPath();
                    ctx.moveTo(prevLast.x, prevLast.y);
                    ctx.lineTo(first.x, first.y);
                    ctx.stroke();
                    ctx.restore();
                } else if (first.edge === 'straight') {
                    ctx.beginPath();
                    ctx.moveTo(prevLast.x, prevLast.y);
                    ctx.lineTo(first.x, first.y);
                    ctx.stroke();
                }
            }
            var run = [first];
            i++;
            while (i < seq.length && seq[i].edge === 'curve') { run.push(seq[i]); i++; }
            var shape = useCurve ? dcReadSoftenRun(run, tolPx) : run;
            var kept = shape;
            if (!useCurve) {
                var keptIdx = dcChordKeep(run, tolPx);
                kept = [];
                for (var q = 0; q < keptIdx.length; q++) kept.push(run[keptIdx[q]]);
            } else if (radius > 0) {
                // Dots mark the same pixel-budget anchors as the straight mode; the
                // curve itself still passes through every softened sample.
                var dotIdx = dcChordKeep(shape, tolPx);
                var anchors = [];
                for (var d0 = 0; d0 < dotIdx.length; d0++) anchors.push(shape[dotIdx[d0]]);
                kept = anchors;
            }
            if (shape.length > 1) {
                ctx.beginPath();
                dcReadTrace(ctx, shape, useCurve);
                ctx.stroke();
            }
            if (radius > 0) {
                ctx.beginPath();
                for (var d = 0; d < kept.length; d++) {
                    ctx.moveTo(kept[d].x + radius, kept[d].y);
                    ctx.arc(kept[d].x, kept[d].y, radius, 0, Math.PI * 2);
                }
                ctx.fill();
            }
        }
        ctx.restore();
    }

    // ★ 绘图采样间隔抽稀：从最新一条往回，每 k 个原始快照只取最后一个参与计算。
    //   k 按真实采样间隔换算，使跳过后的间隔约为滑块的分钟数；最新一条一定保留，
    //   最早一组保留该组最后一条。纯函数，不改原始历史数组/对象。
    function dcThinByComputeStep(history) {
        if (!history || history.length < 2) return history;
        var stepMin = Math.max(10, Math.min(DC_COMPUTE_STEP_MAX,
            Math.round((dcComputeStepMin || 10) / 10) * 10));
        var sampleMs = Number(window.__dcSampleMs) || 0;
        var sampleMin = sampleMs > 0 ? (sampleMs / 60000) : 10;
        if (!(sampleMin > 0)) sampleMin = 10;
        var k = Math.max(1, Math.ceil(stepMin / sampleMin));
        if (k <= 1) return history;
        var rev = [];
        for (var end = history.length - 1; end >= 0; end -= k) {
            var start = Math.max(0, end - k + 1);
            var keep = history[end];
            var bx = 0, bxw = 0, bxr = 0, bnf = 0;
            for (var j = start; j <= end; j++) {
                var e = history[j];
                if (!e) continue;
                if (e.x) bx = 1;
                if (e.xw) bxw = 1;
                if (e.xr) bxr = 1;
                if (e.nf) bnf = 1;
            }
            if (bx || bxw || bxr || bnf) {
                var copy = {};
                for (var fld in keep) copy[fld] = keep[fld];
                if (bx) copy.x = 1;
                if (bxw) copy.xw = 1;
                if (bxr) copy.xr = 1;
                if (bnf) copy.nf = 1;
                keep = copy;
            }
            rev.push(keep);
        }
        rev.reverse();
        return rev;
    }

    // dc: 按绘图密度抽稀历史（横向 1 像素最多 1 个点），几千条快照也不会反复全量重绘
    function dcThinHistory(history, plotW) {
        var n = history ? history.length : 0;
        if (!n) return history;
        var maxPts = Math.max(180, Math.floor(plotW || 900));
        if (n <= maxPts) return history;
        var step = Math.ceil(n / maxPts);
        var out = [];
        for (var i = 0; i < n; i += step) out.push(history[Math.min(n - 1, i + step - 1)]);
        if (out[out.length - 1] !== history[n - 1]) out.push(history[n - 1]);
        return out;
    }

    // dc: 增速图「线性 / 对数」分界（默认 2000，可在「数据 ▾」里改；存 localStorage）
    function dcGetLogLine() {
        try {
            var v = parseFloat(localStorage.getItem('wfsim-hist-logline-v1'));
            if (v === 0) return 1e9;          // 0 = 永远不用对数段
            if (v >= 500 && v <= 100000) return v;
        } catch (e) {}
        return 2000;
    }

    // dc: 菜单里显示的分界值（1e9 = 已关闭对数段）
    function dcLogLineLabel() {
        var v = dcGetLogLine();
        if (v >= 1e6) return '关闭';
        return (Math.round(v / 100) / 10) + 'k';
    }

    function chooseNiceStep(ideal) {
        if (ideal <= 0) return 1;
        var mag = Math.pow(10, Math.floor(Math.log10(ideal)));
        var norm = ideal / mag;
        if (norm < 1.5) return 1 * mag;
        if (norm < 3) return 2 * mag;
        if (norm < 7) return 5 * mag;
        return 10 * mag;
    }

    // ---------- 公用：纵坐标轴（积分/分差统一逻辑） ----------
    // 横线严格限制在绘图区上下边界内；文本与横线解绑——文本允许越界显示，
    // 但被裁掉一半（越界超过半个字高，基本不可读）就隐藏。
    // 刻度精度：k 1 位小数、万按 wanDec（默认整万）、亿 2 位小数；不做自动升位。
    function buildAxisLabels(ticks, wanDec) {
        return ticks.map(function (tv) {
            if (tv === 0) return '0';
            var neg = tv < 0;
            var a = Math.abs(tv);
            var s;
            if (a >= 1e8) {
                s = (a / 1e8).toFixed(2) + '亿';
            } else if (a >= 1e4) {
                s = (a / 1e4).toFixed(wanDec) + '万';
            } else if (a >= 1000) {
                s = (a / 1e3).toFixed(1) + 'k';
            } else {
                s = String(Math.round(a));
            }
            if (s.indexOf('.') >= 0) {
                s = s.replace(/(\.\d*?)0+([k万亿]?)$/, '$1$2').replace(/\.([k万亿]?)$/, '$1');
            }
            return (neg ? '-' : '') + s;
        });
    }

    function drawYAxisShared(ctx, padL, padT, plotW, plotH, minV, maxV, opts) {
        opts = opts || {};
        var range = maxV - minV;
        if (range <= 0) return;
        var yMap = opts.yAt || function (v) {
            var c = v; if (c < minV) c = minV; if (c > maxV) c = maxV;
            return padT + plotH - ((c - minV) / range) * plotH;
        };

        // ★ 时间选区短于 6 小时：万保留 1 位小数；否则精确到整万
        var selSpan = (curViewT0 != null && curViewT1 != null) ? (curViewT1 - curViewT0) : 0;
        var wanDec = (selSpan > 0 && selSpan < 6 * 3600e3) ? 1 : 0;

        var ticks;
        if (opts.ticks) {
            ticks = opts.ticks.slice();
        } else {
            var maxLines = Math.max(3, Math.min(8, Math.floor(plotH / 32)));
            var step = chooseNiceStep(range / maxLines);
            // 选区 ≥6h 且轴进入万区域：刻度取整万（1万/2万/5万/10万…），保证至少 3 条相邻整万线
            if (wanDec === 0 && maxV >= 1e4) {
                step = Math.max(1e4, Math.ceil(step / 1e4) * 1e4);
                if (range / step < 3) step = 1e4;
            }
            ticks = [];
            var start = Math.ceil(minV / step) * step;
            var v;
            for (v = start; v <= maxV + 1e-9; v += step) ticks.push(v);
        }
        ticks.sort(function (a, b) { return a - b; });

        var labels = opts.fmt ? ticks.map(opts.fmt) : buildAxisLabels(ticks, wanDec);

        ctx.font = '10px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';
        var lastTextY = -999;
        ticks.forEach(function (tv, ti) {
            var y = yMap(tv);
            // 横线：不超出绘图区（竖线范围）
            if (y >= padT - 0.5 && y <= padT + plotH + 0.5) {
                var isZero = opts.highlightZero && Math.abs(tv) < 1e-9;
                ctx.strokeStyle = isZero ? dcCv('grid-zero') : dcCv('grid');
                ctx.lineWidth = isZero ? 1.5 : 1;
                ctx.beginPath();
                ctx.moveTo(padL, y);
                ctx.lineTo(padL + plotW, y);
                ctx.stroke();
            }
            // 文本：越界超过半个字高就隐藏；同轴文本至少间隔 14px
            if (y < padT - 6 || y > padT + plotH + 6) return;
            if (Math.abs(y - lastTextY) < 14) return;
            ctx.fillStyle = opts.highlightZero && Math.abs(tv) < 1e-9 ? dcCv('text') : dcCv('muted');
            var labTxt = labels[ti];
            // ★ dc: 桌面端（padL=52）始终水平；手机端只要这条轴出现 4 字以上标签，
            //   整条轴全部斜排，避免长短标签混排时基线/间距不齐。
            var dcTiltAll = (padL < 45) && labels.some(function (s) { return s.length >= 4; });
            if (dcTiltAll) {
                ctx.save();
                ctx.translate(padL - 4, y);
                ctx.rotate(-Math.PI / 4);
                ctx.font = '9px system-ui, sans-serif';
                ctx.textAlign = 'right';
                ctx.textBaseline = 'top';
                ctx.fillText(labTxt, 0, 0);
                ctx.restore();
            } else {
                ctx.fillText(labTxt, padL - 6, y);
            }
            lastTextY = y;
        });
    }

    // ---------- 画图主入口 ----------
    // dc: 拉服务端汇总的引擎事件；失败就静默，不影响主图
    function loadEngineEvents() {
        try {
            fetch('api/engine-events', { cache: 'no-store' }).then(function (r) {
                if (!r.ok) throw new Error('HTTP ' + r.status);
                return r.json();
            }).then(function (j) {
                if (!j || !j.ok) return;
                engineEvents = Array.isArray(j.events) ? j.events : [];
                engineInfo = j.info || null;
                if (lastRenderHistory && lastRenderHistory.length) render(lastRenderHistory);
            }).catch(function () { /* 服务端未启用该接口时保持无标记 */ });
        } catch (e) { /* ignore */ }
    }

    // dc: 引擎更新竖线。橙虚线=上游已切但 native 未就绪（正在回退），蓝点线=native release 已发布。
    function drawEngineMarks(ctx, padL, padT, plotW, plotH, xAt, t0, t1) {
        if (!engineEvents || !engineEvents.length) return;
        var lastLabelX = -999;
        for (var i = 0; i < engineEvents.length; i++) {
            var ev = engineEvents[i];
            var tt = Number(ev && ev.t);
            if (!isFinite(tt) || tt < t0 || tt > t1) continue;
            var x = xAt(tt);
            if (!isFinite(x) || x < padL - 1 || x > padL + plotW + 1) continue;
            var native = ev.kind === 'native';
            var color = native ? dcRgba('engine-native', 0.78) : dcRgba('engine-upstream', 0.88);
            ctx.save();
            ctx.strokeStyle = color;
            ctx.lineWidth = 1;
            ctx.setLineDash(native ? [2, 3] : [5, 3]);
            ctx.beginPath();
            ctx.moveTo(x, padT + 3);
            ctx.lineTo(x, padT + plotH - 2);
            ctx.stroke();
            ctx.setLineDash([]);
            ctx.fillStyle = color;
            ctx.beginPath();
            ctx.moveTo(x - 3, padT);
            ctx.lineTo(x + 3, padT);
            ctx.lineTo(x, padT + 5);
            ctx.fill();
            // 事件太密时只画线不写标签，避免糊成一团
            if (x - lastLabelX > 58) {
                ctx.save();
                ctx.translate(x + 4, padT + 8);
                ctx.rotate(Math.PI / 2);
                ctx.font = '8px system-ui, sans-serif';
                ctx.textAlign = 'left';
                ctx.textBaseline = 'middle';
                ctx.fillText(native ? 'native' : '上游', 0, 0);
                ctx.restore();
                lastLabelX = x;
            }
            ctx.restore();
        }
    }
    // dc: 底部状态短文案（native 是否就绪）
    function engineStatusText() {
        if (!engineInfo) return "";
        var up = engineInfo.upstream ? String(engineInfo.upstream.engine || "").slice(0, 4) : "";
        var nat = engineInfo.native ? String(engineInfo.native.engine || "").slice(0, 4) : "";
        if (engineInfo.fallback) return "引擎 上游" + up + " · native 未就绪";
        if (nat) return "引擎 " + nat + " · native 就绪";
        return up ? "引擎 上游" + up : "";
    }
    // dc: 匿名用户图像最多只保留当前 UTC 日：旧版跨天合并过的匿名 id 可能有更早的点，
    //     渲染前把非当前 UTC 日的匿名点置空（返回浅拷贝，不改动 lastRenderHistory）。
    function dcFilterAnonHistory(history) {
        if (!history || !history.length) return history;
        var today = utcDay(Date.now());
        var names = {};
        try {
            var savedNames = loadIdNames() || {};
            for (var sid in savedNames) names[sid] = savedNames[sid];
        } catch (e) {}
        var last = history[history.length - 1];
        if (last && last.i) {
            for (var k = 0; k < last.i.length && k < lastNames.length; k++) {
                if (lastNames[k]) names[last.i[k]] = lastNames[k];
            }
        }
        var anonCache = {};
        function isAnonId(id) {
            if (anonCache[id] != null) return anonCache[id];
            return (anonCache[id] = isAnonName(names[id] || ''));
        }
        var changed = false;
        var out = new Array(history.length);
        for (var n = 0; n < history.length; n++) {
            var e = history[n];
            if (!e || !Array.isArray(e.i) || utcDay(e.t) === today) { out[n] = e; continue; }
            var copy = null;
            for (var j = 0; j < e.i.length; j++) {
                var id = e.i[j];
                if (id == null || !isAnonId(id)) continue;
                if (!copy) {
                    copy = {};
                    for (var f in e) copy[f] = e[f];
                    if (Array.isArray(e.p)) copy.p = e.p.slice();
                    if (Array.isArray(e.w)) copy.w = e.w.slice();
                    if (Array.isArray(e.r)) copy.r = e.r.slice();
                }
                if (copy.p && j < copy.p.length) copy.p[j] = null;
                if (copy.w && j < copy.w.length) copy.w[j] = null;
                if (copy.r && j < copy.r.length) copy.r[j] = null;
            }
            if (copy) changed = true;
            out[n] = copy || e;
        }
        return changed ? out : history;
    }

    function drawChart(canvas, history) {
        if (!canvas) return;
        var ctx = canvas.getContext('2d');
        var dpr = window.devicePixelRatio || 1;
        var cssW = canvas.clientWidth;
        var cssH = canvas.clientHeight;
        if (cssW <= 0 || cssH <= 0) return;

        canvas.width = Math.round(cssW * dpr);
        canvas.height = Math.round(cssH * dpr);
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

        var W = cssW, H = cssH;
        // 积分分布 / 积分柱状需要更大的顶部留白来放统计信息
        // ★ dc: 窄屏（手机）把左右留白收紧，绘图区尽量铺满，别浪费横向空间
        var dcNarrow = W < 600;
        var padL = dcNarrow ? 38 : 52, padR = dcNarrow ? 6 : 20, padB = 22;
        var padT = (viewMode === 'pie' || viewMode === 'bars') ? 46 : (viewMode === 'global' ? 6 : (viewMode === 'activity' ? 24 : 16));
        if (viewMode === 'rate') padT += 14;   // dc: 顶部留一条给峰值数字
        var plotW = W - padL - padR;
        history = dcThinByComputeStep(history);   // dc: 按「绘图采样间隔」滑块抽稀参与计算的历史（默认10分钟=不抽）；只影响前端，不改服务端原始快照
        history = dcThinHistory(history, plotW);   // dc: 按密度抽稀展示（降低重绘负载）
        history = dcFilterAnonHistory(history);    // dc: 匿名用户只画当前 UTC 日
        var plotH = H - padT - padB;

        ctx.clearRect(0, 0, W, H);

        if (history.length < 2) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '12px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('再等一会儿就有曲线了（每 ' + dcSampleLabel() + '采样一次）', W / 2, H / 2);
            lastStatsInfo = null;
            renderStatsPanel();
            return;
        }

        var tMin = history[0].t;
        var tMax = history[history.length - 1].t;
        var total = tMax - tMin;

        // ★ 区间柱模式：每个榜单各自记住自己的时间窗口（只在切换榜单/模式时恢复，
        //   否则拖时间滑块后会被旧存档覆盖）；用户没手动调过时用默认规则并随时间推移更新
        if (viewMode === 'bars') {
            var bvState = barsView[scopeMode];
            if (bvState && bvState.touched) {
                if (barsLastScope !== scopeMode) {
                    viewSpanMs = bvState.span;
                    viewEndT = bvState.end;
                }
            } else {
                viewSpanMs = defaultBarsSpan(tMax);
                viewEndT = null;
            }
            barsLastScope = scopeMode;
        } else {
            barsLastScope = null;
        }

        // ★ 无论历史多长，窗口跨度都保持默认（除非拖动滑块）
        if (viewSpanMs == null || viewSpanMs <= 0) viewSpanMs = VIEW_MAX_MS;

        // ★ 不再用 Math.min 限制 viewSpanMs，让它能够完整展示历史（或拖动决定的跨度）
        // 但至少保留 1 分钟
        viewSpanMs = Math.max(viewSpanMs, 60e3);

        if (followLatest || viewEndT == null || viewEndT > tMax) viewEndT = tMax;
        var vT1 = viewEndT;
        var vT0 = vT1 - viewSpanMs;

        if (vT0 < tMin) { vT0 = tMin; }
        // 只有跟随最新时，右端才强制贴到 tMax；
        // 用户手动拖动窗口时，右端可以小于 tMax（进入历史区间）
        if (followLatest) {
            vT1 = tMax;
        } else {
            if (vT1 > tMax) vT1 = tMax;   // 不能超出最新
            if (vT1 < vT0 + 60e3) vT1 = vT0 + 60e3; // 至少 1 分钟
        }

        // dc: 「查看当前UTC日」视图：固定为当前 UTC 日的 24 小时窗口（本地 08:00 至次日 08:00）
        if (dcUtcDayView && viewMode !== 'bars' && viewMode !== 'pie') {
            var dcTodayStart = Math.floor(Date.now() / 86400000) * 86400000;
            vT0 = dcTodayStart;
            vT1 = dcTodayStart + 86400000;
            viewSpanMs = 86400000;
        }

        // ★时间轴记录点：左把手钉在记下的那个时刻上，右端照常跟随最新数据。
        //   区间柱有自己的窗口记忆、积分分布没有时间轴，这两个模式不受影响。
        //   存档按「两组 × 榜单」共用（见 leftMarkSlot），每次绘制都按当前组取对应那一格：
        //   本次会话里拖左把手只写进 leftMarkTemp，不落盘，刷新网页才回到存档值。
        leftMarkT = null;
        if (!dcUtcDayView && viewMode !== 'bars' && viewMode !== 'pie') {
            var lmSlot = leftMarkSlotNow();
            var lmStored = loadLeftMark(viewMode, scopeMode);
            // 存下的时刻已经贴着最新数据（没有可看的跨度）→ 只作废这一格
            if (lmStored != null && lmStored >= tMax - 60e3) {
                clearLeftMark(viewMode, scopeMode);
                lmStored = null;
                delete leftMarkTemp[lmSlot];
                leftMarkAutoCleared = true;
            }
            leftMarkT = (lmSlot in leftMarkTemp) ? leftMarkTemp[lmSlot] : lmStored;
        }
        if (leftMarkT != null && viewMode !== 'bars' && viewMode !== 'pie') {
            if (leftMarkT < tMin) {
                // 记住的时刻比最早一条数据还早（历史被「清除」过）→ 贴着最早数据
                vT0 = tMin;
            } else {
                vT0 = Math.min(leftMarkT, vT1 - 3600e3);
            }
            viewSpanMs = Math.max(60e3, vT1 - vT0);
        }

        curViewT0 = vT0;
        curViewT1 = vT1;

        // ★ 区间柱：周榜/月榜锁死最早可选范围（周一 / 1 号 08:00）
        if (viewMode === 'bars') {
            var bsT = scopeStartT(vT1);
            if (bsT != null && vT0 < bsT) {
                vT0 = bsT;
                if (vT0 >= vT1) vT0 = Math.max(tMin, vT1 - 3600e3);
                curViewT0 = vT0;
            }
            // 记住本榜单的时间窗口，切换榜单/模式后各自恢复
            var prevBars = barsView[scopeMode];
            barsView[scopeMode] = {
                end: vT1,
                span: Math.max(60e3, vT1 - vT0),
                touched: !!(prevBars && prevBars.touched) || barsTouchPending
            };
            barsTouchPending = false;
        }

        // 记录实际窗口跨度（贴边时可能被压缩）
        var actualSpan = vT1 - vT0;
        dcApplyReadability(actualSpan);   // 总滑块按当前选区长度派生容差 / 窗口 / 规则

        var t0 = vT0;
        var t1 = vT1;
        var span = actualSpan;
        var viewT0 = vT0, viewT1 = vT1;

        // ★ 分差模式：把绘图区横向切成两段（近一小时放大）。
        //   右段「最近 1 小时」固定占宽度的 RATE_RECENT_WIDTH_PCT（不随时间窗口缩放），
        //   左段（更早的数据）拿到剩下的宽度、按时间平均展开。
        //   两段之间画一条竖线分界，刻度也按「左段 / 右段」各自生成。
        //   增速图已经不再分区：时间轴线性，只有最新一条保留原始差值。
        var RECENT_WIN = 3600e3;
        var recentPct = (viewMode === 'diff' && !dcUtcDayView) ? (CONFIG.RATE_RECENT_WIDTH_PCT || 0) : 0;
        var recentT0 = t1 - RECENT_WIN;                 // 分界时刻
        var rateSplit = (recentPct > 0.01 && span > RECENT_WIN + 60e3);
        var splitX = 0;
        var xAtRate;
        if (rateSplit) {
            if (recentPct > 0.8) recentPct = 0.8;
            var recentPx = plotW * recentPct;           // 右段像素宽（固定）
            var olderPx = plotW - recentPx;             // 左段像素宽
            var olderMs = recentT0 - t0;
            splitX = padL + olderPx;
            xAtRate = function (t) {
                var tt = t < t0 ? t0 : (t > t1 ? t1 : t);
                if (tt >= recentT0) {
                    return splitX + ((tt - recentT0) / RECENT_WIN) * recentPx;
                }
                return padL + (olderMs > 0 ? ((tt - t0) / olderMs) * olderPx : 0);
            };
        } else {
            recentPct = 0;
            splitX = 0;
            xAtRate = function (t) {
                if (span <= 0) return padL + plotW / 2;
                var tt = t < t0 ? t0 : (t > t1 ? t1 : t);
                return padL + ((tt - t0) / span) * plotW;
            };
        }

        function xAt(t) {
            if (viewMode === 'diff') return xAtRate(t);
            if (span <= 0) return padL + plotW / 2;
            return padL + ((t - t0) / span) * plotW;
        }

        var xAxisOpts = {
            split: rateSplit,
            splitX: splitX,
            splitT: recentT0,
            recentPx: rateSplit ? plotW * recentPct : 0,
            olderPx: rateSplit ? (plotW - plotW * recentPct) : 0
        };

        if (viewMode === 'diff') {
            drawOneDiff(ctx, history, 'up', padL, padR, padT, padB, plotW, plotH, W, H, xAt);
            drawXAxis(ctx, history, padL, padT, padB, plotW, plotH, W, H, xAt, viewT0, viewT1, xAxisOpts);
        } else if (viewMode === 'pie') {
            drawPieChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H);
        } else if (viewMode === 'global') {
            drawGlobalChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt);
            drawXAxis(ctx, history, padL, padT, padB, plotW, plotH, W, H, xAt, viewT0, viewT1);
        } else if (viewMode === 'ratio') {
            drawRatioChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt);
            drawXAxis(ctx, history, padL, padT, padB, plotW, plotH, W, H, xAt, viewT0, viewT1);
        } else if (viewMode === 'bars') {
            // ★ 区间柱：每用户一行，横向区间 = 时间窗口内的积分变化
            drawPtsBars(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H);
        } else if (viewMode === 'activity') {
            // ★ 活跃画像：X=活跃时间，Y=平均效率
            drawActivityChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H);
        } else {
            drawRankChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt);
            drawXAxis(ctx, history, padL, padT, padB, plotW, plotH, W, H, xAt, viewT0, viewT1, xAxisOpts);
        }
        if (viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'global') {
            drawEngineMarks(ctx, padL, padT, plotW, plotH, xAt, viewT0, viewT1);
        }
        // dc: 「查看当前UTC日」心电图视图：在当前最新数据末尾画一条竖线
        if (dcUtcDayView && viewMode !== 'bars' && viewMode !== 'pie' && viewMode !== 'activity') {
            var dcNowX = xAt(tMax);
            if (isFinite(dcNowX)) {
                ctx.save();
                ctx.strokeStyle = dcCv('divider-58');
                ctx.lineWidth = 1;
                ctx.beginPath();
                ctx.moveTo(dcNowX + 0.5, padT);
                ctx.lineTo(dcNowX + 0.5, padT + plotH);
                ctx.stroke();
                ctx.restore();
            }
        }
        renderStatsPanel();
    }

    // ---------- X 轴 ----------
    // opts.split = true 时按「更早段 / 最近 1 小时」分别布刻度：
    //   右段的刻度时刻用 xAt（精确落在分界竖线右侧），左段的刻度用左段自身的线性映射。
    function drawXAxis(ctx, history, padL, padT, padB, plotW, plotH, W, H, xAt, vT0, vT1, opts) {
        var t0 = vT0, t1 = vT1;
        var span = t1 - t0;
        if (span <= 0) return;
        var DAY = 86400000, HOUR = 3600000;

        var split = !!(opts && opts.split);
        var splitX = split ? opts.splitX : 0;
        var splitT = split ? opts.splitT : t1;
        var olderPx = split ? opts.olderPx : plotW;

        // dc: 心电图视角（UTC日）。分界线右侧是前一天数据映射 +24h 画出来的，
        //     时间标签要减一天才是真实时间；左侧是当天，照原样显示。
        var dcAxisEcg = !!dcUtcDayView && !split;
        var dcAxisTNow = history.length ? history[history.length - 1].t : 0;
        function dcAxisReal(ts) {
            return (dcAxisEcg && ts > dcAxisTNow) ? ts - DAY : ts;
        }

        function txAt(ts) { return padL + ((ts - t0) / span) * plotW; }
        // 左半区（更早数据）用的坐标映射：与 xAt 的左段一致
        function lxAt(ts) {
            var om = splitT - t0;
            if (om <= 0) return padL;
            return padL + ((ts - t0) / om) * olderPx;
        }

        // ---- 左段：更早数据的刻度 ----
        var midTicks = [];
        var olderSpan = splitT - t0;
        if (olderSpan > 0) {
            var dayCount = Math.floor(olderSpan / DAY);
            if (dayCount >= 1) {
                var d = new Date(t0);
                d.setHours(0, 0, 0, 0);
                if (d.getTime() < t0) d.setDate(d.getDate() + 1);
                var dayTicks = [], cur = d.getTime();
                while (cur <= splitT) { dayTicks.push(cur); cur += DAY; }

                var stepDays = 1;
                if (dayTicks.length > 10) stepDays = Math.ceil(dayTicks.length / 10);
                for (var i = 0; i < dayTicks.length; i += stepDays) {
                    midTicks.push({ t: dayTicks[i], label: fmtDay(dcAxisReal(dayTicks[i])), align: 'center' });
                }
            } else {
                var stepH = 1, hours = olderSpan / HOUR;
                if (hours > 4) stepH = 2;
                if (hours > 8) stepH = 4;
                if (hours > 24) stepH = 6;

                var dh = new Date(t0);
                dh.setMinutes(0, 0, 0);
                var ct = dh.getTime();
                if (ct < t0) ct += stepH * HOUR;

                while (ct <= splitT) {
                    var hh = new Date(ct).getHours();
                    if (hh % stepH === 0) {
                        midTicks.push({ t: ct, label: fmtHour(dcAxisReal(ct)), align: 'center' });
                    }
                    ct += HOUR;
                }
            }
        }

        // ---- 右段：最近 1 小时内的刻度（按分钟巡游、按像素密度抽稀） ----
        var recentTicks = [];
        if (split && splitX < padL + plotW - 2) {
            var rsSpan = t1 - splitT;
            if (rsSpan > 0) {
                var fmt = function (ts) {
                    var dd = new Date(ts);
                    return ('0' + dd.getHours()).slice(-2) + ':' + ('0' + dd.getMinutes()).slice(-2);
                };
                var seen = {}, cands = [];
                // 整分钟
                for (var cm = 0; cm <= 60; cm++) {
                    var tm = splitT + cm * 60000;
                    if (tm < splitT || tm > t1) continue;
                    seen[tm] = true; cands.push(tm);
                }
                // 15 / 30 / 45 分钟一格
                for (var cq = 0; cq <= 4; cq++) {
                    var tq = splitT + cq * 900000;
                    if (tq < splitT || tq > t1 || seen[tq]) continue;
                    seen[tq] = true; cands.push(tq);
                }
                cands.sort(function (a, b) { return a - b; });
                var lastPix = splitX - 12;          // 与分界线保持距离
                for (var ci = 0; ci < cands.length; ci++) {
                    var ts2 = cands[ci];
                    var px2 = xAt(ts2);
                    if (px2 < splitX + 20) continue;      // 太贴近分界线
                    if (padL + plotW - px2 < 22) continue; // 太贴近右边界
                    if (px2 - lastPix < 40) continue;
                    recentTicks.push({ t: ts2, label: fmt(ts2), align: 'center' });
                    lastPix = px2;
                }
            }
        }

        // ---- 6 / 12 / 18 点细竖线 ----
        var hourMarks = [];
        var dh0 = new Date(t0);
        dh0.setHours(0, 0, 0, 0);
        var dayStart = dh0.getTime();
        for (var dt = dayStart; dt <= t1; dt += DAY) {
            [6, 12, 18].forEach(function (hhv) {
                var ts = dt + hhv * HOUR;
                if (ts < t0 || ts > t1) return;
                if (split && ts >= splitT) return;      // 右段另有一套刻度
                hourMarks.push(ts);
            });
        }

        var finalTicks = [];
        var lastPix2 = -999;

        // dc: 下面要 measureText 算间距，先把字体设好
        ctx.font = '10px system-ui, sans-serif';
        var dcFirstLabel = fmtDayTime(dcAxisReal(t0));
        finalTicks.push({ t: t0, label: dcFirstLabel, align: 'left' });
        lastPix2 = txAt(t0) + ctx.measureText(dcFirstLabel).width + 8;

        midTicks.forEach(function (tk) {
            var tx = split ? lxAt(tk.t) : txAt(tk.t);
            var dcHalf = ctx.measureText(tk.label).width / 2;
            if (tx - dcHalf - lastPix2 < 8) return;
            var rightEdge = split ? splitX : txAt(t1);
            if (rightEdge - tx < 46) return;
            finalTicks.push({ t: tk.t, label: tk.label, align: tk.align, px: tx });
            lastPix2 = tx + dcHalf;
        });

        // dc: 右端时刻标签先算出来，紧挨着它的近一小时刻度就别画了（否则叠字）
        var dcEdgeLabel = split
            ? ('0' + new Date(t1).getHours()).slice(-2) + ':' + ('0' + new Date(t1).getMinutes()).slice(-2)
            : fmtDayTime(dcAxisReal(t1));
        var dcEdgeW = ctx.measureText(dcEdgeLabel).width;
        // dc: 最近一小时只标两个时刻：分界点（一小时前）与最新时刻，中间不再画其他时间标记
        if (split) {
            var dcSplitLab = ('0' + new Date(splitT).getHours()).slice(-2) + ':' + ('0' + new Date(splitT).getMinutes()).slice(-2);
            ctx.font = '10px system-ui, sans-serif';
            var dcSplitW = ctx.measureText(dcSplitLab).width;
            if ((padL + plotW) - (splitX + 4) < dcSplitW + 52) {
                // 右边放不下：把「一小时前」放到虚线左侧，别和右端最新时刻叠在一起
                finalTicks.push({ t: splitT, label: dcSplitLab, align: 'right', px: splitX - 5 });
            } else {
                finalTicks.push({ t: splitT, label: dcSplitLab, align: 'left', px: splitX + 4 });
            }
        }

        // 右端点：分界竖线已经在图上，右端点只写时刻
        finalTicks.push({
            t: t1,
            label: dcEdgeLabel,
            align: 'right',
            px: split ? padL + plotW : txAt(t1)
        });

        ctx.font = '10px system-ui, sans-serif';
        ctx.textBaseline = 'top';
        // ★ 6/12/18 点细竖线
        if (hourMarks.length) {
            ctx.strokeStyle = dcCv('grid-soft');
            ctx.beginPath();
            hourMarks.forEach(function (ts) {
                var tx = txAt(ts);
                ctx.moveTo(tx, padT);
                ctx.lineTo(tx, padT + plotH);
            });
            ctx.stroke();
        }
        finalTicks.forEach(function (tk) {
            var tx = (tk.px != null) ? tk.px : txAt(tk.t);
            ctx.strokeStyle = dcCv('grid-2');
            ctx.beginPath();
            ctx.moveTo(tx, padT);
            ctx.lineTo(tx, padT + plotH);
            ctx.stroke();

            ctx.fillStyle = dcCv('muted');
            ctx.textAlign = tk.align;
            ctx.fillText(tk.label, tx, H - padB + 4);
        });

        // ---- 分界竖线：最近 1 小时的左沿（画在绘图区内部，顶端标注说明）----
        if (split) {
            ctx.save();
            ctx.strokeStyle = dcCv('divider-50');
            ctx.lineWidth = 1;
            ctx.setLineDash([4, 3]);
            ctx.beginPath();
            ctx.moveTo(splitX + 0.5, padT);
            ctx.lineTo(splitX + 0.5, padT + plotH);
            ctx.stroke();
            ctx.restore();

            // 顶端说明：「近一小时」，带半透明底衬，压在曲线和网格之上仍能看清
            ctx.save();
            ctx.font = 'bold 9px system-ui, sans-serif';
            ctx.textBaseline = 'top';
            var lbl = '近一小时放大';
            var tw = ctx.measureText(lbl).width;
            var lh = 11, lpadX = 4, lpadY = 2;
            var boxW = tw + lpadX * 2, boxH = lh + lpadY * 2;
            var bx = splitX + 4, by = padT + 3;
            // 右侧放不下就翻到竖线左边
            if (bx + boxW > padL + plotW - 2) bx = splitX - 4 - boxW;
            if (bx < padL + 2) bx = padL + 2;

            ctx.fillStyle = dcCv('zoom-bg');
            ctx.beginPath();
            var r = 3;
            ctx.moveTo(bx + r, by);
            ctx.lineTo(bx + boxW - r, by);
            ctx.quadraticCurveTo(bx + boxW, by, bx + boxW, by + r);
            ctx.lineTo(bx + boxW, by + boxH - r);
            ctx.quadraticCurveTo(bx + boxW, by + boxH, bx + boxW - r, by + boxH);
            ctx.lineTo(bx + r, by + boxH);
            ctx.quadraticCurveTo(bx, by + boxH, bx, by + boxH - r);
            ctx.lineTo(bx, by + r);
            ctx.quadraticCurveTo(bx, by, bx + r, by);
            ctx.closePath();
            ctx.fill();

            ctx.fillStyle = dcCv('accent');
            ctx.textAlign = 'left';
            ctx.fillText(lbl, bx + lpadX, by + lpadY);
            ctx.restore();
        }

        // dc: 心电图视角：分界线在界面中间时，在分界线左右标出各自日期
        if (dcAxisEcg && dcAxisTNow >= t0 && dcAxisTNow <= t1) {
            var dcDivX = xAt(dcAxisTNow);
            ctx.save();
            ctx.font = 'bold 9px system-ui, sans-serif';
            ctx.textBaseline = 'top';
            var dcLeftDate = fmtDay(dcAxisTNow);
            var dcRightDate = fmtDay(dcAxisTNow - DAY);
            var dcPadX = 4, dcBoxH = 13, dcBoxY = padT + 4;
            var dcLw = ctx.measureText(dcLeftDate).width + dcPadX * 2;
            var dcRw = ctx.measureText(dcRightDate).width + dcPadX * 2;
            if (dcDivX - 4 - dcLw > padL + 2 && dcDivX + 4 + dcRw < padL + plotW - 2) {
                function dcAxisTag(bx, bw, txt, color) {
                    ctx.fillStyle = dcCv('zoom-bg');
                    ctx.beginPath();
                    var rr = 3;
                    ctx.moveTo(bx + rr, dcBoxY);
                    ctx.lineTo(bx + bw - rr, dcBoxY);
                    ctx.quadraticCurveTo(bx + bw, dcBoxY, bx + bw, dcBoxY + rr);
                    ctx.lineTo(bx + bw, dcBoxY + dcBoxH - rr);
                    ctx.quadraticCurveTo(bx + bw, dcBoxY + dcBoxH, bx + bw - rr, dcBoxY + dcBoxH);
                    ctx.lineTo(bx + rr, dcBoxY + dcBoxH);
                    ctx.quadraticCurveTo(bx, dcBoxY + dcBoxH, bx, dcBoxY + dcBoxH - rr);
                    ctx.lineTo(bx, dcBoxY + rr);
                    ctx.quadraticCurveTo(bx, dcBoxY, bx + rr, dcBoxY);
                    ctx.closePath();
                    ctx.fill();
                    ctx.fillStyle = color;
                    ctx.textAlign = 'left';
                    ctx.fillText(txt, bx + dcPadX, dcBoxY + 2);
                }
                dcAxisTag(dcDivX - 4 - dcLw, dcLw, dcLeftDate, dcCv('accent'));
                dcAxisTag(dcDivX + 4, dcRw, dcRightDate, dcCv('muted'));
            }
            ctx.restore();
        }
    }

    function lowerIdxT(arr, v) {   // 第一个 t >= v 的下标
        var lo = 0, hi = arr.length;
        while (lo < hi) { var m = (lo + hi) >> 1; if (arr[m].t < v) lo = m + 1; else hi = m; }
        return lo;
    }
    function upperIdxT(arr, v) {   // 第一个 t > v 的下标
        var lo = 0, hi = arr.length;
        while (lo < hi) { var m = (lo + hi) >> 1; if (arr[m].t <= v) lo = m + 1; else hi = m; }
        return lo;
    }

    function lowerIdx(times, v) {
        var lo = 0, hi = times.length;
        while (lo < hi) { var m = (lo + hi) >> 1; if (times[m] < v) lo = m + 1; else hi = m; }
        return lo;
    }
    function upperIdx(times, v) {
        var lo = 0, hi = times.length;
        while (lo < hi) { var m = (lo + hi) >> 1; if (times[m] <= v) lo = m + 1; else hi = m; }
        return lo;
    }

    // ★ 逐段统计：第 q 项描述「第 q-1 个点 → 第 q 个点」这一段
    function stepStats(arr) {
        var n = arr.length;
        var dv = new Array(n), perMin = new Array(n);
        for (var q = 0; q < n; q++) { dv[q] = null; perMin[q] = null; }
        for (var q2 = 1; q2 < n; q2++) {
            if (arr[q2].v == null || arr[q2 - 1].v == null) continue;
            var dtm = (arr[q2].t - arr[q2 - 1].t) / 60000;
            if (!(dtm > 0)) continue;
            dv[q2] = arr[q2].v - arr[q2 - 1].v;
            perMin[q2] = dv[q2] / dtm;
        }
        return { dv: dv, perMin: perMin };
    }

    // ★ 参照值：邻近若干段（各取 6 段）里正增量的中位数。
    //   用中位数而不是「紧邻的两段」，是为了两件事：
    //     · 相邻段因为缺数据是 null、或者因为重复快照是 0 时，判定不会因此失效；
    //     · 连续两三条一起补分时，参照值仍由周围的正常段落决定。
    function compRef(st, q) {
        var p = st.perMin, buf = [];
        for (var k = q - 6; k <= q + 6; k++) {
            if (k === q || k < 0 || k >= p.length) continue;
            if (p[k] == null || !(p[k] > 0)) continue;
            buf.push(p[k]);
        }
        if (buf.length < 2) return null;
        buf.sort(function (a, b) { return a - b; });
        return buf[Math.floor(buf.length / 2)];
    }

    // ★ 补分判定（只用于豁免名单里的人）：某一段的增量达到邻近段落中位数的 3 倍以上，
    //   就是一次性的补分，不是这一段的真实产出。绝对值太小的波动（<500 分/分钟）不算。
    function isCompStep(st, q) {
        var p = st.perMin;
        if (q < 1 || q >= p.length) return false;
        if (p[q] == null || !(p[q] > 0)) return false;
        if (p[q] < 500) return false;
        var ref = compRef(st, q);
        if (ref == null || !(ref > 0)) return false;
        return p[q] >= 3 * ref;
    }

    // ★ 把被判定为补分的那一段「压回局部节奏」：多出来的分不认，
    //   这一段只按前后两段里较快的那一档计入。返回一条与 arr 等长的等值序列
    //   （只有差分有意义，算增速只看相邻两点的差值，所以首点保留原绝对值不影响结果）。
    function adjustCompSteps(arr) {
        var n = arr.length, out = new Array(n), st = stepStats(arr);
        for (var i = 0; i < n; i++) {
            if (arr[i].v == null) { out[i] = null; continue; }
            if (i === 0 || out[i - 1] == null) { out[i] = arr[i].v; continue; }
            var dv = arr[i].v - arr[i - 1].v;
            if (dv > 0 && isCompStep(st, i)) {
                var dtm = (arr[i].t - arr[i - 1].t) / 60000;
                var ref = compRef(st, i);
                var capDv = (ref != null && ref > 0) ? ref * dtm : dv;
                if (capDv < dv) dv = capDv;
            }
            out[i] = out[i - 1] + dv;
        }
        return out;
    }

    // ★ 榜单开始时刻：周榜 = 本地周一 08:00，月榜 = 本地每月 1 日 08:00，总榜不限
    function scopeStartT(now) {
        if (scopeMode !== 'week' && scopeMode !== 'month') return null;
        var d = new Date(now);
        d.setHours(8, 0, 0, 0);
        if (scopeMode === 'week') {
            var dow = d.getDay();
            d.setDate(d.getDate() - (dow === 0 ? 6 : dow - 1));
        } else {
            d.setDate(1);
        }
        // 还没到本期的清榜时刻 → 用上一期
        if (d.getTime() > now) {
            if (scopeMode === 'week') d.setDate(d.getDate() - 7);
            else d.setMonth(d.getMonth() - 1);
        }
        return d.getTime();
    }

    // ★ 区间柱默认时间跨度：
    //   周榜：清榜 3 天内显示最新 50%，3 天后显示近 3 天
    //   月榜：清榜 10 天内显示最新 50%，10 天后显示近 10 天
    //   总榜：近 14 天
    function defaultBarsSpan(now) {
        var DAY = 86400e3;
        var bs = scopeStartT(now);
        if (bs != null) {
            var elapsed = Math.max(0, now - bs);
            if (scopeMode === 'week') {
                return elapsed <= 3 * DAY ? Math.max(3600e3, elapsed * 0.5) : 3 * DAY;
            }
            if (scopeMode === 'month') {
                return elapsed <= 10 * DAY ? Math.max(3600e3, elapsed * 0.5) : 10 * DAY;
            }
        }
        return 14 * DAY;
    }

    // ---------- 模式：积分 / 增速 ----------
    // ★ 该快照是否为当前视图的「断线点」
    //   x  = 真实数据异常（掉分）→ 所有视图都断
    //   xw = 周榜清榜点 → 只有周榜视图断（总榜/增速保持连续）
    //   xr = 月榜清榜点 → 只有月榜视图断
    //   两个增速图（rate/ratio）用总榜连续数据，跨清榜保持连续，只有真实异常才断。
    function isBreakAt(flags, mode, scope) {
        if (!flags) return false;
        // 两个增速图用总榜连续数据，清榜不影响总分 → 一律不断（真掉分由调用方单独判断）
        if (mode === 'rate' || mode === 'ratio') return false;
        if (flags.x) return true;
        if (scope === 'week') return !!flags.xw;
        if (scope === 'month') return !!flags.xr;
        return false;
    }

    // ★ 跨天断线：未清榜的跨天，实名用户由 reconnectIds 接续，不断线；
    //   匿名用户每天 8 点换 key、匹配不可靠，保险起见断开。
    //   是否匿名用「持久化的 id→名字」判断（名字以「匿名」开头）。
    function isCrossDayBreak(flags, isAnon) {
        return !!(flags && flags.nf && isAnon);
    }

    // 根据持久化的 id→名字映射，判断这些 id 里哪些是匿名用户
    function buildAnonNameSet(ids, nameById) {
        var nmap = null;
        try { nmap = loadIdNames() || {}; } catch (e) { nmap = {}; }
        var out = {};
        for (var i = 0; i < ids.length; i++) {
            var id = ids[i];
            var nm = (nameById && nameById[id]) || nmap[id] || '';
            if (isAnonName(nm)) out[id] = 1;
        }
        return out;
    }

    // ★ 按「当前榜单」重新排名：周榜按 week、月榜按 recent、总榜/增速按 points。
    // 接口只返回一个按总积分排序的列表，周榜/月榜的先后必须自己按对应字段排。
    function rankByCurrentScope(ids, people, lastSnap) {
        if (!lastSnap || !lastSnap.i) return;
        // 优先使用服务端记录的真实名次（含匿名位置）：匿名用户不落个人轨迹，
        // 但名次会留出空缺，滑块覆盖到空缺时只是不画线，不会把后面的人顶上来。
        var rankArr = (scopeMode === 'week') ? lastSnap.rw
                    : (scopeMode === 'month') ? lastSnap.rm
                    : lastSnap.ra;
        if (Array.isArray(rankArr) && rankArr.length === lastSnap.i.length) {
            var rankOf = {};
            for (var rk = 0; rk < lastSnap.i.length; rk++) {
                if (lastSnap.i[rk] != null) rankOf[lastSnap.i[rk]] = rankArr[rk];
            }
            ids.forEach(function (id) {
                people[id].lastRank = rankOf[id] != null ? rankOf[id] : 999999;
            });
            return;
        }
        var valOf = {};
        var iArr = lastSnap.i, pArr = lastSnap.p || [];
        for (var k = 0; k < iArr.length && k < pArr.length; k++) {
            var id = iArr[k], v = null;
            // ★ 榜单只作为「筛选用户」的依据：周榜按周分排、月榜按月分排、总榜按总分排。
            //   增速/相对增速的曲线数据本身始终用总榜连续数据（见 drawRankChart）。
            if (scopeMode === 'week') {
                v = lastSnap.w ? lastSnap.w[k] : null;
            } else if (scopeMode === 'month') {
                v = lastSnap.r ? lastSnap.r[k] : null;
            } else {
                v = pArr[k];
            }
            if (v != null) valOf[id] = v;
        }
        var oldRank = {};
        ids.forEach(function (id) { oldRank[id] = people[id].lastRank || 9999; });

        ids.sort(function (a, b) {
            var va = valOf[a], vb = valOf[b];
            if (va == null && vb == null) return oldRank[a] - oldRank[b];
            if (va == null) return 1;
            if (vb == null) return -1;
            if (vb !== va) return vb - va;
            return oldRank[a] - oldRank[b];   // 同分时沿用原顺序，保证稳定
        });
        ids.forEach(function (id, i) { people[id].lastRank = i + 1; });
    }

    function drawRankChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt) {
        var people = {};
        var lastSnap = history[history.length - 1];

        // dc: 「查看当前UTC日」心电图：前一天点映射到当天 24 小时窗口，当天数据覆盖前一天；
        //     只有 积分（pts）和 增速（rate）这两张按人画线的图生效
        var dcEcgOn = !!dcUtcDayView && (viewMode === 'pts' || viewMode === 'rate');
        var dcEcgDay = 86400000;
        var dcEcgToday = Math.floor(Date.now() / dcEcgDay) * dcEcgDay;
        var dcEcgPrev = dcEcgToday - dcEcgDay;
        var tEcgNow = history.length ? history[history.length - 1].t : 0;
        function dcEcgDt(t) {
            if (!dcEcgOn) return t;
            if (t >= dcEcgToday && t < dcEcgToday + dcEcgDay) return t;
            if (t >= dcEcgPrev && t < dcEcgToday) return t + dcEcgDay;
            return null;
        }

        history.forEach(function (entry, idx) {
            if (!entry.i) return;
            var seenIdSnap = {};
            for (var k = 0; k < entry.p.length && k < entry.i.length; k++) {
                var id = entry.i[k];
                // ★ 同一条快照里同一个 id 只取第一处（历史里已被污染的重复 id 会造成垂直段）
                if (seenIdSnap[id]) continue;
                seenIdSnap[id] = 1;
                if (!people[id]) people[id] = { pts: [], name: '', lastRank: k + 1 };

                var val = null;
                // ★ 增速始终用「总榜连续数据」计算：清榜只重置周/月榜，总分是连续累加的，
                //   所以增速曲线在清榜前后保持连续（不再被清榜抹掉）。
                if (viewMode === 'rate') {
                    val = entry.p[k];
                } else if (scopeMode === 'week') {
                    val = entry.w ? entry.w[k] : null;
                } else if (scopeMode === 'month') {
                    val = entry.r ? entry.r[k] : null;
                } else {
                    val = entry.p[k];
                }

                if (val == null) continue;

                people[id].pts.push({
                    t: entry.t, v: val,
                    pv: entry.p[k],          // 原始总分（判断是否真的掉分）
                    x: entry.x ? 1 : 0,
                    xw: entry.xw ? 1 : 0,
                    xr: entry.xr ? 1 : 0,
                    nf: entry.nf ? 1 : 0,    // 跨天标记（匿名用户跨天要断线）
                    dt: dcEcgDt(entry.t),
                    dcLayer: dcEcgOn ? (entry.t >= dcEcgToday ? 'cur' : (entry.t >= dcEcgPrev ? 'prev' : '')) : ''
                });
                people[id].lastRank = k + 1;
            }
        });

        var ids = Object.keys(people).map(Number);
        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('暂无数据（历史里没有身份信息，可能是老版本数据）',
                         padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // ★ 周榜/月榜：按「当前榜单」的数值重新排名（而不是沿用总榜名次），
        // 这样第 1~N 名筛选、图例顺序、颜色都对应周榜/月榜自身的排名。
        rankByCurrentScope(ids, people, lastSnap);

        ids.sort(function (a, b) {
            return people[a].lastRank - people[b].lastRank;
        });

        var lo = Math.max(1, Math.min(showFrom, showTo));
        var hi = Math.max(showFrom, showTo);
        ids = ids.filter(function (id) {
            var r = people[id].lastRank;
            return r >= lo && r <= hi;
        });

        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('当前范围（第 ' + lo + '~' + hi + ' 名）里没有数据',
                         padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // ★ 名字源优先级：接口 lastNames（record 写入）> 实时 DOM 兜底
        var nameById = {};
        if (lastSnap && lastSnap.i) {
            for (var k2 = 0; k2 < lastSnap.i.length; k2++) {
                var nm = lastNames[k2];
                if (nm) nameById[lastSnap.i[k2]] = nm;
            }
        }

        // 只有接口名字缺失时，才用 DOM 补缺（不覆盖已有）
        var needDom = ids.some(function (id) {
            return !nameById[id];
        });
        if (needDom && lastSnap && lastSnap.i) {
            var domNames = [];
            document.querySelectorAll('.rank-list .rank-name').forEach(function (el) {
                domNames.push(el.textContent.trim());
            });
            for (var k3 = 0; k3 < lastSnap.i.length && k3 < domNames.length; k3++) {
                if (!nameById[lastSnap.i[k3]] && domNames[k3]) {
                    nameById[lastSnap.i[k3]] = domNames[k3];
                }
            }
        }

        // ★ 匿名用户集合：跨天时这些人要断线（key 每天 8 点轮换，匹配不可靠）
        var anonSet = buildAnonNameSet(ids, nameById);

        ids.forEach(function (id) {
            people[id].name = dcNameForId(id, nameById[id]);
            var rmk = loadRemarks()[id];
            if (rmk && rmk.text) {
                people[id].name = rmk.text;   // 备注直接覆盖原名
                people[id].isRemark = true;   // 用于斜体显示
            }
        });

        // ★ 颜色按用户 id 固定：改变名次筛选或切换模式后，同一个用户颜色不变
        var colorMap = assignColors(ids);
        ids.forEach(function (id) {
            people[id].color = colorMap[id];
        });

        lastPeopleList = ids.map(function (id) {
            return {
                id: id, name: people[id].name, rank: people[id].lastRank,
                color: people[id].color, isRemark: !!people[id].isRemark
            };
        });

        if (viewMode === 'rate') {
            var STEP_CAP = CONFIG.RATE_STEP_CAP_PER_MIN || 2000;   // 非榜一「孤立」单段上限；连续高速保留
            ids.forEach(function (id) {
                var arr = people[id].pts;
                if (!arr.length) return;
                var ts = arr.map(function (p) { return p.t; });
                var vals = arr.map(function (p) { return p.v; });
                var out = new Array(arr.length);

                // ★ 先标出「不可信的跳变」：单段增量折成每分钟后超过上限（= 故障补分、
                //   跨天匹配错人、或者某一轮漏采后一次性补上的分），或者增量为负（= 清榜）。
                //   判据用的是用户给的规律：除榜一外，任何人每分钟增长不会超过 2000 分。
                //   榜一不受此限制（他就是榜一，允许跑得比上限快）。
                var isTop1 = isExemptId(id, people[id].lastRank);
                // ★ dc: 先算出每段速率；2000/分钟上限只用来识别「孤立」补分尖峰。
                //   连续多段都超过上限 = 真实持续高速（总榜第二确实能长时间跑 4000+/分），
                //   旧逻辑一律丢弃，曲线就只剩 100 多的低速段。
                var perMinArr = new Array(arr.length);
                for (var q0 = 1; q0 < arr.length; q0++) {
                    if (arr[q0].v == null || arr[q0 - 1].v == null) continue;
                    var dtq0 = (arr[q0].t - arr[q0 - 1].t) / 60000;
                    if (!(dtq0 > 0)) continue;
                    perMinArr[q0] = (arr[q0].v - arr[q0 - 1].v) / dtq0;
                }
                var badStep = new Array(arr.length).fill(false);
                for (var q = 1; q < arr.length; q++) {
                    var perMin = perMinArr[q];
                    if (perMin == null) continue;
                    if (perMin < 0) { badStep[q] = true; continue; }        // 清榜/回退
                    if (isTop1 || perMin <= STEP_CAP) continue;
                    // 邻段速率（前后各 3 段，约 ±30 分钟）——用中位数比较，避免被尖峰本身带偏
                    var nbRates = [];
                    for (var qn = Math.max(1, q - 3); qn <= Math.min(arr.length - 1, q + 3); qn++) {
                        if (qn === q) continue;
                        if (perMinArr[qn] != null && perMinArr[qn] > 0) nbRates.push(perMinArr[qn]);
                    }
                    nbRates.sort(function (a, b) { return a - b; });
                    var nbMed = nbRates.length ? nbRates[Math.floor(nbRates.length / 2)] : 0;
                    // 只比邻段高 3 倍以内的，视为同一段持续行情；远高于邻段且邻段很低才是补分
                    if (perMin > Math.max(nbMed * 3, STEP_CAP)) badStep[q] = true;
                }

                // ★ 豁免名单里的人不受 2000 分/分钟上限约束，但仍要过滤「补分」：
                //   某一段的增量是前后两段的 3 倍以上 → 多出来的分不认，压回局部节奏。
                var valsUse = isTop1 ? adjustCompSteps(arr) : vals;

                // ★ 极值兜底：豁免用户的中位增速（只取正增量段）。
                //   补分判定偶有漏网（比如连续几段一起补、或者前后段全是重复快照的 0），
                //   这时单点会大到 3 万/分钟，把整张图的纵轴拉爆、别人全挤成一条贴底直线。
                var medRate = 0;
                if (isTop1) {
                    var stM = stepStats(arr), bufM = [];
                    for (var qm = 1; qm < stM.perMin.length; qm++) {
                        var pmM = stM.perMin[qm];
                        if (pmM != null && pmM > 0) bufM.push(pmM);
                    }
                    if (bufM.length) {
                        bufM.sort(function (a, b) { return a - b; });
                        medRate = bufM[Math.floor(bufM.length / 2)];
                    }
                }

                // ★ 平滑窗口由图像平滑总控 / 逐项滑块给到小时数；相邻两段折成样本后按三角核的平方加权。
                //   时间轴纯线性，只有最新一条取原始相邻差值；0 小时则整条线都不做时间平滑。
                var SMOOTH_OFF = !(rateSmoothWindowH > 0);
                var SMOOTH_WIN_MS = Math.max(0, Math.min(12, rateSmoothWindowH)) * 3600e3;
                // 对称：前后各占一半；向后看：前面最多 30 分钟（小窗口取 1/4）。
                // 总滑块在这两端之间连续配比（对称 → 联动 → 向后），不会在某个窗口长度突然改规则。
                var symPast = SMOOTH_WIN_MS / 2;
                var fwdPast = Math.min(SMOOTH_WIN_MS / 4, 30 * 60e3);
                var SMOOTH_PAST_MS = symPast * (1 - rateSmoothRuleMix) + fwdPast * rateSmoothRuleMix;
                var SMOOTH_FUTURE_MS = SMOOTH_WIN_MS - SMOOTH_PAST_MS;

                // 每段（相邻两点之间）先折成「分/分钟」作为加权样本。
                // 用 valsUse：豁免用户的补分段已被压回局部节奏，不会把窗口整体抬高。
                var segs = [];
                for (var qs = 1; qs < arr.length; qs++) {
                    if (arr[qs].v == null || arr[qs - 1].v == null) continue;
                    if (valsUse[qs] == null || valsUse[qs - 1] == null) continue;
                    if (arr[qs].t - arr[qs - 1].t > CONFIG.DASH_GAP_MS) continue;   // 跨缺口
                    var dtS = (arr[qs].t - arr[qs - 1].t) / 60000;
                    if (!(dtS > 0)) continue;
                    var rs = (valsUse[qs] - valsUse[qs - 1]) / dtS;
                    if (!(rs >= 0)) continue;                                        // 清榜/回退
                    if (badStep[qs]) continue;                                        // 只跳过孤立补分/错配尖峰
                    segs.push({ m: (arr[qs].t + arr[qs - 1].t) / 2, r: rs });
                }
                var wAt = function (tSeg, tPoint) {
                    var dtSeg = tSeg - tPoint;
                    var half = dtSeg < 0 ? SMOOTH_PAST_MS : SMOOTH_FUTURE_MS;
                    var wg = 1 - Math.abs(dtSeg) / half;
                    return wg > 0 ? wg * wg : 0;
                };

                var prevValidT = null;
                var slo = 0, shi = 0;
                for (var i = 0; i < arr.length; i++) {
                    // 窗口指针只向前推进（segs 已按时间升序）
                    while (slo < segs.length && segs[slo].m < arr[i].t - SMOOTH_PAST_MS) slo++;
                    while (shi < segs.length && segs[shi].m <= arr[i].t + SMOOTH_FUTURE_MS) shi++;
                    if (shi < slo) shi = slo;

                    if (arr[i].v == null) { out[i] = null; continue; }
                    // ★ 数据缺口 > 3 小时：缺口后第一个增速值被稀释（增量摊到整段缺口上），
                    //   置空不画，改由虚线直接跨接缺口两端
                    if (prevValidT != null && arr[i].t - prevValidT > CONFIG.DASH_GAP_MS) {
                        out[i] = null;
                        prevValidT = arr[i].t;
                        continue;
                    }

                    if (SMOOTH_OFF || i === arr.length - 1) {
                        // —— 最新一条：用未经平滑/容差/补分压缩的原始相邻差值 ——
                        var pv = (i > 0) ? arr[i - 1].v : null;
                        var cv = arr[i].v;
                        var dtMinR = (i > 0) ? (arr[i].t - arr[i - 1].t) / 60000 : 0;
                        if (pv == null || cv == null || !(dtMinR > 0)) {
                            out[i] = null;
                            prevValidT = arr[i].t;
                            continue;
                        }
                        out[i] = (cv - pv) / dtMinR;
                        if (!(out[i] > 0)) out[i] = null;
                    } else {
                        // —— 更早的点：原始相邻差值作为常驻基准，窗口内的样本按规则加权融入 ——
                        //   基准权重 1 让窗口从很短逐渐变长时邻居权重从 0 连续增长，
                        //   不会在「窗口里刚好有/没有相邻段」之间整条线跳变；抽稀后没有邻居也仍有原始差值。
                        var num = 0, den = 0;
                        var pvFb = (i > 0) ? arr[i - 1].v : null;
                        var cvFb = arr[i].v;
                        var dtMinFb = (i > 0) ? (arr[i].t - arr[i - 1].t) / 60000 : 0;
                        if (pvFb != null && cvFb != null && dtMinFb > 0 && (cvFb - pvFb) > 0) {
                            num = (cvFb - pvFb) / dtMinFb;
                            den = 1;
                        }
                        for (var s = slo; s < shi; s++) {
                            var wSeg = wAt(segs[s].m, arr[i].t);
                            if (wSeg <= 0) continue;
                            num += segs[s].r * wSeg;
                            den += wSeg;
                        }
                        out[i] = den > 0 ? num / den : null;
                    }
                    // ★ 极值兜底：超过该用户中位增速 10 倍、且绝对值 >5000 的单点 → 置空
                    // ★ dc: 孤立尖峰已由 badStep 剔除；不再按中位增速倍数砍持续高速，避免 4000+/分被抹掉
                    prevValidT = arr[i].t;
                }

                for (var j = 0; j < arr.length; j++) {
                    arr[j].v = out[j];
                }
            });
        }

        var allVals = [];
        ids.forEach(function (id) {
            people[id].pts.forEach(function (p) {
                if (p.v == null) return;
                if (dcEcgOn) {
                    if (p.dt == null) return;
                    // 前一天的曲线只保留最新数据右侧还没被覆盖的部分
                    if (p.dcLayer === 'prev' && p.dt <= tEcgNow) return;
                    if (p.dt < curViewT0 || p.dt > curViewT1) return;
                } else if (p.t < curViewT0 || p.t > curViewT1) return;
                allVals.push(p.v);
            });
        });
        if (!allVals.length) {
            ids.forEach(function (id) {
                people[id].pts.forEach(function (p) {
                    if (p.v != null) allVals.push(p.v);
                });
            });
        }

        var minV, maxV;
        // ★ 增速轴（专用分段映射）：
        //   · 2400 以上：对数段。只有真的有数据超过 2400 时才启用，占绘图区高度 20%，
        //     最大值顶在绘图区顶部，不留余量。
        //   · 0~1200：线性压缩段，占「2400 以下段」高度的 30%，所以横线相应变密。
        //   · 1200~2400：占「2400 以下段」剩下的 70%。
        //   · 数据整个落在 1200 以下：退化回普通线性铺满（压缩段没有意义）。
        var RATE_LOGLINE = dcGetLogLine();   // dc: 线性/对数分界（「数据 ▾」可配置，默认 2000）
        var RATE_COMPTOP = 2000;   // dc: 压缩段取消（与对数线同值，配合下面 COMP_PCT=1）
        var RATE_LOG_PCT = 0.20;   // 对数段占绘图区高度的比例（按需）
        var RATE_COMP_PCT = 1.0;   // dc: 不再压缩，0~2000 铺满线性段
        var rateDataMax = 0;
        var rateUseLog = false, rateUseComp = false;
        var rateLogTopH = 0;       // 对数段高度（像素）
        var rateSubH = 0;          // 2400 以下段高度（像素）
        var rateCompH = 0;         // 1200 以下压缩段高度（像素）
        if (viewMode === 'rate') {
            rateDataMax = Math.max.apply(null, allVals);
            if (!(rateDataMax > 0)) rateDataMax = 1;
            minV = 0;
            maxV = rateDataMax;                  // 最大值顶到顶部，不留余量
            // dc: 纯线性时 2k 以上那截要占的高度比例
            var dcNeed = rateDataMax > RATE_LOGLINE
                ? (rateDataMax - RATE_LOGLINE) / rateDataMax : 0;
            rateUseLog = dcNeed > 0.45;   // dc: 溢出不到一半就直接线性铺到底
            rateUseComp = rateDataMax > RATE_COMPTOP;
            rateLogTopH = rateUseLog
                ? plotH * Math.min(0.16, Math.max(0.06, dcNeed * 0.45)) : 0;   // dc: 对数段收紧，别把顶端拉开
            rateSubH = plotH - rateLogTopH;
            rateCompH = rateUseComp ? rateSubH * RATE_COMP_PCT : rateSubH;
        } else {
            minV = Math.min.apply(null, allVals);
            maxV = Math.max.apply(null, allVals);
            if (minV === maxV) { minV -= 1; maxV += 1; }
            var padV = (maxV - minV) * 0.08;
            minV -= padV; maxV += padV;
        }

        var yAt = function (v) {
            if (v < minV) v = minV;
            if (v > maxV) v = maxV;
            if (viewMode !== 'rate') {
                return padT + plotH - ((v - minV) / (maxV - minV)) * plotH;
            }
            var h;
            if (!rateUseLog) {   // dc: 无对数段时线性到底
                h = (v / maxV) * plotH;                                  // 全在 1200 以下：线性铺满
            } else if (false) {   // dc: 旧压缩段已取消
                h = 0;                      // 压缩段
            } else if (!rateUseLog || v <= RATE_LOGLINE) {
                var upV = rateUseLog ? RATE_LOGLINE : maxV;              // 这一段的上界值
                var upH = rateUseLog ? rateSubH : plotH;                 // 这一段的上界高度
                h = (v / RATE_LOGLINE) * rateSubH;   // dc: 分界以下线性铺满，和上面的对数段首尾相接
            } else {
                var den = Math.log(maxV / RATE_LOGLINE);
                var d = den > 1e-6 ? (Math.log(v / RATE_LOGLINE) / den) : 1;
                h = rateSubH + d * rateLogTopH;                          // 对数段
            }
            return padT + plotH - h;
        };



        // 增速线的平滑统一交给 dcReadDrawSeq：像素预算决定保留哪些拐点，
        // 时间平滑只负责先算出每个采样点的增速；显示形状交给弦误差与保形曲线。

        // ★ 纵轴：与分差模式共用同一套逻辑
        // 增速模式：分度值只有 .2k / .1k 两档，横线间距一致；1k 以下显示 0.xk；
        // 数据范围小到几十时统一改用整数刻度
        var rateTicks = null, rateFmt = null;
        if (viewMode === 'rate') {
            rateFmt = function (v) {
                if (v === 0) return '0';
                if (v >= 1000) {
                    var kk = (v / 1000).toFixed(1);
                    if (kk.indexOf('.') >= 0) kk = kk.replace(/\.0$/, '');
                    return kk + 'k';
                }
                return '0.' + Math.round(v / 100) + 'k';
            };
            if (rateDataMax < 200) {
                // 数据小到几十：统一用整数刻度
                var rst = chooseNiceStep(rateDataMax / 4);
                if (rst < 2) rst = 2;
                rateTicks = [];
                for (var rv = 0; rv <= maxV + 1e-9; rv += rst) rateTicks.push(rv);
                rateFmt = function (v) { return String(Math.round(v)); };
            } else if (!rateUseLog) {   // dc: 无对数段时线性刻度到底
                // 全在 1200 以下：线性铺满，0.1k / 0.2k 等间距
                var rstep = RATE_LOGLINE >= 4500 ? 1000 : (RATE_LOGLINE >= 3200 ? 500 : (RATE_LOGLINE >= 1200 ? 200 : 100));   // dc: 刻度步长按分界取，保持 6~10 档   // dc: 线性刻度步长随最大值放大
                rateTicks = [];
                for (var rw = 0; rw <= maxV + 1e-9; rw += rstep) rateTicks.push(rw);
            } else {
                // 分段轴：0~2400 每 0.2k 一条（压缩段因此显得更密），
                // 2400 以上按 3/4/5/6/8/10/12k… 递进
                rateTicks = [];
                var rTop = rateUseLog ? RATE_LOGLINE : maxV;
                var dcrStep = RATE_LOGLINE >= 4500 ? 1000 : (RATE_LOGLINE >= 3200 ? 500 : (RATE_LOGLINE >= 1200 ? 200 : 100));
                for (var r2 = 0; r2 <= rTop + 1e-9; r2 += dcrStep) rateTicks.push(r2);
                if (rateUseLog) {
                    var geo = [2.5, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128];
                    for (var gi = 0; gi < geo.length; gi++) {
                        if (geo[gi] * 1000 <= RATE_LOGLINE) continue;   // dc: 分界以下归线性段
                        var gv = geo[gi] * 1000;
                        if (gv >= maxV * 0.97) break;   // dc: 离峰值太近的刻度不画，免得和峰值标注叠在一起
                        rateTicks.push(gv);
                    }
                }
            }
        }
        drawYAxisShared(ctx, padL, padT, plotW, plotH, minV, maxV, {
            yAt: yAt,
            ticks: rateTicks,
            fmt: rateFmt
        });

        // ★ 峰值标注：当前时间窗口里的最大值落在对数段（>2400）时，
        //   在对数轴上单独把它标出来，突出这次补分的实际高度。
        if (viewMode === 'rate' && rateUseLog && rateDataMax > RATE_LOGLINE) {
            var yPeak = yAt(rateDataMax);
            var peakTxt = rateFmt(rateDataMax);
            ctx.save();
            ctx.strokeStyle = dcCv('accent-22');
            ctx.lineWidth = 1;
            ctx.setLineDash([3, 3]);
            ctx.beginPath();
            ctx.moveTo(padL, yPeak);
            ctx.lineTo(padL + plotW, yPeak);
            ctx.stroke();
            ctx.setLineDash([]);
            ctx.strokeStyle = dcCv('accent');
            ctx.lineWidth = 1.5;
            ctx.beginPath();
            ctx.moveTo(padL - 3, yPeak);
            ctx.lineTo(padL + 6, yPeak);
            ctx.stroke();
            // dc: 峰值数字挪到纵轴刻度列的正上方（顶部留白条里、右对齐），
            //     再往上抬一点，别和最高的那条刻度数字叠在一起
            ctx.font = 'bold 10px system-ui, sans-serif';
            ctx.textAlign = 'right';
            ctx.textBaseline = 'middle';
            ctx.fillStyle = dcCv('accent');
            ctx.fillText(peakTxt, padL - 6, Math.max(8, padT - 12));
            ctx.textAlign = 'left';
            ctx.restore();
        }

        ids.forEach(function (id) {
            var color = people[id].color || COLOR_A[0];
            var pts = people[id].pts;
            var rateTolPx = RATE_SMOOTH_ENABLED ? plotH * RATE_SMOOTH_TOLERANCE_PX : 0;
            var tLastPt = pts.length ? pts[pts.length - 1].t : 0;
            var rawRecentT = tLastPt;   // 线性时间轴上只有最新一条保持原始值
            var dcLayers = dcEcgOn ? ['prev', 'cur'] : [null];

            dcLayers.forEach(function (layerName) {
                var firstIn = -1, lastIn = -1;
                for (var fi = 0; fi < pts.length; fi++) {
                    var pfi = pts[fi];
                    if (dcEcgOn) {
                        if (pfi.dcLayer !== layerName || pfi.dt == null) continue;
                        if (layerName === 'prev' && pfi.dt <= tEcgNow) continue;
                        if (pfi.dt >= curViewT0 && pfi.dt <= curViewT1) {
                            if (firstIn < 0) firstIn = fi;
                            lastIn = fi;
                        }
                    } else if (pfi.t >= curViewT0 && pfi.t <= curViewT1) {
                        if (firstIn < 0) firstIn = fi;
                        lastIn = fi;
                    }
                }
                if (firstIn < 0) return;

                var drawFrom = Math.max(0, firstIn - 1);
                var drawTo = Math.min(pts.length - 1, lastIn + 1);
                if (dcEcgOn) {
                    while (drawFrom < firstIn && (pts[drawFrom].dcLayer !== layerName || pts[drawFrom].dt == null ||
                            (layerName === 'prev' && pts[drawFrom].dt <= tEcgNow))) drawFrom++;
                    while (drawTo > lastIn && (pts[drawTo].dcLayer !== layerName || pts[drawTo].dt == null ||
                            (layerName === 'prev' && pts[drawTo].dt <= tEcgNow))) drawTo--;
                }

                var seq = [];
                for (var i = drawFrom; i <= drawTo; i++) {
                    if (dcEcgOn && pts[i].dcLayer !== layerName) continue;
                    if (pts[i].v == null) continue;
                    var x = xAt(dcEcgOn ? pts[i].dt : pts[i].t);
                    var y = yAt(pts[i].v);
                    var edge = 'break';
                    if (seq.length) {
                        var prevPv = null;
                        for (var bk = i - 1; bk >= drawFrom; bk--) {
                            if (dcEcgOn && pts[bk].dcLayer !== layerName) continue;
                            if (pts[bk].pv != null) { prevPv = pts[bk].pv; break; }
                        }
                        var brk = !!(pts[i].x && prevPv != null && pts[i].pv != null && pts[i].pv < prevPv * 0.5);
                        brk = brk || isCrossDayBreak(pts[i], anonSet[id]);
                        var prevSeq = seq[seq.length - 1];
                        if (brk) edge = 'break';
                        else if (pts[i].t - prevSeq.t > CONFIG.DASH_GAP_MS) edge = 'dash';
                        else if (prevSeq.raw + 1 !== i) edge = 'straight';
                        else if (pts[i].t >= rawRecentT || prevSeq.t >= rawRecentT) edge = 'straight';
                        else edge = 'curve';
                    }
                    seq.push({ x: x, y: y, t: pts[i].t, raw: i, edge: edge });
                }
                if (!seq.length) return;

                ctx.save();
                ctx.beginPath();
                ctx.rect(padL, padT, plotW, plotH);
                ctx.clip();
                dcReadDrawSeq(ctx, seq, {
                    tolPx: rateTolPx, curve: !!dcReadCurve, color: color, dotRadius: 1.8
                });
                ctx.restore();
            });
        });
    }

    // ★ 取最后一条快照里「按当前榜单排序」的第 n 位
    function scopeRankArray(entry) {
        if (!entry) return null;
        return (scopeMode === 'week') ? entry.rw
             : (scopeMode === 'month') ? entry.rm
             : entry.ra;
    }
    function scopeRankedEntry(entry, rank) {
        if (!entry || !entry.i) return null;
        var src = (scopeMode === 'week') ? (entry.w ? entry.w : null)
                : (scopeMode === 'month') ? (entry.r ? entry.r : null)
                : entry.p;
        if (!src) return null;
        var rankArr = scopeRankArray(entry);
        if (Array.isArray(rankArr) && rankArr.length === entry.i.length) {
            for (var rk = 0; rk < entry.i.length; rk++) {
                if (rankArr[rk] === rank && entry.i[rk] != null) {
                    return { v: src[rk], id: entry.i[rk], name: dcNameForId(entry.i[rk], lastNames[rk]) };
                }
            }
            return null;
        }
        var arr = [];
        for (var k = 0; k < src.length && k < entry.i.length; k++) {
            if (src[k] == null) continue;
            arr.push({ v: src[k], id: entry.i[k], name: dcNameForId(entry.i[k], lastNames[k]) });
        }
        arr.sort(function (x, y) { return y.v - x.v; });
        return arr[rank - 1] || null;
    }

    // 显示名：优先用备注（备注直接覆盖原名），否则用接口名字
    // 返回 { name, isRemark }，isRemark 用于斜体显示
    function displayNameInfo(rank) {
        var h = lastRenderHistory || [];
        var lastE = h.length ? h[h.length - 1] : null;
        var hit = scopeRankedEntry(lastE, rank);
        var nm = hit ? dcNameForId(hit.id, hit.name) : (dcShowName(lastNames[rank - 1]) || ('第' + rank + '名'));
        if (hit && hit.id != null) {
            var r = loadRemarks()[hit.id];
            if (r && r.text) return { name: r.text, isRemark: true };
        }
        return { name: nm, isRemark: false };
    }
    function displayNameAt(rank) {
        return displayNameInfo(rank).name;
    }
    // 生成用于 HTML 的名字片段（备注斜体）
    function displayNameHtml(rank) {
        var info = displayNameInfo(rank);
        if (info.isRemark) {
            return '<i style="font-style:italic;color:var(--gold,#e8c37a);">' + info.name + '</i>';
        }
        return info.name;
    }

    // dc: 「查看当前UTC日」心电图共用：前一天点映射到当天 24 小时窗口，当天数据覆盖前一天
    function dcEcgCtx(history) {
        var day = 86400000;
        var today = Math.floor(Date.now() / day) * day;
        var prev = today - day;
        var c = {
            on: !!dcUtcDayView,
            day: day,
            today: today,
            prev: prev,
            tNow: history.length ? history[history.length - 1].t : 0
        };
        c.dt = function (t) {
            if (!c.on) return t;
            if (t >= c.today && t < c.today + day) return t;
            if (t >= c.prev && t < c.today) return t + day;
            return null;
        };
        c.layer = function (t) {
            if (!c.on) return '';
            if (t >= c.today) return 'cur';
            if (t >= c.prev) return 'prev';
            return '';
        };
        c.visible = function (t) {
            var d = c.dt(t);
            if (d == null) return false;
            if (c.layer(t) === 'prev' && d <= c.tNow) return false;
            return d >= curViewT0 && d <= curViewT1;
        };
        return c;
    }

    // ---------- 模式：分差 ----------
    function drawOneDiff(ctx, history, which, padL, padR, padT, padB, plotW, plotH, W, H, xAt) {
        var a = Math.min(diffFrom, diffTo);
        var b = Math.max(diffFrom, diffTo);
        var dcEcg = dcEcgCtx(history);

        // ★ 分差改为「按 id 锚定」：先在最新一条快照里按当前榜单排序，取第 a / 第 b 位是谁，
        //   然后沿历史追这两个人的积分相减。这样中途名次交叉、互相反超时，
        //   分差自然穿过 0 变成负数，才是真实的领先/落后关系。
        //   （旧做法是每个快照各自重排后取第 a / b 位再相减，结构上恒 ≥ 0，永远看不到负数。）
        function scopeSrcOf(entry) {
            return (scopeMode === 'week') ? (entry.w ? entry.w : null)
                 : (scopeMode === 'month') ? (entry.r ? entry.r : null)
                 : entry.p;
        }
        // 在给定快照里按当前榜单取第 rank 位，返回 { id, v }
        function rankInEntry(entry, rank) {
            var src = scopeSrcOf(entry);
            if (!src || !entry.i) return null;
            var rankArr = (scopeMode === 'week') ? entry.rw
                        : (scopeMode === 'month') ? entry.rm
                        : entry.ra;
            if (Array.isArray(rankArr) && rankArr.length === entry.i.length) {
                for (var rk = 0; rk < entry.i.length; rk++) {
                    if (rankArr[rk] === rank && entry.i[rk] != null) {
                        return { v: src[rk], id: entry.i[rk] };
                    }
                }
                return null;
            }
            var arr = [];
            var lim = Math.min(src.length, entry.i.length);
            for (var k = 0; k < lim; k++) {
                if (src[k] == null || entry.i[k] == null) continue;
                arr.push({ v: src[k], id: entry.i[k] });
            }
            arr.sort(function (x, y) { return y.v - x.v; });
            return arr[rank - 1] || null;
        }
        // 取某人在给定快照里的当前榜单积分（该人不在榜上 → null）
        function valOfId(entry, id) {
            var src = scopeSrcOf(entry);
            if (!src || !entry.i || id == null) return null;
            var lim = Math.min(src.length, entry.i.length);
            for (var k = 0; k < lim; k++) {
                if (entry.i[k] === id) return (src[k] == null ? null : src[k]);
            }
            return null;
        }

        var anchorEntry = history.length ? history[history.length - 1] : null;
        var hitA = anchorEntry ? rankInEntry(anchorEntry, a) : null;
        var hitB = anchorEntry ? rankInEntry(anchorEntry, b) : null;
        var idA = hitA ? hitA.id : null;
        var idB = hitB ? hitB.id : null;

        // ★ 两个锚点就是同一个人（a、b 都超出当前榜单长度时常见）→ 直线 0，没有意义
        if (idA != null && idB != null && idA === idB) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('第 ' + a + ' 名与第 ' + b + ' 名是同一个用户', padL + plotW / 2, padT + plotH / 2);
            lastDiffStats = null;
            lastDiffAnchor = null;
            return;
        }

        var vals = [];
        history.forEach(function (entry) {
            // ★ 锚点本人在这条快照里查不到（清榜后榜单变短 / 该人被清出榜）→ null 并断线，
            //   不拿别人的分顶上来，免得把「换人了」画成「分差突变」
            if (idA == null || idB == null) { vals.push(null); return; }
            if (!scopeSrcOf(entry)) { vals.push(null); return; }
            var va = valOfId(entry, idA);
            var vb = valOfId(entry, idB);
            if (va == null || vb == null) { vals.push(null); return; }
            vals.push(va - vb);   // ★ 允许为负：负 = 原来第 a 名的人反被 b 超过
        });

        // 锚定的两个 id 存到全局，图例直接用，避免两边各算一遍算错名字
        lastDiffAnchor = { a: a, b: b, idA: idA, idB: idB };

        // ★ 计算图例统计数据（只基于当前窗口内的点）
        // dc: 「查看当前UTC日」心电图：前一天映射到当天窗口，只统计可见部分；
        //     「当前值 / 1小时前」优先取当天这一层，避免被前一天末尾段干扰
        var validVals = [];
        var dcCurVals = [];
        for (var k = 0; k < vals.length; k++) {
            if (vals[k] === null) continue;
            if (!dcEcg.visible(history[k].t)) continue;
            var dk = dcEcg.dt(history[k].t);
            validVals.push({ t: dk, v: vals[k] });
            if (dcEcg.layer(history[k].t) === 'cur') dcCurVals.push({ t: dk, v: vals[k] });
        }
        var statVals = (dcEcg.on && dcCurVals.length) ? dcCurVals : validVals;



        // ★ Y 轴和最大最小值基于当前窗口内的点（UTC日心电图只取可见部分）
        var inWin = [];
        for (var wi = 0; wi < vals.length; wi++) {
            if (vals[wi] == null) continue;
            if (dcEcg.on) {
                if (!dcEcg.visible(history[wi].t)) continue;
            } else if (history[wi].t < curViewT0 || history[wi].t > curViewT1) continue;
            inWin.push(vals[wi]);
        }
        var all = inWin.length ? inWin : vals.filter(function (v) { return v !== null; });
        if (!all.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('暂无数据', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        var rawMax = Math.max.apply(null, all);
        var rawMin = Math.min.apply(null, all);

        // ★ 图例统计（此时 rawMax / rawMin 已就绪）
        if (statVals.length > 0) {
            var currentDiff = statVals[statVals.length - 1].v;

            var t1v = statVals[statVals.length - 1].t;
            var oneHourAgo = t1v - 3600000;
            var pastDiff = null;
            for (var k2 = statVals.length - 1; k2 >= 0; k2--) {
                if (statVals[k2].t <= oneHourAgo) { pastDiff = statVals[k2].v; break; }
            }
            if (pastDiff === null && statVals.length > 0) pastDiff = statVals[0].v;

            lastDiffStats = {
                current: currentDiff,
                max: rawMax,
                min: rawMin,
                change1h: currentDiff - pastDiff
            };
        } else {
            lastDiffStats = null;
        }

        // ★ 给头尾加上 15% 的额外留白，让极值不贴边
        var padV = (rawMax - rawMin) * 0.15 || 10;
        var maxV = rawMax + padV;
        var minV = rawMin - padV;

        function yAt(v) {
            return padT + plotH - ((v - minV) / (maxV - minV)) * plotH;
        }

        // 分差图的标题只在下方图例里保留一次；画布内不再重复画同一对名字和名次。

        // ★ 纵轴：与积分模式共用同一套逻辑；0 线金色高亮
        drawYAxisShared(ctx, padL, padT, plotW, plotH, minV, maxV, { highlightZero: true });

        var color = COLOR_UP;
        var xs = new Array(history.length);
        for (var xi = 0; xi < history.length; xi++) {
            var dtx = dcEcg.dt(history[xi].t);
            xs[xi] = xAt(dtx != null ? dtx : history[xi].t);
        }

        // ★ 窗口内首尾索引，前后各多画一个窗口外点
        // dc: 「查看当前UTC日」心电图：前一天点映射到当天同位置，当天数据覆盖前一天；
        //     分层画线，前一天只画尚未被当天覆盖的末尾段（dt > 当前时刻）
        var diffAnon = false;
        (function () {
            var snap = history[history.length - 1];
            if (!snap || !snap.i) return;
            var infoA = displayNameInfo(a), infoB = displayNameInfo(b);
            diffAnon = isAnonName(infoA.name) || isAnonName(infoB.name);
        })();
        var dcLayers = dcEcg.on ? ['prev', 'cur'] : [null];

        // 分差与其余三图共用弦误差去抖：像素预算是总览里显示的容差，保留点之间画保形曲线。
        // 最近一小时放大段与断点、缺口、缺失段不参与容差合并。
        var diffTolPx = plotH * DIFF_SMOOTH_TOLERANCE_PX;
        var rawRecentT0 = Infinity;
        if (!dcEcg.on && CONFIG.RATE_RECENT_WIDTH_PCT > 0 &&
            curViewT1 - curViewT0 > 3600e3 + 60e3) {
            rawRecentT0 = curViewT1 - 3600e3;
        }

        ctx.save();
        ctx.beginPath();
        ctx.rect(padL, padT, plotW, plotH);
        ctx.clip();

        dcLayers.forEach(function (layerName) {
            var firstIn = -1, lastIn = -1;
            for (var fi = 0; fi < history.length; fi++) {
                if (dcEcg.on) {
                    if (dcEcg.layer(history[fi].t) !== layerName) continue;
                    var dfi = dcEcg.dt(history[fi].t);
                    if (dfi == null) continue;
                    if (layerName === 'prev' && dfi <= dcEcg.tNow) continue;
                    if (dfi < curViewT0 || dfi > curViewT1) continue;
                } else if (history[fi].t < curViewT0 || history[fi].t > curViewT1) continue;
                if (firstIn < 0) firstIn = fi;
                lastIn = fi;
            }
            if (firstIn < 0) return;

            var drawFrom = Math.max(0, firstIn - 1);
            var drawTo = Math.min(history.length - 1, lastIn + 1);
            var seq = [];
            for (var i = drawFrom; i <= drawTo; i++) {
                if (vals[i] == null) continue;
                if (dcEcg.on) {
                    if (dcEcg.layer(history[i].t) !== layerName) continue;
                    var dti = dcEcg.dt(history[i].t);
                    if (dti == null) continue;
                    if (layerName === 'prev' && dti <= dcEcg.tNow) continue;
                }
                var x = xs[i], y = yAt(vals[i]);
                var edge = 'break';
                if (seq.length) {
                    var prevSeq = seq[seq.length - 1];
                    var brk = isBreakAt(history[i], 'diff', scopeMode) || isCrossDayBreak(history[i], diffAnon);
                    if (brk) edge = 'break';
                    else if (history[i].t - prevSeq.t > CONFIG.DASH_GAP_MS) edge = 'dash';
                    else if (prevSeq.raw + 1 !== i) edge = 'straight';
                    else if (history[i].t >= rawRecentT0 || prevSeq.t >= rawRecentT0) edge = 'straight';
                    else edge = 'curve';
                }
                seq.push({ x: x, y: y, t: history[i].t, raw: i, edge: edge });
            }
            if (!seq.length) return;
            dcReadDrawSeq(ctx, seq, {
                tolPx: diffTolPx, curve: !!dcReadCurve, color: color, dotRadius: 2
            });
        });
        ctx.restore();
    }

    // ---------- 模式：相对增速 ----------
    function drawRatioChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt) {
        if (history.length < 2) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '12px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('至少需要两个快照才能算增量', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        var people = {};
        var lastSnap = history[history.length - 1];
        var dcEcg = dcEcgCtx(history);

        history.forEach(function (entry) {
            if (!entry.i || !entry.p) return;
            var seenIdSnap2 = {};
            for (var k = 0; k < entry.p.length && k < entry.i.length; k++) {
                var id = entry.i[k];
                if (seenIdSnap2[id]) continue;   // 同快照重复 id 只取第一处
                seenIdSnap2[id] = 1;
                // ★ 相对增速用总榜连续数据（清榜只重置周/月榜，总分连续，曲线因此连续）
                var v = entry.p[k];
                if (v == null) continue;
                if (!people[id]) people[id] = { pts: [], name: '', lastRank: k + 1 };
                people[id].pts.push({ t: entry.t, v: v });
                people[id].lastRank = k + 1;
            }
        });

        var ids = Object.keys(people).map(Number);
        // ★ 按当前榜单（周榜）自身排名，而不是沿用榜单位次
        rankByCurrentScope(ids, people, lastSnap);
        ids.sort(function (a, b) { return people[a].lastRank - people[b].lastRank; });

        var lo = Math.max(1, Math.min(showFrom, showTo));
        var hi = Math.max(showFrom, showTo);
        ids = ids.filter(function (id) {
            var r = people[id].lastRank;
            return r >= lo && r <= hi;
        });

        if (!ids.length) return;

        var nameById = {};
        if (lastSnap && lastSnap.i) {
            for (var k2 = 0; k2 < lastSnap.i.length && k2 < lastNames.length; k2++) {
                nameById[lastSnap.i[k2]] = lastNames[k2];
            }
        }
        ids.forEach(function (id) {
            people[id].name = dcNameForId(id, nameById[id]);
            var rmk2 = loadRemarks()[id];
            if (rmk2 && rmk2.text) {
                people[id].name = rmk2.text;   // 备注直接覆盖原名
                people[id].isRemark = true;
            }
        });

        // ★ 相对增速：每个人过去 1 小时内的总分增量占全站（全体用户）这 1 小时增量的百分比
        var series = [];
        ids.forEach(function () {
            series.push(new Array(history.length).fill(null));
        });

        var LOOKBACK_MS = 60 * 60 * 1000;

        // ★ 分母：全站总积分 entry.g.t（与分子同为总榜口径，清榜不影响）
        // gPre[q] = 位置 q 之前（含）最近一个带 g.t 的快照下标（没有则为 -1）
        var gPre = new Array(history.length).fill(-1);
        var lastG = -1;
        for (var q = 0; q < history.length; q++) {
            if (history[q].g && typeof history[q].g.t === 'number') lastG = q;
            gPre[q] = lastG;
        }

        // ★ 全站增速下限：服务器异常导致全站算力极低时分母失真，
        //   算出的百分比会离谱（几十上百倍），直接不画，用虚线跨接前后正常点
        var MIN_GLOBAL_RATE_PER_MIN = 1000;   // 分/分钟

        // ★ 豁免用户的「补分段」预算：某一段增量是前后两段的 3 倍以上 → 这一段的分
        //   不是真实产出，不进分子（否则豁免用户也会被补分刷出假高峰）
        var compStepSet = {};
        ids.forEach(function (pid) {
            if (!isExemptId(pid, people[pid].lastRank)) return;
            var pa = people[pid].pts, stC = stepStats(pa), setC = {};
            for (var qc = 1; qc < pa.length; qc++) {
                if (isCompStep(stC, qc)) setC[pa[qc].t] = true;
            }
            compStepSet[pid] = setC;
        });

        for (var i = 0; i < history.length; i++) {
            var currT = history[i].t;
            var loIdx = lowerIdxT(history, currT - LOOKBACK_MS);
            // 采样时刻会带几秒漂移：窗口起点常常落在上一条之后，lowerIdxT 这时
            // 会返回当前帧自己（i - loIdx = 0），整条线就被跳空了。退一条快照兜底。
            if (loIdx >= i) loIdx = i - 1;
            if (loIdx < 0 || i - loIdx < 1) continue;
            // ★ 缺口 > 3 小时后第一个点（值被稀释）→ 置空，虚线跨接
            if (i > 0 && history[i].t - history[i - 1].t > CONFIG.DASH_GAP_MS) continue;

            // 全站增量 = 窗口末端全站总积分 − 窗口起点
            var totalGlobalDelta = 0;
            var gNowI = gPre[i];
            var gBaseI = gPre[loIdx];
            if (gNowI !== -1 && gBaseI !== -1 && gNowI > gBaseI) {
                totalGlobalDelta = history[gNowI].g.t - history[gBaseI].g.t;
            }

            // ★ 全站算力异常（低于 1k/分钟）→ 分母不可信，跳过这个点
            if (totalGlobalDelta > 0) {
                var windowMin = (history[gNowI].t - history[gBaseI].t) / 60000;
                if (windowMin > 0 && (totalGlobalDelta / windowMin) < MIN_GLOBAL_RATE_PER_MIN) {
                    continue;
                }
            }

            var userDeltas = {};
            ids.forEach(function(pid){ userDeltas[pid] = 0; });

            for (var j = loIdx + 1; j <= i; j++) {
                var prev = history[j - 1];
                var next = history[j];
                for (var a = 0; a < ids.length; a++) {
                    var pid = ids[a];
                    var pCur = people[pid].pts;
                    var vPrev = null, vNext = null;
                    for (var m = 0; m < pCur.length; m++) {
                        if (pCur[m].t === prev.t) vPrev = pCur[m].v;
                        if (pCur[m].t === next.t) vNext = pCur[m].v;
                    }
                    if (vPrev != null && vNext != null) {
                        var d2 = vNext - vPrev;
                        // ★ 与增速同一条判据：单段增量折成每分钟超过上限（榜一除外）的，
                        //   是故障补分 / 跨天错配，不是真的产出，不能进分子（进了分子就会
                        //   凭空刷出一个 100% 以上的占比）
                        var dtMin2 = (next.t - prev.t) / 60000;
                        var cap2 = isExemptId(pid, people[pid].lastRank)
                            ? Infinity : (CONFIG.RATE_STEP_CAP_PER_MIN || 2000);
                        if (d2 > 0 && dtMin2 > 0 && (d2 / dtMin2) <= cap2 &&
                            !(compStepSet[pid] && compStepSet[pid][next.t])) userDeltas[pid] += d2;
                    }
                }
            }

            if (totalGlobalDelta > 0) {
                for (var b = 0; b < ids.length; b++) {
                    var pid2 = ids[b];
                    if (!(userDeltas[pid2] > 0)) continue;   // dc: 测不到增量时留空，别把线扎到 0
                    series[b][i] = Math.min(100, (userDeltas[pid2] / totalGlobalDelta) * 100);
                }
            }
        }

        // ★ 可见报错：相对增速出现超过 100% 的值（正常不可能——分母是全站全体用户增量）
        var ratioOverflow = false;
        for (var ow = 0; ow < series.length && !ratioOverflow; ow++) {
            for (var ov = 0; ov < series[ow].length; ov++) {
                if (series[ow][ov] != null && series[ow][ov] > 100) { ratioOverflow = true; break; }
            }
        }

        // dc: 「查看当前UTC日」心电图：Y 轴只统计可见部分（当天层 + 前一天未覆盖的末尾段）
        var allVals = [];
        series.forEach(function (s) {
            for (var si = 0; si < s.length; si++) {
                var v = s[si];
                if (v == null) continue;
                if (dcEcg.on && !dcEcg.visible(history[si].t)) continue;
                allVals.push(v);
            }
        });
        if (!allVals.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('这段时间内没有积分增长', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // ★ 相对增速轴：同样只在数据真的超过线性上限（50%）时才启用对数段，
        //   否则纯线性铺满，避免顶部空出一块
        var RATIO_LIN_MAX = 50;
        var ratioDataMax = Math.max.apply(null, allVals);
        if (ratioDataMax <= 0) ratioDataMax = 1;
        var minV = 0;
        var maxV = ratioDataMax * 1.1;
        var ratioUseLog = ratioDataMax > RATIO_LIN_MAX;

        var yAt = function (v) {
            if (v < minV) v = minV;
            if (v > maxV) v = maxV;
            if (!ratioUseLog) return padT + plotH - (v / maxV) * plotH;
            var h = ratioToPix(v, maxV, plotH);
            return padT + plotH - h;
        };

        // 相对增速沿用上面算好的 1 小时占比；容差点与曲线由 dcReadDrawSeq 统一处理。
        var ratioTolPx = RATIO_SMOOTH_ENABLED ? plotH * RATIO_SMOOTH_TOLERANCE_PX : 0;

        ctx.fillStyle = dcCv('muted');
        ctx.font = '10px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';

        var ratioTickStep = 0;
        var ticks;
        if (ratioUseLog) {
            ticks = [0, 10, 20, 30, 40, 50];
            var ratioTopTick = Math.floor(maxV / 10) * 10;
            if (ratioTopTick > 50) ticks.push(ratioTopTick);
        } else {
            // 线性轴的档位跟着数据最大值走：小比例时固定从 10% 起会被全部滤掉，
            // 只剩 0% 一条，看起来就像没有纵坐标。
            ratioTickStep = chooseNiceStep(maxV / 5);
            if (!(ratioTickStep > 0)) ratioTickStep = 1;
            ticks = [];
            for (var ratioTickI = 0; ratioTickI * ratioTickStep <= maxV + 1e-9; ratioTickI++) {
                ticks.push(ratioTickI * ratioTickStep);
            }
        }
        var uniqueTicks = [];
        ticks.forEach(function(v) {
            if (v <= maxV && uniqueTicks.indexOf(v) === -1) uniqueTicks.push(v);
        });
        ticks = uniqueTicks.sort(function(a, b) { return a - b; });

        ticks.forEach(function (v) {
            var y = yAt(v);
            ctx.strokeStyle = dcCv('grid');
            ctx.beginPath();
            ctx.moveTo(padL, y);
            ctx.lineTo(padL + plotW, y);
            ctx.stroke();
            ctx.fillText((Math.round(v * 100) / 100) + '%', padL - 6, y);
        });

        // ★ 颜色按用户 id 固定（与积分/增速图一致）
        var colorMap2 = assignColors(ids);
        ids.forEach(function (id) {
            people[id].color = colorMap2[id];
        });

        // ★ 匿名用户集合：跨天时这些人要断线
        var anonSet2 = buildAnonNameSet(ids, nameById);

        // dc: 「查看当前UTC日」心电图：前一天映射到当天窗口，当天数据覆盖前一天；分层绘制
        var dcLayers = dcEcg.on ? ['prev', 'cur'] : [null];
        ids.forEach(function (id, idx) {
            var color = people[id].color || COLOR_A[idx % COLOR_A.length];
            var vals = series[idx];

            dcLayers.forEach(function (layerName) {
                var firstIn = -1, lastIn = -1;
                for (var fi = 0; fi < history.length; fi++) {
                    if (dcEcg.on) {
                        if (dcEcg.layer(history[fi].t) !== layerName) continue;
                        var dfi = dcEcg.dt(history[fi].t);
                        if (dfi == null) continue;
                        if (layerName === 'prev' && dfi <= dcEcg.tNow) continue;
                        if (dfi < curViewT0 || dfi > curViewT1) continue;
                    } else if (history[fi].t < curViewT0 || history[fi].t > curViewT1) continue;
                    if (firstIn < 0) firstIn = fi;
                    lastIn = fi;
                }
                if (firstIn < 0) return;

                var drawFrom = Math.max(0, firstIn - 1);
                var drawTo = Math.min(history.length - 1, lastIn + 1);
                var seq = [];
                for (var i = drawFrom; i <= drawTo; i++) {
                    var v = vals[i];
                    if (v == null) continue;
                    if (dcEcg.on) {
                        if (dcEcg.layer(history[i].t) !== layerName) continue;
                        var dti = dcEcg.dt(history[i].t);
                        if (dti == null) continue;
                        if (layerName === 'prev' && dti <= dcEcg.tNow) continue;
                    }
                    var x = xAt(dcEcg.on ? dcEcg.dt(history[i].t) : history[i].t);
                    var y = yAt(v);
                    var edge = 'break';
                    if (seq.length) {
                        var prevSeq = seq[seq.length - 1];
                        if (isBreakAt(history[i], 'ratio', scopeMode) ||
                            isCrossDayBreak(history[i], anonSet2[id])) edge = 'break';
                        else if (history[i].t - prevSeq.t > CONFIG.DASH_GAP_MS) edge = 'dash';
                        else if (prevSeq.raw + 1 !== i) edge = 'straight';
                        else edge = 'curve';
                    }
                    seq.push({ x: x, y: y, t: history[i].t, raw: i, edge: edge });
                }
                if (!seq.length) return;

                ctx.save();
                ctx.beginPath();
                ctx.rect(padL, padT, plotW, plotH);
                ctx.clip();
                dcReadDrawSeq(ctx, seq, {
                    tolPx: ratioTolPx, curve: !!dcReadCurve, color: color, dotRadius: 1.8
                });
                ctx.restore();
            });
        });

        // ★ 颜色已在绘制前按用户 id 固定分配（这里不再覆盖）

        lastPeopleList = ids.map(function (id) {
            return {
                id: id, name: people[id].name, rank: people[id].lastRank,
                color: people[id].color, isRemark: !!people[id].isRemark
            };
        });

        // ★ 相对增速异常警告（最后画，保证在最上层可见）
        if (ratioOverflow) {
            ctx.save();
            ctx.fillStyle = dcCv('danger-bg');
            ctx.strokeStyle = dcCv('danger');
            ctx.lineWidth = 1;
            var warnText = '⚠ 相对增速异常：出现超过 100% 的值（分母可能缺失或异常）';
            ctx.font = 'bold 11px system-ui, sans-serif';
            var tw = ctx.measureText(warnText).width;
            var wx = padL + plotW / 2;
            var wy = padT + 10;
            ctx.beginPath();
            ctx.rect(wx - tw / 2 - 8, wy - 10, tw + 16, 20);
            ctx.fill();
            ctx.stroke();
            ctx.fillStyle = dcCv('danger-text');
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText(warnText, wx, wy);
            ctx.restore();
        }
    }

    // 积分分布：竖条图，用户选区由底部双滑块控制
    var distFrom = 1, distTo = 30;
    var distLogScale = true;    // 纵轴：对数 / 线性
    var distBars = [];          // 命中测试用：{x0,x1,rank,name,value}
    var distPick = null;        // { idx } 当前选中的柱子（名次）
    var distHoverRank = null;   // 鼠标悬停的柱子
    var globalSyncDistUI = null;
    var globalSetDist = null;   // dc: 给积分分布设名次范围
    var globalSyncDiffPickers = null;   // dc: 分差名次下拉框的选项和标签

    // 区间柱模式：每个榜单独立的时间窗口 { end, span, touched }
    var barsView = {};
    var barsLastScope = null;
    var barsTouchPending = false;
    var BARS_DEFAULT_SPAN = 14 * 86400e3;

    // 积分柱状（横向区间柱）：状态
    var ptsBarLog = true;
    var ptsBarWindowMs = 14 * 86400e3;   // 默认从现在往前 14 天
    var ptsRows = [];                     // 命中测试：{y0,y1,rank,...}
    var ptsPickRank = null;
    var ptsHoverRank = null;

    // 活跃画像：命中测试点 + 悬停高亮
    var actPoints = [];
    var actHoverId = null;
    var actLogScale = true;     // 活跃画像横轴（平均效率）：对数 / 线性

    // ★ 当前榜单的用户列表（完整榜单，全部用户）
    function buildDistItems() {
        var items = [];
        var lb = lastFullLeaderboard;
        if (!lb || !lb.length) return items;
        for (var j = 0; j < lb.length; j++) {
            var u = lb[j];
            var val;
            if (scopeMode === 'week') val = u.week;
            else if (scopeMode === 'month') val = u.recent;
            else val = u.pts;
            if (val == null || val <= 0) continue;
            items.push({ id: null, name: dcShowName(u.name) || '匿名', value: val });
        }
        items.sort(function (a, b) { return b.value - a.value; });
        for (var k = 0; k < items.length; k++) items[k].rank = k + 1;
        return items;
    }
    function distItemCount() {
        return buildDistItems().length;
    }

    // 统计信息（HTML 覆盖层，可选中复制）
    var lastStatsInfo = null;

    function renderStatsPanel() {
        var el = document.getElementById(PANEL_ID + '-statstext');
        if (!el) return;
        var show = (viewMode === 'pie') || (viewMode === 'bars');
        var s = lastStatsInfo;
        if (!show || !s) { el.style.display = 'none'; return; }
        el.style.display = 'block';

        function f(x) { return (x == null || !isFinite(x)) ? '—' : x.toFixed(1) + '%'; }
        function esc(t) {
            return String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        }
        var ESC = '<span style="color:var(--muted-dim,#5d5443);">|</span>';

        var html = '<div style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">' +
            '选区前 ' + f(s.p1) + ' ' + ESC + ' 选区内 ' + f(s.p2) + ' ' + ESC + ' 选区后 ' + f(s.p3) +
            '</div>';

        if (!s.pick) {
            html += '<div style="color:var(--muted-dim,#6f6653);">' + esc(s.hint || '点击任一数据柱查看详情') + '</div>';
        } else {
            var pk = s.pick;
            var nm = pk.isRemark
                ? '<i style="font-style:italic;color:var(--gold,#e8c37a);">' + esc(pk.name) + '</i>'
                : esc(pk.name);
            html += '<div style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">' +
                '第' + pk.rank + '名 ' + nm + ' ' + esc(pk.valueStr) +
                ' · 较上一名 ' + esc(pk.gapPrevStr) + ' · 较下一名 ' + esc(pk.gapNextStr) +
                '</div>';
            html += '<div style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">' +
                '占全榜' + f(pk.pctAll) + ' 占选区' + f(pk.pctSel) + ' 前' + pk.rank + '名累计' + f(pk.pctCum) +
                '</div>';
        }
        el.innerHTML = html;
    }

    // ---------- 模式：积分分布（竖条图，仅当前值） ----------
    function drawPieChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H) {
        distBars = [];
        var items = buildDistItems();
        if (!items.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '12px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('正在获取完整榜单数据...', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // ★ 备注覆盖原名：按「id → 当前名字」建映射，备注能跟着人走
        var remarks = loadRemarks();
        var remarkByName = {};
        var hNow = lastRenderHistory || [];
        var lastE = hNow.length ? hNow[hNow.length - 1] : null;
        for (var rk in remarks) {
            var rmm = remarks[rk];
            if (!rmm || !rmm.text) continue;
            // dc: 匿名归一成「匿名」后不再唯一，不能按名字套给所有匿名用户
            if (rmm.name && !isAnonName(rmm.name)) remarkByName[rmm.name] = rmm.text;
            if (lastE && lastE.i) {
                var idn = parseInt(rk, 10);
                var pos = lastE.i.indexOf(idn);
                if (pos >= 0 && lastNames[pos] && !isAnonName(lastNames[pos])) remarkByName[lastNames[pos]] = rmm.text;
            }
        }

        var total = items.length;
        if (!(distTo > 0)) distTo = Math.min(30, total);
        if (distTo > total) distTo = total;
        if (distFrom < 1) distFrom = 1;
        if (distFrom >= distTo) {
            distFrom = 1;
            distTo = Math.min(30, total);
            if (distTo <= distFrom) distTo = Math.min(total, distFrom + 1);
        }
        var view = items.slice(distFrom - 1, distTo);
        if (!view.length) return;

        var lo = view[view.length - 1].value;
        var hi = view[0].value;
        if (lo <= 0) lo = 1;
        if (hi < lo) hi = lo;

        // ★ 下界动态；只有「低值 + 高值」并存时才用 1k 压缩兜底
        var useCompress = (lo < 1000 && hi >= 1000 * 2);
        // dc: 线性模式纵轴从 0 起（对数模式仍从最小值起）
        var FLOOR = useCompress ? 1000 : (distLogScale ? Math.max(1, lo * 0.85) : 0);
        var TOP = hi * 1.12;
        if (TOP <= FLOOR) TOP = (FLOOR || 1) * 1.2;
        var BOTTOM_PCT = 0.10;
        var baseY = padT + plotH;

        function yAtVal(v) {
            if (v < 0) v = 0;
            if (distLogScale) {
                if (useCompress && v <= FLOOR) return baseY - (v / FLOOR) * BOTTOM_PCT * plotH;
                var lv = Math.log10(Math.max(v, FLOOR));
                var t = (lv - Math.log10(FLOOR)) / (Math.log10(TOP) - Math.log10(FLOOR));
                if (t < 0) t = 0;
                if (t > 1) t = 1;
                return baseY - (useCompress ? (BOTTOM_PCT + (1 - BOTTOM_PCT) * t) : t) * plotH;
            }
            var t2 = (v - FLOOR) / (TOP - FLOOR);
            if (t2 < 0) t2 = 0;
            if (t2 > 1) t2 = 1;
            return baseY - t2 * plotH;
        }

        // 刻度
        ctx.font = '9px system-ui, sans-serif';
        ctx.strokeStyle = dcCv('grid-2');
        ctx.fillStyle = dcCv('muted');
        function drawDistTick(tv) {
            var ty = yAtVal(tv);
            if (ty < padT - 0.5 || ty > baseY + 0.5) return;
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(padL, ty);
            ctx.lineTo(padL + plotW, ty);
            ctx.stroke();
            ctx.textAlign = 'right';
            ctx.textBaseline = 'middle';
            ctx.fillText(fmtAxis(tv), padL - 5, ty);
        }
        if (distLogScale) {
            for (var e = Math.floor(Math.log10(Math.max(1, FLOOR))); e <= Math.ceil(Math.log10(TOP)) + 1; e++) {
                for (var mi = 0; mi < 3; mi++) {
                    var tv2 = [1, 2, 5][mi] * Math.pow(10, e);
                    if (tv2 < FLOOR * 0.999 || tv2 > TOP) continue;
                    drawDistTick(tv2);
                }
            }
        } else {
            var dstep = chooseNiceStep((TOP - FLOOR) / 5);
            for (var dv = Math.ceil(FLOOR / dstep) * dstep; dv <= TOP; dv += dstep) drawDistTick(dv);
        }

        // 前缀和
        var prefix = [0];
        for (var pi2 = 0; pi2 < items.length; pi2++) prefix.push(prefix[pi2] + items[pi2].value);
        var grandTotal = prefix[items.length];
        var beforeSum = prefix[distFrom - 1];
        var withinSum = prefix[distTo] - beforeSum;
        var afterSum = grandTotal - prefix[distTo];
        function pct(x, base) {
            if (!base || base <= 0) return '—';
            var r = x / base * 100;
            if (r > 0 && r < 0.01) return '<0.01%';
            return r.toFixed(2) + '%';
        }

        // 柱子（有效点击范围 = 整列到底）
        var n = view.length;
        var slot = plotW / n;
        var barW = Math.max(1, slot - (slot >= 4 ? 1 : 0));
        for (var b = 0; b < n; b++) {
            var it2 = view[b];
            var gRank = distFrom + b;
            var x0 = padL + b * slot + (slot - barW) / 2;
            var cx0 = padL + b * slot;
            var y0 = yAtVal(it2.value);
            var isPicked = distPick && distPick.idx === gRank;
            var isHover = distHoverRank === gRank;

            // 悬停提示：很淡的矩形
            if (isHover && !isPicked) {
                ctx.fillStyle = dcCv('fill-06');
                ctx.fillRect(cx0, padT, slot, plotH);
            }
            ctx.fillStyle = isPicked ? dcCv('text') : dcCv('accent');
            ctx.fillRect(x0, y0, barW, Math.max(1, baseY - y0));
            distBars.push({
                x0: cx0, x1: cx0 + slot, rank: gRank, name: it2.name, value: it2.value
            });
        }

        // ★ 顶部统计改为 HTML 覆盖层（可选中复制），这里只算数据
        var pb = null;
        if (distPick) {
            for (var qb = 0; qb < distBars.length; qb++) {
                if (distBars[qb].rank === distPick.idx) { pb = distBars[qb]; break; }
            }
        }
        var info = {
            p1: grandTotal > 0 ? beforeSum / grandTotal * 100 : null,
            p2: grandTotal > 0 ? withinSum / grandTotal * 100 : null,
            p3: grandTotal > 0 ? afterSum / grandTotal * 100 : null,
            hint: '点击任一数据柱查看详情',
            pick: null
        };
        if (pb) {
            var prevV = pb.rank > 1 ? items[pb.rank - 2].value : null;
            var nextV = pb.rank < items.length ? items[pb.rank].value : null;
            info.pick = {
                rank: pb.rank,
                name: (remarkByName[pb.name] || pb.name),
                isRemark: !!remarkByName[pb.name],
                valueStr: fmtAxis(pb.value),
                gapPrevStr: prevV == null ? '榜首' : '−' + fmtAxis(Math.abs(pb.value - prevV)),
                gapNextStr: nextV == null ? '—' : '+' + fmtAxis(Math.abs(pb.value - nextV)),
                pctAll: grandTotal > 0 ? pb.value / grandTotal * 100 : null,
                pctSel: withinSum > 0 ? pb.value / withinSum * 100 : null,
                pctCum: grandTotal > 0 ? prefix[pb.rank] / grandTotal * 100 : null
            };
        }
        lastStatsInfo = info;
    }

    // ---------- 模式：积分（横向区间柱，每用户一行） ----------
    // 历史只记录 TOP_N 名，所以这里最多只有这些人；左端=窗口起点积分，右端=窗口终点积分
    function drawPtsBars(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H) {
        ptsRows = [];
        var people = {};
        var lastSnap = history[history.length - 1];
        if (!lastSnap) return;

        history.forEach(function (entry) {
            if (!entry.i) return;
            var seenIdSnap3 = {};
            for (var k = 0; k < entry.p.length && k < entry.i.length; k++) {
                var id = entry.i[k];
                if (seenIdSnap3[id]) continue;   // 同快照重复 id 只取第一处
                seenIdSnap3[id] = 1;
                var val;
                if (scopeMode === 'week') val = entry.w ? entry.w[k] : null;
                else if (scopeMode === 'month') val = entry.r ? entry.r[k] : null;
                else val = entry.p[k];
                if (val == null) continue;
                if (!people[id]) people[id] = { pts: [], lastRank: k + 1 };
                people[id].pts.push({ t: entry.t, v: val });
                people[id].lastRank = k + 1;
            }
        });

        var ids = Object.keys(people).map(Number);
        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('暂无数据', padL + plotW / 2, padT + plotH / 2);
            return;
        }
        rankByCurrentScope(ids, people, lastSnap);
        ids.sort(function (a, b) { return people[a].lastRank - people[b].lastRank; });

        var loR = Math.min(showFrom, showTo), hiR = Math.max(showFrom, showTo);
        ids = ids.filter(function (id) {
            var r = people[id].lastRank;
            return r >= loR && r <= hiR;
        });
        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('当前范围里没有数据', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        var nameById = {};
        if (lastSnap.i) {
            for (var k2 = 0; k2 < lastSnap.i.length; k2++) {
                if (lastNames[k2]) nameById[lastSnap.i[k2]] = lastNames[k2];
            }
        }
        var remarks = loadRemarks();

        // ★ 时间窗口跟随底部时间滑块
        var t1 = (curViewT1 != null) ? Math.min(curViewT1, lastSnap.t) : lastSnap.t;
        var t0 = (curViewT0 != null) ? curViewT0 : (t1 - ptsBarWindowMs);
        // ★ 周榜/月榜限制到榜单开始时刻（本地周一 08:00 / 每月 1 日 08:00）
        var boardStart = scopeStartT(t1);
        if (boardStart != null && boardStart > t0) t0 = boardStart;
        if (t0 >= t1) t0 = t1 - 3600e3;

        // ★ 关键：只取「榜单开始之后」的点。否则窗口起点会取到清榜前的高分，
        //   增量变成负数（清榜后分数本来就从头涨）
        var cutT = (boardStart != null) ? boardStart : -Infinity;
        function valAt(arr, t) {
            var best = null;
            for (var i = 0; i < arr.length; i++) {
                if (arr[i].t < cutT) continue;
                if (arr[i].t <= t) best = arr[i].v; else break;
            }
            return best;
        }
        function firstAfterCut(arr) {
            for (var i = 0; i < arr.length; i++) {
                if (arr[i].t >= cutT) return arr[i].v;
            }
            return arr.length ? arr[arr.length - 1].v : null;
        }

        // 统计
        var stats = [];
        var axisMin = Infinity;
        ids.forEach(function (id) {
            var arr = people[id].pts;
            var start = valAt(arr, t0);
            var end = valAt(arr, t1);
            if (start == null) start = firstAfterCut(arr);
            if (end == null) end = valAt(arr, 1e15);
            if (start == null) start = arr[0].v;
            if (end == null) end = arr[arr.length - 1].v;
            // ★ 轴下界预读：榜单开始后该用户记录里的最低分（拖时间窗口也不会跳轴）
            for (var i = 0; i < arr.length; i++) {
                if (arr[i].t < cutT) continue;
                if (arr[i].v < axisMin) axisMin = arr[i].v;
            }
            var rm = remarks[id];
            stats.push({
                id: id, rank: people[id].lastRank,
                name: (rm && rm.text) ? rm.text : (dcNameForId(id, nameById[id])),
                isRemark: !!(rm && rm.text),
                start: start, end: end,
                arr: arr
            });
        });

        var axisMax = 0;
        stats.forEach(function (s) { if (s.end > axisMax) axisMax = s.end; });
        if (!isFinite(axisMin)) axisMin = 1;
        if (axisMin <= 0) axisMin = 1;
        if (axisMax <= axisMin) axisMax = axisMin * 1.2;

        // 左标签列 + 右侧留白
        var labelW = Math.min(150, Math.max(90, plotW * 0.28));
        var barL = padL + labelW;
        var barR = padL + plotW - 56;
        var useCompress2 = (axisMin < 1000 && axisMax >= 2000);
        var FLOOR2 = useCompress2 ? 1000 : (ptsBarLog ? Math.max(1, axisMin * 0.85) : axisMin);
        var TOP2 = axisMax * 1.05;
        if (TOP2 <= FLOOR2) TOP2 = FLOOR2 * 1.2;
        // ★ 对数模式下把横轴限制在最多 3 个数量级内：
        //   否则某个用户从 0 爬起来会把整条轴拉到 7 个数量级，所有人都挤成一条竖线
        var AXIS_DECADES = 3;
        if (ptsBarLog && FLOOR2 > 0 && TOP2 / FLOOR2 > Math.pow(10, AXIS_DECADES)) {
            FLOOR2 = TOP2 / Math.pow(10, AXIS_DECADES);
        }

        function xAtVal(v) {
            if (v < 0) v = 0;
            if (ptsBarLog) {
                if (useCompress2 && v <= FLOOR2) {
                    return barL + (v / FLOOR2) * 0.08 * (barR - barL);
                }
                var lv = Math.log10(Math.max(v, FLOOR2));
                var t = (lv - Math.log10(FLOOR2)) / (Math.log10(TOP2) - Math.log10(FLOOR2));
                if (t < 0) t = 0;
                if (t > 1) t = 1;
                return barL + (useCompress2 ? (0.08 + 0.92 * t) : t) * (barR - barL);
            }
            var t2 = (v - FLOOR2) / (TOP2 - FLOOR2);
            if (t2 < 0) t2 = 0;
            if (t2 > 1) t2 = 1;
            return barL + t2 * (barR - barL);
        }

        // 纵向刻度（积分）
        ctx.font = '9px system-ui, sans-serif';
        ctx.strokeStyle = dcCv('grid-2');
        ctx.fillStyle = dcCv('muted');
        function drawXTick(tv) {
            var tx = xAtVal(tv);
            if (tx < barL - 0.5 || tx > barR + 0.5) return;
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(tx, padT);
            ctx.lineTo(tx, padT + plotH);
            ctx.stroke();
            ctx.textAlign = 'center';
            ctx.textBaseline = 'top';
            ctx.fillText(fmtAxis(tv), tx, padT + plotH + 3);
        }
        if (ptsBarLog) {
            for (var e3 = Math.floor(Math.log10(Math.max(1, FLOOR2))); e3 <= Math.ceil(Math.log10(TOP2)) + 1; e3++) {
                for (var m3 = 0; m3 < 3; m3++) {
                    var v3 = [1, 2, 5][m3] * Math.pow(10, e3);
                    if (v3 < FLOOR2 * 0.999 || v3 > TOP2) continue;
                    drawXTick(v3);
                }
            }
        } else {
            var st3 = chooseNiceStep((TOP2 - FLOOR2) / 5);
            for (var v4 = Math.ceil(FLOOR2 / st3) * st3; v4 <= TOP2; v4 += st3) drawXTick(v4);
        }

        // ★ 采样时间：复用统一的采样密度逻辑（每天 0/6/12/18 点，按窗口长度降密度）
        var samples = buildSampleTimes(t0, t1);

        var n = stats.length;
        var rowH = plotH / n;

        for (var r = 0; r < n; r++) {
            var s = stats[r];
            var cy = padT + r * rowH + rowH / 2;
            var isPicked = ptsPickRank === s.rank;
            var isHover = ptsHoverRank === s.rank;

            // 整行悬停/选中的淡色矩形（有效点击范围 = 整行左右到底）
            if (isPicked) ctx.fillStyle = dcCv('cell-picked');
            else if (isHover) ctx.fillStyle = dcCv('cell-hover');
            if (isPicked || isHover) ctx.fillRect(padL, padT + r * rowH, plotW, rowH);

            var barH = Math.max(2, Math.min(rowH - 3, rowH * 0.5));

            // ★ 对数模式下限制单根柱的跨度：两端最多相差 MAX_DECADES 个数量级。
            //   否则「从 0 开始」的用户会画成一条横贯全图的超长柱，
            //   看起来比真正增长量更大的头部用户还长，误导性很强。
            var MAX_DECADES = 2;
            var visStart = s.start, visEnd = s.end, clipped = false;
            if (ptsBarLog) {
                var hiV = Math.max(s.start, s.end);
                var loV = Math.min(s.start, s.end);
                if (hiV > 0) {
                    var floorV = hiV / Math.pow(10, MAX_DECADES);
                    if (loV < floorV) {
                        loV = floorV;
                        clipped = true;
                        if (s.end >= s.start) { visStart = loV; visEnd = hiV; }
                        else { visStart = hiV; visEnd = loV; }
                    }
                }
            }
            var x1 = xAtVal(visStart);
            var x2 = xAtVal(visEnd);
            var left = Math.min(x1, x2);
            var w = Math.max(2, Math.abs(x2 - x1));

            // 左标签
            var label = '#' + s.rank + ' ' + s.name;
            ctx.font = (s.isRemark ? 'italic ' : '') + '9px system-ui, sans-serif';
            ctx.fillStyle = s.isRemark ? dcCv('gold') : dcCv('muted');
            ctx.textAlign = 'right';
            ctx.textBaseline = 'middle';
            if (label.length > 16) label = label.slice(0, 15) + '…';
            ctx.fillText(label, barL - 6, cy);

            // 区间柱
            ctx.fillStyle = isPicked ? dcCv('text') : dcCv('accent-55');
            ctx.fillRect(left, cy - barH / 2, w, barH);

            // 被截断的左端画一个小三角，提示「实际起点比这更靠左」
            if (clipped) {
                ctx.fillStyle = isPicked ? dcCv('text') : dcCv('accent-90');
                ctx.beginPath();
                ctx.moveTo(left - 4.5, cy);
                ctx.lineTo(left + 1, cy - 3.5);
                ctx.lineTo(left + 1, cy + 3.5);
                ctx.closePath();
                ctx.fill();
            }

            // 柱内采样线（该时刻积分的横向位置）
            ctx.strokeStyle = isPicked ? dcCv('stroke-100') : dcCv('stroke-soft');
            ctx.lineWidth = 1;
            for (var si = 0; si < samples.length; si++) {
                var sv = valAt(s.arr, samples[si]);
                if (sv == null) continue;
                var sx = xAtVal(sv);
                if (sx < left - 0.5 || sx > left + w + 0.5) continue;
                ctx.beginPath();
                ctx.moveTo(sx, cy - barH / 2);
                ctx.lineTo(sx, cy + barH / 2);
                ctx.stroke();
            }

            // 右端数值
            ctx.font = '9px system-ui, sans-serif';
            ctx.fillStyle = dcCv('text-2');
            ctx.textAlign = 'left';
            var delta = s.end - s.start;
            ctx.fillText('+' + fmtAxis(delta), padL + plotW - 52, cy);

            ptsRows.push({
                y0: padT + r * rowH, y1: padT + (r + 1) * rowH,
                rank: s.rank, name: s.name, start: s.start, end: s.end,
                isRemark: s.isRemark
            });
        }

        var colorMap3 = assignColors(stats.map(function (s) { return s.id; }));
        lastPeopleList = stats.map(function (s, i) {
            return {
                id: s.id, name: s.name, rank: s.rank,
                color: colorMap3[s.id] || COLOR_A[i % COLOR_A.length], isRemark: s.isRemark
            };
        });

        // 顶部信息
        var pr = null;
        for (var q = 0; q < ptsRows.length; q++) {
            if (ptsRows[q].rank === ptsPickRank) { pr = ptsRows[q]; break; }
        }

        // ★ 三段占比（始终显示，与是否选中无关）
        // 历史只记录 TOP_N 名，这里的"全榜"是已跟踪用户的总和
        var sumBefore = 0, sumWithin = 0, sumAfter = 0;
        var endByRank = {};
        Object.keys(people).forEach(function (idp) {
            var rk2 = people[idp].lastRank;
            var vv = valAt(people[idp].pts, t1);
            if (vv == null) vv = people[idp].pts[people[idp].pts.length - 1].v;
            endByRank[rk2] = vv;
            if (rk2 < loR) sumBefore += vv;
            else if (rk2 <= hiR) sumWithin += vv;
            else sumAfter += vv;
        });
        var sumAll = sumBefore + sumWithin + sumAfter;

        var info = {
            p1: sumAll > 0 ? sumBefore / sumAll * 100 : null,
            p2: sumAll > 0 ? sumWithin / sumAll * 100 : null,
            p3: sumAll > 0 ? sumAfter / sumAll * 100 : null,
            hint: '点击任一行查看详情',
            pick: null
        };
        if (pr) {
            var dtMin = (t1 - t0) / 60000;
            var dlt = pr.end - pr.start;
            var prevE = endByRank[pr.rank - 1];
            var nextE = endByRank[pr.rank + 1];
            info.pick = {
                rank: pr.rank,
                name: pr.name,
                isRemark: pr.isRemark,
                valueStr: fmtAxis(pr.end) + '（+' + fmtAxis(dlt) + '）',
                gapPrevStr: prevE == null ? '榜首' : '−' + fmtAxis(Math.abs(prevE - pr.end)),
                gapNextStr: nextE == null ? '—' : '+' + fmtAxis(Math.abs(pr.end - nextE)),
                pctAll: sumAll > 0 ? pr.end / sumAll * 100 : null,
                pctSel: sumWithin > 0 ? pr.end / sumWithin * 100 : null,
                pctCum: sumAll > 0 ? (sumBefore + sumWithin) / sumAll * 100 : 0
            };
        }
        lastStatsInfo = info;
    }


    // ★ 采样时刻：优先每天 0/6/12/18 点，按窗口长度动态降密度（区间柱/活跃画像共用）
    function buildSampleTimes(t0, t1) {
        var spanDays = (t1 - t0) / 86400e3;
        var stepH = 6;
        if (spanDays > 14) stepH = 24;
        else if (spanDays > 5) stepH = 12;
        else if (spanDays <= 2) stepH = 6;
        var samples = [];
        var dcur = new Date(t0);
        dcur.setHours(0, 0, 0, 0);
        for (var ts = dcur.getTime(); ts <= t1; ts += stepH * 3600e3) {
            if (ts >= t0) samples.push(ts);
        }
        if (!samples.length || samples[samples.length - 1] < t1 - 60e3) samples.push(t1);
        if (samples.length < 2) samples.push(t1);
        return samples;
    }

    // ★ 是否出现「非0 → 0 → 非0」：中间夹着 0，但前后都有非 0 的点。
    //   活跃画像用它判断窗口是不是太小（把断续产出的人误判成"完全没干活"）。
    function hasSandwichedZero(pts) {
        if (!pts || pts.length < 3) return false;
        for (var i = 1; i < pts.length - 1; i++) {
            if (pts[i].y > 0) continue;
            var before = false, after = false;
            for (var a = i - 1; a >= 0; a--) { if (pts[a].y > 0) { before = true; break; } }
            for (var b = i + 1; b < pts.length; b++) { if (pts[b].y > 0) { after = true; break; } }
            if (before && after) return true;
        }
        return false;
    }

    // 十六进制颜色 → rgba（用于按时间顺序做透明度渐变）
    function hexToRgba(hex, alpha) {
        var s = String(hex || '#ffffff').replace('#', '');
        if (s.length === 3) s = s[0] + s[0] + s[1] + s[1] + s[2] + s[2];
        var r = parseInt(s.substr(0, 2), 16) || 0;
        var g = parseInt(s.substr(2, 2), 16) || 0;
        var b = parseInt(s.substr(4, 2), 16) || 0;
        return 'rgba(' + r + ',' + g + ',' + b + ',' + alpha + ')';
    }

    // ---------- 模式：活跃画像（X=活跃时间，Y=平均效率） ----------
    // 采样间隔 30 分钟，活跃时段首尾常常不满一个间隔：用「高峰期速率」把不满的部分折算掉。
    //   每个间隔的有效活跃时长 = min(间隔分钟数, 增量 / 高峰速率)
    //   累计活跃时间 = Σ 有效活跃时长
    //   平均效率     = 累计增量 / 累计活跃时间
    function drawActivityChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H) {
        actPoints = [];
        var lastSnap = history[history.length - 1];
        if (!lastSnap) return;

        var people = {};
        history.forEach(function (entry) {
            if (!entry.i) return;
            var seenId = {};
            for (var k = 0; k < entry.p.length && k < entry.i.length; k++) {
                var id = entry.i[k];
                if (seenId[id]) continue;
                seenId[id] = 1;
                var v = entry.p[k];
                if (v == null) continue;
                if (!people[id]) people[id] = { pts: [], lastRank: k + 1 };
                people[id].pts.push({ t: entry.t, v: v });
                people[id].lastRank = k + 1;
            }
        });

        var ids = Object.keys(people).map(Number);
        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('暂无数据', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        rankByCurrentScope(ids, people, lastSnap);
        ids.sort(function (a, b) { return people[a].lastRank - people[b].lastRank; });

        var lo = Math.min(showFrom, showTo), hi = Math.max(showFrom, showTo);
        ids = ids.filter(function (id) {
            var r = people[id].lastRank;
            return r >= lo && r <= hi;
        });
        if (!ids.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('当前范围里没有数据', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        var nameById = {};
        if (lastSnap.i) {
            for (var k2 = 0; k2 < lastSnap.i.length && k2 < lastNames.length; k2++) {
                if (lastNames[k2]) nameById[lastSnap.i[k2]] = lastNames[k2];
            }
        }
        var remarks = loadRemarks();

        // 时间窗口跟随底部时间滑块
        var t1 = (curViewT1 != null) ? Math.min(curViewT1, lastSnap.t) : lastSnap.t;
        var t0 = (curViewT0 != null) ? curViewT0 : (t1 - 14 * 86400e3);
        if (t1 - t0 < 60e3) t1 = t0 + 60e3;

        var samples = buildSampleTimes(t0, t1);
        var ACT_WINDOW_MS = CONFIG.ACTIVITY_WINDOW_MS || (3 * 3600 * 1000);
        var ACT_WINDOW_MAX_MS = CONFIG.ACTIVITY_WINDOW_MAX_MS || (24 * 3600 * 1000);
        // 上限同时不能超过时间选区本身
        if (ACT_WINDOW_MAX_MS > (t1 - t0)) ACT_WINDOW_MAX_MS = Math.max(ACT_WINDOW_MS, t1 - t0);

        function valAt(arr, t) {
            var best = null;
            for (var i = 0; i < arr.length; i++) {
                if (arr[i].t <= t) best = arr[i].v; else break;
            }
            return best;
        }
        function pct90(arr) {
            if (!arr.length) return 0;
            var s = arr.slice().sort(function (a, b) { return a - b; });
            return s[Math.min(s.length - 1, Math.floor(s.length * 0.9))];
        }

        // 计算每个用户的轨迹
        // ★ 用「滚动窗口」而不是累计值：累计只会单调逼近 100%，看不出起伏。
        //   每个采样点只看它前面 ACT_WINDOW_MS 这一段：
        //     活跃时间占比 = 该段内的有效活跃时长 ÷ 该段长度
        //     平均效率     = 该段内的增量 ÷ 该段内的有效活跃时长
        //   于是：全天稳定产出的人常驻右上；只在某个时段产出、或速率在两档之间切换的人，
        //   点会在左下/右上之间来回跳。
        var tracks = [];
        var maxX = 0, minX = Infinity, maxY = 0;
        ids.forEach(function (id, idx) {
            var arr = people[id].pts;

            // ★ 采样间隔中位数 → 用于剔除「脚本没跑」造成的大缺口。
            //   跨越缺口的那一段增量其实是缺口期间累积的，算进来会把活跃时长撑爆。
            var gaps = [];
            for (var g = 1; g < arr.length; g++) {
                var gd = (arr[g].t - arr[g - 1].t) / 60000;
                if (gd > 0) gaps.push(gd);
            }
            gaps.sort(function (a, b) { return a - b; });
            var medGap = gaps.length ? gaps[Math.floor(gaps.length / 2)] : 30;
            var maxGap = Math.max(45, medGap * 2.5);   // 超过这个长度视为「缺数据」，整段忽略

            // 窗口内的间隔速率（用于估计高峰速率）
            var rates = [];
            for (var i = 1; i < arr.length; i++) {
                if (arr[i].t < t0 || arr[i].t > t1) continue;
                if (arr[i - 1].t < t0 - 3600e3) continue;
                var dtm = (arr[i].t - arr[i - 1].t) / 60000;
                var dv = arr[i].v - arr[i - 1].v;
                if (dtm > 0 && dtm <= maxGap && dv > 0) rates.push(dv / dtm);
            }
            if (!rates.length) return;
            var peak = pct90(rates);
            if (peak <= 0) peak = Math.max.apply(null, rates) || 1;

            var rm = remarks[id];
            var track = {
                id: id,
                rank: people[id].lastRank,
                name: (rm && rm.text) ? rm.text : (dcNameForId(id, nameById[id])),
                isRemark: !!(rm && rm.text),
                color: null,
                windowMs: ACT_WINDOW_MS,
                pts: []
            };

            // ★ 把「间隔」预先展开成数组，供下面的窗口切片反复使用
            var ivs = [];   // { t: 结束时刻, dt: 时长(分钟), dv: 增量, ok: 是否可用 }
            for (var q = 1; q < arr.length; q++) {
                var dtq = (arr[q].t - arr[q - 1].t) / 60000;
                if (!(dtq > 0)) continue;
                ivs.push({ t: arr[q].t, dt: dtq, dv: arr[q].v - arr[q - 1].v, ok: dtq <= maxGap });
            }

            // 按指定窗口长度算一遍轨迹
            function computePts(winMs) {
                var out = [];
                var seg = [];   // 复用同一个数组，避免每个采样点都新建
                for (var s = 0; s < samples.length; s++) {
                    var ts = samples[s];
                    var wStart = Math.max(t0, ts - winMs);
                    seg.length = 0;
                    for (var j = 0; j < ivs.length; j++) {
                        if (ivs[j].t > ts) break;
                        if (ivs[j].t <= wStart) continue;          // 只统计滚动窗口内的间隔
                        if (!ivs[j].ok) continue;                  // ★ 跨缺口的间隔不算（增量是缺口期间攒的）
                        seg.push(ivs[j]);
                    }
                    var act = 0, del = 0;
                    for (var k = 0; k < seg.length; k++) {
                        var iv = seg[k];
                        if (iv.dv <= 0) continue;                  // 没产出的间隔：不算活跃时长
                        // ★ 窗口起点可能落在一个间隔中间：按落在窗口内的比例折算，
                        //   否则首个间隔会被整段计入，活跃时长能超过窗口本身（占比 >100%）
                        var dtIn = Math.min(iv.dt, (iv.t - wStart) / 60000);
                        if (!(dtIn > 0)) continue;
                        var frac = dtIn / iv.dt;
                        del += iv.dv * frac;
                        // ★ 只有「活跃期的首尾」才按高峰速率折算 —— 也就是紧邻的前/后一个
                        //   间隔同样没有产出，说明这个人是在这段中间开工或中途收工的。
                        //   活跃期内部的波动一律按满时长计入活跃时间：
                        //   24 小时一直在跑、只是速率有高有低的人，占比不会再被压低，
                        //   速率的高低只反映到横轴的平均效率上。
                        var isHead = (k > 0) && seg[k - 1].dv <= 0;
                        var isTail = (k < seg.length - 1) && seg[k + 1].dv <= 0;
                        if (isHead || isTail) act += Math.min(dtIn, iv.dv / peak * frac);
                        else act += dtIn;
                    }
                    if (act <= 0) {
                        // 该窗口内完全没产出：活跃占比 0，效率记 0（画在左下角）
                        out.push({ t: ts, x: 0, y: 0, act: 0, eff: 0 });
                        continue;
                    }
                    var spanMin = Math.max(1, (ts - wStart) / 60000);  // 实际窗口长度（首段会短一些）
                    var eff = del / act;                 // 平均效率（分/分钟）
                    var actPct = Math.min(100, act / spanMin * 100);   // 活跃时间占该段的比例
                    out.push({ t: ts, x: eff, y: actPct, act: act, eff: eff });
                }
                return out;
            }

            // ★ 自适应窗口：出现「非0 → 0 → 非0」这种被夹在中间的 0 时，
            //   说明这个人本来就在断续产出，窗口太短会把中间判成"完全没干活"。
            //   逐步放大窗口，直到中间的 0 消失（或达到上限），得到一个非 0 的活跃占比。
            var win = ACT_WINDOW_MS;
            var pts = computePts(win);
            var guard = 0;
            while (guard++ < 8 && win < ACT_WINDOW_MAX_MS && hasSandwichedZero(pts)) {
                win = Math.min(ACT_WINDOW_MAX_MS, win * 1.8);
                pts = computePts(win);
            }
            track.windowMs = win;
            track.pts = pts;

            pts.forEach(function (p) {
                if (p.eff > maxX) maxX = p.eff;
                if (p.eff > 0 && p.eff < minX) minX = p.eff;
                if (p.y > maxY) maxY = p.y;
            });
            if (track.pts.length < 1) return;
            tracks.push(track);
        });

        if (!tracks.length) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('窗口内没有可用的采样', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // 坐标轴
        // 横轴 = 平均效率（分/分钟，可切线性/对数），纵轴 = 活跃时间占比（0~100%）
        var xMax = Math.max(1, maxX * 1.08);
        var yMax = Math.min(100, Math.max(10, maxY * 1.12));
        if (!isFinite(minX) || minX <= 0) minX = Math.max(1, xMax / 1000);
        var xFloor = actLogScale ? Math.max(1, minX * 0.8) : 0;
        if (actLogScale && xFloor >= xMax) xFloor = xMax / 10;

        var xAtV, yAtV;
        yAtV = function (v) { return padT + plotH - (v / yMax) * plotH; };
        if (actLogScale) {
            var lx0 = Math.log10(xFloor), lx1 = Math.log10(Math.max(xFloor * 1.0001, xMax));
            xAtV = function (v) {
                var c = Math.max(xFloor, v);
                return padL + ((Math.log10(c) - lx0) / (lx1 - lx0)) * plotW;
            };
        } else {
            xAtV = function (v) { return padL + (v / xMax) * plotW; };
        }

        ctx.font = '9px system-ui, sans-serif';
        ctx.strokeStyle = dcCv('grid-2');
        ctx.fillStyle = dcCv('muted');
        ctx.lineWidth = 1;

        function drawActXTick(v) {
            var tx = xAtV(v);
            if (tx < padL - 0.5 || tx > padL + plotW + 0.5) return;
            ctx.beginPath();
            ctx.moveTo(tx, padT);
            ctx.lineTo(tx, padT + plotH);
            ctx.stroke();
            ctx.textAlign = 'center';
            ctx.textBaseline = 'top';
            ctx.fillText(fmtAxis(v), tx, padT + plotH + 3);
        }
        if (actLogScale) {
            for (var e = Math.floor(Math.log10(xFloor)); e <= Math.ceil(Math.log10(xMax)) + 1; e++) {
                for (var mi = 0; mi < 3; mi++) {
                    var tvv = [1, 2, 5][mi] * Math.pow(10, e);
                    if (tvv < xFloor * 0.999 || tvv > xMax) continue;
                    drawActXTick(tvv);
                }
            }
        } else {
            var xStep = chooseNiceStep(xMax / 5);
            for (var xv = 0; xv <= xMax + 1e-9; xv += xStep) drawActXTick(xv);
        }

        var yStep = chooseNiceStep(yMax / 4);
        for (var yv = 0; yv <= yMax + 1e-9; yv += yStep) {
            var ty = yAtV(yv);
            ctx.beginPath();
            ctx.moveTo(padL, ty);
            ctx.lineTo(padL + plotW, ty);
            ctx.stroke();
            ctx.textAlign = 'right';
            ctx.textBaseline = 'middle';
            // 纵轴是百分比
            ctx.fillText(Math.round(yv) + '%', padL - 5, ty);
        }

        // 轴标题（纵轴标签横排显示，左上角）
        ctx.fillStyle = dcCv('muted');
        ctx.font = '10px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'bottom';
        ctx.fillText('平均效率（分/分钟' + (actLogScale ? '，对数' : '') + '）',
                     padL + plotW, padT + plotH + 16);
        ctx.textAlign = 'left';
        ctx.textBaseline = 'top';
        ctx.fillText('活跃时间占比（%）', padL + 2, padT - 10);

        // ★ 同屏散点配额：总额不超过 ACTIVITY_MAX_POINTS（默认 120）。
        //   默认只显示前 6 名，这时 6 个人平分足够把每个采样点都画出来；
        //   一旦把用户范围拉宽，总额不变，名额按名次从前往后递减分配 ——
        //   前几名保持密集（趋势清楚），越靠后的人只留少量代表性点。
        var ACT_MAX_PTS = CONFIG.ACTIVITY_MAX_POINTS || 120;
        (function allocActivityPoints() {
            var n = tracks.length;
            if (!n) return;
            var totalAll = 0;
            tracks.forEach(function (tr) { totalAll += tr.pts.length; });
            if (totalAll <= ACT_MAX_PTS) return;      // 没超就不用削

            var MINP = 2;                              // 每个用户至少留 2 个点（能看出走向）
            var w = [], sum = 0, i;
            for (i = 0; i < n; i++) {
                // 前 6 名权重相同（=1），第 7 名之后按 1/(1+0.55·k) 递减
                var wi = (i < 6) ? 1 : 1 / (1 + (i - 5) * 0.55);
                w.push(wi); sum += wi;
            }
            var cnt = [], used = 0;
            for (i = 0; i < n; i++) {
                var c = Math.round(ACT_MAX_PTS * w[i] / sum);
                c = Math.max(MINP, Math.min(tracks[i].pts.length, c));
                cnt.push(c); used += c;
            }
            // 超出预算：从最后一名往前削（靠前的用户优先保住细节）
            for (i = n - 1; i >= 0 && used > ACT_MAX_PTS; i--) {
                var cut = Math.min(cnt[i] - MINP, used - ACT_MAX_PTS);
                if (cut > 0) { cnt[i] -= cut; used -= cut; }
            }
            // 还有富余：优先补给靠前、且还没画满的用户
            for (i = 0; i < n && used < ACT_MAX_PTS; i++) {
                var add = Math.min(tracks[i].pts.length - cnt[i], ACT_MAX_PTS - used);
                if (add > 0) { cnt[i] += add; used += add; }
            }
            // 按等间隔抽稀：首尾必留（最新、最早两个点一定在）
            tracks.forEach(function (tr, k) {
                var all = tr.pts.length, want = cnt[k];
                if (want >= all) return;
                if (want < 2) want = Math.min(2, all);
                var kept = [];
                for (var j = 0; j < want; j++) {
                    var idx = Math.round(j * (all - 1) / (want - 1));
                    kept.push(tr.pts[idx]);
                }
                tr.pts = kept;
            });
        })();

        // ★ 只画散点，不连线：同一用户的点由新到旧，半径与不透明度一起变小
        //   （最新 = 大且实，最早 = 小且淡），密集处也不会糊成一条线
        var colorMap = assignColors(tracks.map(function (t) { return t.id; }));
        tracks.forEach(function (tr) {
            tr.color = colorMap[tr.id] || COLOR_A[0];
        });
// dc: 同一用户的点用细线连起来（旧→新），点仍然叠在线上
        tracks.forEach(function (tr) {
            var n = tr.pts.length;
            if (n < 2) return;
            var isHoverL = (actHoverId === tr.id);
            ctx.save();
            ctx.strokeStyle = hexToRgba(tr.color, isHoverL ? 0.95 : 0.55);
            ctx.lineWidth = isHoverL ? 1.6 : 1;
            ctx.lineJoin = 'round';
            ctx.beginPath();
            for (var li = 0; li < n; li++) {
                var lp = tr.pts[li];
                var lx = xAtV(lp.x), ly = yAtV(lp.y);
                if (li === 0) ctx.moveTo(lx, ly); else ctx.lineTo(lx, ly);
            }
            ctx.stroke();
            ctx.restore();
        });

        tracks.forEach(function (tr) {
            var n = tr.pts.length;
            var isHover = (actHoverId === tr.id);
            for (var i = 0; i < n; i++) {
                var ap = tr.pts[i];
                var prog = (n > 1) ? (i / (n - 1)) : 1;   // 0 = 最早，1 = 最新
                var r = 1.1 + 2.6 * prog;                 // 半径 1.1 → 3.7
                var alpha = 0.10 + 0.90 * prog;           // 透明度 0.10 → 1.0
                if (isHover) { r += 1.0; alpha = Math.min(1, alpha + 0.3); }
                ctx.fillStyle = hexToRgba(tr.color, alpha);
                ctx.beginPath();
                ctx.arc(xAtV(ap.x), yAtV(ap.y), r, 0, Math.PI * 2);
                ctx.fill();
            }
            tr.pts.forEach(function (p) {
                actPoints.push({ id: tr.id, rank: tr.rank, x: xAtV(p.x), y: yAtV(p.y), tr: tr });
            });
        });

// dc: 每人一条名次标签（锚在他最新的点上），纵向互相避让，不出绘图区
        (function drawActRankLabels() {
            var labels = [];
            tracks.forEach(function (tr) {
                var n = tr.pts.length;
                if (!n) return;
                var ap = tr.pts[n - 1];
                labels.push({ tr: tr, ax: xAtV(ap.x), ay: yAtV(ap.y), x: 0, y: 0, text: String(tr.rank), align: 'left' });
            });
            if (!labels.length) return;
            var LB_H = 12;                                  // 标签之间的最小纵向间距
            var topY = padT + 8, botY = padT + plotH - 8;   // 上下边界（不出绘图区）
            labels.forEach(function (lb) {
                var wantX = lb.ax + 7;
                lb.align = (wantX > padL + plotW - 4) ? 'right' : 'left';
                lb.x = lb.align === 'right' ? Math.min(lb.ax - 7, padL + plotW - 3) : Math.max(wantX, padL + 3);
                lb.y = lb.ay;
            });
            labels.sort(function (a, b) { return a.y - b.y; });
            var prevY = -1e9;
            labels.forEach(function (lb) {
                if (lb.y < topY) lb.y = topY;
                if (lb.y - prevY < LB_H) lb.y = prevY + LB_H;
                prevY = lb.y;
            });
            if (labels[labels.length - 1].y > botY) {
                labels[labels.length - 1].y = botY;
                for (var i = labels.length - 2; i >= 0; i--) {
                    if (labels[i + 1].y - labels[i].y < LB_H) labels[i].y = labels[i + 1].y - LB_H;
                    if (labels[i].y < topY) labels[i].y = topY;
                }
            }
            ctx.font = 'bold 10px system-ui, sans-serif';
            labels.forEach(function (lb) {
                var col = lb.tr.color;
                if (Math.abs(lb.y - lb.ay) > 1.5) {          // 标签被挪开了就画一根引线
                    ctx.strokeStyle = hexToRgba(col, 0.45);
                    ctx.lineWidth = 1;
                    ctx.beginPath();
                    ctx.moveTo(lb.ax, lb.ay);
                    ctx.lineTo(lb.x, lb.y);
                    ctx.stroke();
                }
                ctx.textAlign = lb.align;
                ctx.textBaseline = 'middle';
                ctx.lineWidth = 2.4;
                ctx.strokeStyle = dcCv('tooltip-stroke');
                ctx.strokeText(lb.text, lb.x, lb.y);
                ctx.lineWidth = 1;
                ctx.fillStyle = col;
                ctx.fillText(lb.text, lb.x, lb.y);
            });
        })();
        lastPeopleList = tracks.map(function (tr) {
            return {
                id: tr.id, name: tr.name, rank: tr.rank,
                color: tr.color, isRemark: tr.isRemark,
                windowMs: tr.windowMs
            };
        });

        // 顶部说明
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';
        ctx.font = '10px system-ui, sans-serif';
        ctx.fillStyle = dcCv('muted-dim');
        var drawnPts = 0;
        tracks.forEach(function (tr) { drawnPts += tr.pts.length; });
        ctx.fillText('滚动窗口 ' + (ACT_WINDOW_MS / 3600e3).toFixed(0) + '~' +
            (ACT_WINDOW_MAX_MS / 3600e3).toFixed(0) + 'h 自适应 · 采样 ' +
            samples.length + ' 点 · 共绘制 ' + drawnPts + ' 点' +
            (drawnPts < samples.length * tracks.length ? '（超上限已抽稀）' : '') +
            ' · 越早越透明', padL + plotW, padT - 10);
    }

    // ---------- 模式：全站积分增量速度 ----------
    function drawGlobalChart(ctx, history, padL, padR, padT, padB, plotW, plotH, W, H, xAt) {
        // ★ 全站算力强制使用总榜数据（g.t）
        var isTotal = true;
        var key = 't';
        var dcEcg = dcEcgCtx(history);

        // 收集带 g 的点
        var raw = [];
        for (var i = 0; i < history.length; i++) {
            var e = history[i];
            if (!e.g || typeof e.g[key] !== 'number') continue;
            raw.push({ t: e.t, v: e.g[key], x: e.x ? 1 : 0 });
        }
        if (raw.length < 2) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('全站积分数据还不够（需要完整榜单求和）', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        // ★ 总榜：对 g.t 做回归得「分/分钟」；周/月榜：直接用原值
        var series = [];
        if (isTotal) {
            var HALF = 60 * 60 * 1000;          // 回归半窗 15 分钟
            var HALF_MAX = 6 * 3600 * 1000;     // 最多放宽到 6 小时
            var MIN_PTS = 3;
            for (var k = 0; k < raw.length; k++) {
                var ti = raw[k].t;
                var half = HALF, lo, hi, cnt;
                for (;;) {
                    lo = lowerIdxT(raw, ti - half);
                    hi = upperIdxT(raw, ti + half);
                    cnt = hi - lo;
                    if (cnt >= MIN_PTS || half >= HALF_MAX) break;
                    half *= 2;
                }
                if (cnt < MIN_PTS) { series.push(null); continue; }
                // ★ 回归窗口跨越大缺口（>3 小时）时斜率被稀释 → 置空，虚线跨接
                var hasGap = false;
                for (var g2 = lo + 1; g2 < hi; g2++) {
                    if (raw[g2].t - raw[g2 - 1].t > CONFIG.DASH_GAP_MS) { hasGap = true; break; }
                }
                if (hasGap) { series.push(null); continue; }
                var sx = 0, sy = 0;
                for (var m = lo; m < hi; m++) { sx += raw[m].t; sy += raw[m].v; }
                var mx = sx / cnt, my = sy / cnt;
                var num = 0, den = 0;
                for (var n = lo; n < hi; n++) {
                    var dx = (raw[n].t - mx) / 60000;   // 分钟
                    num += dx * (raw[n].v - my);
                    den += dx * dx;
                }
                if (den < 1e-9) { series.push(null); continue; }
                series.push(num / den);                 // 分/分钟
            }

            // ★ 再做一次 1 小时加权平滑：回归给的斜率对单条快照的跳变太敏感
            //   （CDN 一次补一大坨，斜率就在那一两点上冒尖）。用前后各 30 分钟、
            //   三角权重的加权平均压一压，最近 1 小时的点保留回归原值。
            var WIN_MS = 60 * 60 * 1000;          // 平滑窗口总宽（前后各 30 分钟）
            var HALF_W = WIN_MS / 2;
            var RAW_RECENT = 60 * 60 * 1000;      // 最新 1 小时用原值
            var tLastG = raw[raw.length - 1].t;
            var sm = [];
            for (var k2 = 0; k2 < raw.length; k2++) {
                if (raw[k2].t > tLastG - RAW_RECENT || series[k2] == null) { sm.push(series[k2]); continue; }
                var num2 = 0, den2 = 0;
                for (var k3 = 0; k3 < raw.length; k3++) {
                    if (series[k3] == null) continue;
                    var dAbs = Math.abs(raw[k3].t - raw[k2].t);
                    if (dAbs > HALF_W) continue;
                    var wgt = 1 - dAbs / HALF_W;
                    num2 += series[k3] * wgt * wgt;
                    den2 += wgt * wgt;
                }
                sm.push(den2 > 0 ? num2 / den2 : series[k2]);
            }
            series = sm;
        } else {
            for (var r = 0; r < raw.length; r++) series.push(raw[r].v);
        }

        // y 轴：窗口内（UTC日心电图只取可见部分）
        var inWin = [];
        for (var w = 0; w < raw.length; w++) {
            if (dcEcg.on) {
                if (!dcEcg.visible(raw[w].t)) continue;
            } else if (raw[w].t < curViewT0 || raw[w].t > curViewT1) continue;
            if (series[w] == null) continue;
            inWin.push(series[w]);
        }
        var allVals = inWin;
        if (!allVals.length) {
            for (var w2 = 0; w2 < series.length; w2++) {
                if (series[w2] != null) allVals.push(series[w2]);
            }
        }
        if (allVals.length < 2) {
            ctx.fillStyle = dcCv('muted');
            ctx.font = '11px system-ui, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText('窗口内数据不足以算增量速度', padL + plotW / 2, padT + plotH / 2);
            return;
        }

        var minV = Math.min.apply(null, allVals);
        var maxV = Math.max.apply(null, allVals);
        if (minV === maxV) { minV -= 1; maxV += 1; }
        var padV = (maxV - minV) * 0.08;
        minV -= padV; maxV += padV;
        // 增量速度允许为负（清榜/掉分），0 不一定在范围内，正常

        var yAt = function (v) {
            if (v < minV) v = minV;
            if (v > maxV) v = maxV;
            return padT + plotH - ((v - minV) / (maxV - minV)) * plotH;
        };

        // 全站曲线同样只保留预算内的拐点；回归和上面的时间平滑先算出每个采样点的速度。
        var globalTolPx = GLOBAL_SMOOTH_ENABLED ? plotH * GLOBAL_SMOOTH_TOLERANCE_PX : 0;
        var unitMax = Math.max(Math.abs(minV), Math.abs(maxV));
        var useWan = unitMax >= 10000;
        function fmtLocal(v) {
            if (v === 0) return '0';
            if (useWan) return (v / 10000).toFixed(1) + '万';
            if (unitMax >= 1000) {
                var kk = v / 1000;
                return (Math.abs(kk) >= 10 ? kk.toFixed(1) : kk.toFixed(2)) + 'k';
            }
            return String(Math.round(v));
        }

        ctx.fillStyle = dcCv('muted');
        ctx.font = '10px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';

        var range = maxV - minV;
        var maxLines = Math.max(2, Math.min(8, Math.floor(plotH / 28)));
        function chooseStep(r, n) {
            var ideal = r / n;
            var base = Math.pow(10, Math.floor(Math.log10(ideal)));
            var cands = [1, 2, 2.5, 5, 10].map(function (m) { return m * base; });
            var best = cands[0], bestDiff = Infinity;
            cands.forEach(function (s) {
                var count = Math.floor(r / s);
                var diff = Math.abs(count - n);
                if (diff < bestDiff) { bestDiff = diff; best = s; }
            });
            return best;
        }
        var step = chooseStep(range, maxLines);
        var start = Math.ceil(minV / step) * step;
        var ticks = [];
        for (var v = start; v <= maxV + 1e-9; v += step) ticks.push(v);
        if (ticks.length < 2) ticks = [minV, maxV];

        var lastY = -999;
        ticks.forEach(function (tv) {
            var y = yAt(tv);
            ctx.strokeStyle = dcCv('grid');
            ctx.beginPath();
            ctx.moveTo(padL, y);
            ctx.lineTo(padL + plotW, y);
            ctx.stroke();
            if (Math.abs(y - lastY) >= 14) {
                ctx.fillText(fmtLocal(tv), padL - 6, y);
                lastY = y;
            }
        });

        var color = COLOR_A[0];
        // dc: 「查看当前UTC日」心电图：前一天映射到当天窗口，当天数据覆盖前一天；分层绘制
        var dcLayers = dcEcg.on ? ['prev', 'cur'] : [null];

        ctx.save();
        ctx.beginPath();
        ctx.rect(padL, padT, plotW, plotH);
        ctx.clip();

        dcLayers.forEach(function (layerName) {
            var firstIn = -1, lastIn = -1;
            for (var fi = 0; fi < raw.length; fi++) {
                if (dcEcg.on) {
                    if (dcEcg.layer(raw[fi].t) !== layerName) continue;
                    var dfi = dcEcg.dt(raw[fi].t);
                    if (dfi == null) continue;
                    if (layerName === 'prev' && dfi <= dcEcg.tNow) continue;
                    if (dfi < curViewT0 || dfi > curViewT1) continue;
                } else if (raw[fi].t < curViewT0 || raw[fi].t > curViewT1) continue;
                if (firstIn < 0) firstIn = fi;
                lastIn = fi;
            }
            if (firstIn < 0) return;

            var drawFrom = Math.max(0, firstIn - 1);
            var drawTo = Math.min(raw.length - 1, lastIn + 1);
            var seq = [];
            for (var a = drawFrom; a <= drawTo; a++) {
                var v = series[a];
                if (v == null) continue;
                if (dcEcg.on) {
                    if (dcEcg.layer(raw[a].t) !== layerName) continue;
                    var dta = dcEcg.dt(raw[a].t);
                    if (dta == null) continue;
                    if (layerName === 'prev' && dta <= dcEcg.tNow) continue;
                }
                var x = xAt(dcEcg.on ? dcEcg.dt(raw[a].t) : raw[a].t);
                var y = yAt(v);
                var edge = 'break';
                if (seq.length) {
                    var prevSeq = seq[seq.length - 1];
                    if (isBreakAt(raw[a], 'global', scopeMode)) edge = 'break';
                    else if (raw[a].t - prevSeq.t > CONFIG.DASH_GAP_MS) edge = 'dash';
                    else if (prevSeq.raw + 1 !== a) edge = 'straight';
                    else edge = 'curve';
                }
                seq.push({ x: x, y: y, t: raw[a].t, raw: a, edge: edge });
            }
            if (!seq.length) return;
            dcReadDrawSeq(ctx, seq, {
                tolPx: globalTolPx, curve: !!dcReadCurve, color: color, dotRadius: 1.8
            });
        });
        ctx.restore();

        // 标题：绘图区上移后已没有留白，标题改画在图表内部右上角
        var scopeName = scopeMode === 'week' ? '周榜' : scopeMode === 'month' ? '月榜' : '总榜';
        ctx.fillStyle = dcCv('muted-75');
        ctx.font = '10px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'top';
        ctx.fillText(scopeName + ' 全站积分增量速度（分/分钟）', padL + plotW - 4, padT + 2);
    }


    // ---------- 面板 ----------
    function buildPanel() {
        var ui = loadUI() || {};

        var panel = document.createElement('div');
        panel.id = PANEL_ID;
        panel.style.cssText =
            'position:fixed;z-index:99999;' +
            'left:' + (ui.left != null ? ui.left : 40) + 'px;' +
            'top:' + (ui.top != null ? ui.top : 12) + 'px;' +
            'width:' + (ui.w || 560) + 'px;' +
            'height:' + (ui.h || 380) + 'px;' +
            'background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:10px;' +
            'font:13px/1.5 system-ui,sans-serif;box-shadow:0 4px 16px rgba(0,0,0,.4);' +
            'display:flex;flex-direction:column;overflow:hidden';

        var bar = document.createElement('div');
        bar.id = PANEL_ID + '-bar';
        bar.style.cssText =
            'display:flex;align-items:center;gap:8px;padding:8px 10px;cursor:move;' +
            'background:var(--panel-head,#1a1e26);border-bottom:1px solid var(--line,#252a33);user-select:none;flex:0 0 auto;flex-wrap:wrap';
        bar.innerHTML =
            '<span style="font-weight:600">积分变化图</span>' +
            '<span style="display:inline-flex;gap:4px">' +
            '<button class="wfsim-tab on" data-view="rate">增速</button>' +
            '<button class="wfsim-tab" data-view="ratio">相对增速</button>' +
            '<button class="wfsim-tab" data-view="diff">分差</button>' +
            '<button class="wfsim-tab" data-view="pts">积分</button>' +
            '<button class="wfsim-tab" data-view="pie">积分分布</button>' +
            '<button class="wfsim-tab" data-view="global">全站算力</button>' +
            '</span>' +
            '<span style="flex:1"></span>' +
            '<span id="' + PANEL_ID + '-scopebox" style="display:inline-flex;gap:4px;">' +
            '<button class="wfsim-tab" data-scope="week">周榜</button>' +
            '<button class="wfsim-tab" data-scope="month">月榜</button>' +
            '<button class="wfsim-tab on" data-scope="total">总榜</button>' +
            '</span>' +
            '<button id="' + PANEL_ID + '-x" class="wfsim-hb" title="关闭" style="margin-left:8px;">✕</button>';
        panel.appendChild(bar);

        var body = document.createElement('div');
        body.id = PANEL_ID + '-body';
        body.style.cssText = 'padding:10px 14px;display:flex;flex-direction:column;flex:1 1 auto;min-height:0';
        panel.appendChild(body);

        var topArea = document.createElement('div');
        topArea.style.cssText = 'display:flex; justify-content:space-between; align-items:flex-start; flex:0 0 auto; gap:16px; flex-wrap:wrap; margin-bottom:8px;';

        var leftCol = document.createElement('div');
        leftCol.style.cssText = 'display:flex; flex-direction:column; flex:1 1 300px; min-width:0;';

        var rightCol = document.createElement('div');
        rightCol.style.cssText = 'flex:0 0 auto; display:flex; justify-content:flex-end;';

        topArea.appendChild(leftCol);
        topArea.appendChild(rightCol);
        body.appendChild(topArea);

        // ★ 面板第一行：当前榜单前 6 名（只显示名字）
        var topNamesEl = document.createElement('div');
        topNamesEl.id = PANEL_ID + '-topnames';
        topNamesEl.style.cssText = 'font-size:11px;line-height:1.5;color:var(--text-2,#a6adbb);flex:0 0 auto;' +
            'white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-bottom:4px;';
        leftCol.appendChild(topNamesEl);

        var head = document.createElement('div');
        head.id = PANEL_ID + '-head';
        head.style.cssText = 'font-size:11px;color:var(--text,#e8eaee);word-break:break-all;flex:0 0 auto;max-height:48px;overflow:auto';
        leftCol.appendChild(head);

        var diffLine = document.createElement('div');
        diffLine.id = PANEL_ID + '-diff';
        diffLine.style.cssText = 'font-size:11px;color:var(--text-2,#a6adbb);margin-top:2px;flex:0 0 auto';
        leftCol.appendChild(diffLine);

        var legend = document.createElement('div');
        legend.id = PANEL_ID + '-legend';
        legend.style.cssText = 'margin-top:6px;font-size:11px;color:var(--text-2,#a6adbb);display:flex;gap:12px;flex-wrap:wrap;flex:0 0 auto;max-height:150px;overflow:auto';
        leftCol.appendChild(legend);

        var rangeRow = document.createElement('div');
        rangeRow.id = PANEL_ID + '-range';
        rangeRow.style.cssText = 'margin-top:6px;font-size:11px;color:var(--text-2,#a6adbb);display:flex;align-items:center;gap:8px;flex:0 0 auto;flex-wrap:wrap';
        rangeRow.innerHTML =
            '<span>展示第</span>' +
            '<input id="' + PANEL_ID + '-from" type="range" min="1" max="' + TOP_N  + '" value="' + showFrom + '" style="width:150px">' +
            '<b id="' + PANEL_ID + '-fromv" style="color:var(--text,#e8eaee)">' + showFrom + '</b>' +
            '<span>到</span>' +
            '<input id="' + PANEL_ID + '-to" type="range" min="1" max="' + TOP_N  + '" value="' + showTo + '" style="width:150px">' +
            '<b id="' + PANEL_ID + '-tov" style="color:var(--text,#e8eaee)">' + showTo + '</b>' +
            '<span>名</span>' +
            // ★ 右侧：积分柱状开关 + 坐标轴模式
            '<span style="flex:1"></span>' +
            '<span id="' + PANEL_ID + '-ptsbarwrap" style="display:none;align-items:center;gap:6px;">' +
            '<span style="color:var(--muted,#8b93a3);">坐标轴模式：</span>' +
            '<button id="' + PANEL_ID + '-ptsaxis" class="wfsim-tab" title="坐标轴 对数/线性">对数</button>' +
            '</span>';
        leftCol.appendChild(rangeRow);

        var pickRow = document.createElement('div');
        pickRow.id = PANEL_ID + '-pickrow';
        pickRow.style.cssText = 'margin-top:6px;font-size:11px;color:var(--text-2,#a6adbb);display:none;align-items:center;gap:8px;flex:0 0 auto;flex-wrap:wrap';
        pickRow.innerHTML =
            '<span>第</span>' +
            '<span id="' + PANEL_ID + '-diffFromWrap" style="position:relative;display:inline-block"></span>' +
            '<span>名 与 第</span>' +
            '<span id="' + PANEL_ID + '-diffToWrap" style="position:relative;display:inline-block"></span>' +
            '<span>名</span>';
        leftCol.appendChild(pickRow);

        // dc: 分差名次用两个下拉框；菜单高度限制在卡片内部（放不下时向上展开）
        // 选项来自当前榜单快照里具名行的真实名次：匿名者不在选项里，名次留着空缺。
        // 标签固定写在选项里，不随选中项抽掉（否则重绘后下拉框里就再也选不回它）。
        var DIFF_OPTION_CAP = 2000;
        function diffNamedOptions() {
            var snap = lastRenderHistory && lastRenderHistory.length ? lastRenderHistory[lastRenderHistory.length - 1] : null;
            if (!snap || !Array.isArray(snap.i)) return [];
            var ranks = scopeRankArray(snap);
            var names = loadIdNames();
            var rows = [];
            for (var k = 0; k < snap.i.length; k++) {
                var id = snap.i[k];
                if (id == null) continue;
                var nm = dcShowName(names[id] != null ? names[id] : names[String(id)]);
                if (!nm) nm = dcShowName(lastNames[k] || '');
                if (!nm || isAnonName(nm)) continue;
                var rk = (Array.isArray(ranks) && ranks.length === snap.i.length) ? ranks[k] : k + 1;
                if (typeof rk !== 'number' || !isFinite(rk) || rk < 1) continue;
                rows.push({ rank: rk, id: id, name: nm });
            }
            rows.sort(function (x, y) { return x.rank - y.rank || x.id - y.id; });
            if (rows.length > DIFF_OPTION_CAP) rows = rows.slice(0, DIFF_OPTION_CAP);
            return rows;
        }
        function dcEscHtml(s) {
            return String(s == null ? '' : s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
        }
        function diffLabelOf(rank) {
            var opts = diffNamedOptions();
            for (var k = 0; k < opts.length; k++) if (opts[k].rank === rank) return opts[k].rank + '. ' + opts[k].name;
            return String(rank);
        }
        var diffPickers = [];
        function closeDiffMenus() {
            diffPickers.forEach(function (p) { p.menu.style.display = 'none'; });
        }
        function makeDiffPicker(wrapId, getVal, setVal) {
            var wrapEl2 = pickRow.querySelector('#' + wrapId);
            var btn = document.createElement('button');
            btn.type = 'button';
            btn.className = 'wfsim-tab';
            btn.style.cssText = 'padding:1px 8px;min-width:40px;font-size:11px;line-height:1.4;';
            var menu = document.createElement('div');
            menu.style.cssText = 'position:absolute;left:0;margin-top:2px;z-index:60;display:none;min-width:56px;overflow-y:auto;padding:2px;background:var(--panel2,#1e222b);border:1px solid var(--line,#252a33);border-radius:6px;box-shadow:0 4px 14px rgba(0,0,0,.4)';
            wrapEl2.appendChild(btn);
            wrapEl2.appendChild(menu);
            var picker = { btn: btn, menu: menu, get: getVal, set: setVal };
            btn.addEventListener('click', function (e) {
                e.stopPropagation();
                var open = menu.style.display !== 'none';
                closeDiffMenus();
                if (open) return;
                var pr = panel.getBoundingClientRect();
                var br = btn.getBoundingClientRect();
                var below = pr.bottom - br.bottom - 8;
                var above = br.top - pr.top - 8;
                var up = below < 90 && above > below;
                menu.style.top = up ? 'auto' : '100%';
                menu.style.bottom = up ? '100%' : 'auto';
                menu.style.marginTop = up ? '0' : '2px';
                menu.style.marginBottom = up ? '2px' : '0';
                menu.style.maxHeight = Math.max(48, Math.min(220, up ? above : below)) + 'px';
                menu.style.display = 'block';
            });
            menu.addEventListener('click', function (e) {
                e.stopPropagation();
                var t = e.target;
                while (t && t !== menu) {
                    var rk = t.getAttribute && t.getAttribute('data-diff-rank');
                    if (rk) {
                        picker.set(parseInt(rk, 10));
                        closeDiffMenus();
                        return;
                    }
                    t = t.parentNode;
                }
            });
            diffPickers.push(picker);
            return picker;
        }
        makeDiffPicker(PANEL_ID + '-diffFromWrap', function () { return diffFrom; }, function (v) {
            diffFrom = v;
            syncDiffRange();
            render(lastRenderHistory);
        });
        makeDiffPicker(PANEL_ID + '-diffToWrap', function () { return diffTo; }, function (v) {
            diffTo = v;
            syncDiffRange();
            render(lastRenderHistory);
        });
        function syncDiffPickers() {
            var opts = diffNamedOptions();
            var html = '';
            for (var oi = 0; oi < opts.length; oi++) {
                html += '<div data-diff-rank="' + opts[oi].rank + '" data-diff-name="' + dcEscHtml(opts[oi].name) + '" title="' + dcEscHtml(opts[oi].rank + '. ' + opts[oi].name) + '" style="padding:2px 8px;border-radius:4px;font-size:11px;cursor:pointer;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">' +
                    dcEscHtml(opts[oi].rank + '. ' + opts[oi].name) + '</div>';
            }
            diffPickers.forEach(function (p) {
                p.menu.innerHTML = html;
                p.menu.style.maxWidth = 'min(280px, 80vw)';
                var label = diffLabelOf(p.get());
                p.btn.innerHTML = dcEscHtml(label) + ' <span style="font-size:9px;opacity:.7">▾</span>';
                p.btn.title = label;
                var items = p.menu.children;
                for (var i = 0; i < items.length; i++) {
                    var on = Number(items[i].getAttribute('data-diff-rank')) === p.get();
                    items[i].style.background = on ? 'var(--accent)' : '';
                    items[i].style.color = on ? 'var(--accent-ink)' : '';
                }
            });
        }
        document.addEventListener('click', function (e) {
            if (!pickRow.contains(e.target)) closeDiffMenus();
        });
        globalSyncDiffPickers = function () {
            // 换榜单后，选中的名次可能是匿名者的空位：落到当前榜单最近的有效具名名次。
            var opts = diffNamedOptions();
            if (opts.length) {
                var hasA = false, hasB = false;
                for (var oi = 0; oi < opts.length; oi++) {
                    if (opts[oi].rank === diffFrom) hasA = true;
                    if (opts[oi].rank === diffTo) hasB = true;
                }
                if (!hasA || !hasB) {
                    var near = function (want) {
                        var best = opts[0].rank;
                        for (var oj = 1; oj < opts.length; oj++) {
                            if (Math.abs(opts[oj].rank - want) < Math.abs(best - want)) best = opts[oj].rank;
                        }
                        return best;
                    };
                    if (!hasA) diffFrom = near(diffFrom);
                    if (!hasB) diffTo = near(diffTo);
                    if ((!hasA || !hasB) && diffFrom === diffTo && opts.length > 1) {
                        // 两个都要换、又都落到同一个最近具名者时，给另一个选一个不同的具名者。
                        var di = 0;
                        for (var dk = 0; dk < opts.length; dk++) if (opts[dk].rank === diffFrom) di = dk;
                        if (!hasB) diffTo = opts[(di + 1) % opts.length].rank;
                        else diffFrom = opts[(di + opts.length - 1) % opts.length].rank;
                    }
                }
                if (diffFrom > diffTo) {
                    var dSwap = diffFrom; diffFrom = diffTo; diffTo = dSwap;
                }
            }
            syncDiffPickers();
        };

        var rightFlex = document.createElement('div');
        rightFlex.style.cssText = 'display:flex; flex-direction:column; align-items:flex-end; gap:8px;';

        var triWrap = document.createElement('div');
        triWrap.style.cssText = 'position:relative; width:144px;  flex:0 0 auto;';

        var scrollRowEl = document.getElementById(PANEL_ID + '-scrollrow');
        if (scrollRowEl) {
            scrollRowEl.style.display = '';   // ★ 积分分布也要时间选区（区间柱依赖它）
        }
        var distRowEl0 = document.getElementById(PANEL_ID + '-distrow');
        if (distRowEl0) {
            distRowEl0.style.display = (viewMode === 'pie') ? '' : 'none';
        }
        var distCtrlEl0 = document.getElementById(PANEL_ID + '-distctrl');
        if (distCtrlEl0) {
            distCtrlEl0.style.display = (viewMode === 'pie') ? 'flex' : 'none';
        }

        var triBox = document.createElement('div');
        triBox.id = PANEL_ID + '-tribox';
        triBox.style.cssText = 'display:flex; flex-direction:column; align-items:flex-end; gap:4px; z-index: 10;';

        var triHtml = '';
        // ★ 3 行排布（1~6名）
        var layout = [
            [1, 2, 3, 4, 5],
            [2, 3, 4, 5, 6],
            [3, 4, 5, 6],
            [4, 5, 6]
        ];
        // 根据你的图示，第一列是 a，第二列是 b。我们把不同行的 b 组合展开成你需要的排列。
        // 为了方便，直接按你提供的顺序生成：
        var pairs = [
            [1,2], [1,3], [1,4], [1,5], [2,3],
            [2,4], [2,5], [3,4], [3,5], [4,5]
        ];   // dc: 去掉含第 6 名的组合

        // 每行 5 个
        for (var r = 0; r < pairs.length; r++) {
            if (r % 5 === 0) triHtml += '<div style="display:flex; gap:4px; justify-content:flex-end;">';
            var i = pairs[r][0];
            var j = pairs[r][1];
            var on = (i === Math.min(showFrom, showTo) && j === Math.max(showFrom, showTo)) ? 'on' : '';
            triHtml += '<button class="wfsim-tab ' + on + '" data-pick-a="' + i + '" data-pick-b="' + j + '" title="选中第' + i + '名到第' + j + '名" style="width:32px; padding:2px 0; font-size:11px; border-radius:4px;">' + i + '-' + j + '</button>';
            if (r % 5 === 4 || r === pairs.length - 1) triHtml += '</div>';
        }
        triBox.innerHTML = triHtml;
        triWrap.appendChild(triBox);
        rightFlex.appendChild(triWrap);
        rightCol.appendChild(rightFlex);

        function syncTriHighlight() {
            var btns = triBox.querySelectorAll('button');
            var lo = Math.min(showFrom, showTo);
            var hi = Math.max(showFrom, showTo);
            Array.prototype.forEach.call(btns, function (x) {
                var a = parseInt(x.getAttribute('data-pick-a'), 10);
                var b = parseInt(x.getAttribute('data-pick-b'), 10);
                x.classList.toggle('on', a === lo && b === hi);
            });
        }

        var wrap = document.createElement('div');
        wrap.id = PANEL_ID + '-wrap';
        wrap.style.cssText = 'position:relative; flex:1 1 auto; min-height:120px; display:flex;  margin:0 auto; width:100%;';
        var canvas = document.createElement('canvas');
        canvas.id = PANEL_ID + '-canvas';
        canvas.style.cssText = 'display:block; width:100%; height:100%;';
        // ★ 点击：积分分布 = 选中柱子；积分柱状 = 选中整行；点空白处取消高亮
        canvas.addEventListener('click', function (e) {
            var rect = canvas.getBoundingClientRect();
            var mx = (e.clientX - rect.left) * (canvas.clientWidth / rect.width || 1);
            var my = (e.clientY - rect.top) * (canvas.clientHeight / rect.height || 1);

            if (viewMode === 'pie' && distBars.length) {
                for (var bi = 0; bi < distBars.length; bi++) {
                    var bb = distBars[bi];
                    // 有效点击范围：整列到底（顶部统计带不参与）
                    if (my < 46) break;
                    if (mx >= bb.x0 - 1 && mx <= bb.x1 + 1) {
                        distPick = (distPick && distPick.idx === bb.rank) ? null : { idx: bb.rank };
                        drawChart(canvas, lastRenderHistory);
                        return;
                    }
                }
                // 点空白 → 取消高亮
                if (distPick) { distPick = null; drawChart(canvas, lastRenderHistory); }
                return;
            }

            if (viewMode === 'bars' && ptsRows.length) {
                if (my < 46) return;   // 顶部统计带不参与
                for (var ri = 0; ri < ptsRows.length; ri++) {
                    var rr = ptsRows[ri];
                    // 有效点击范围：整行左右到底
                    if (my >= rr.y0 && my < rr.y1) {
                        ptsPickRank = (ptsPickRank === rr.rank) ? null : rr.rank;
                        drawChart(canvas, lastRenderHistory);
                        return;
                    }
                }
                // 点空白 → 取消高亮
                if (ptsPickRank != null) { ptsPickRank = null; drawChart(canvas, lastRenderHistory); }
            }
        });

        // ★ 悬停：淡色矩形提示
        canvas.addEventListener('mousemove', function (e) {
            var rect = canvas.getBoundingClientRect();
            var mx = (e.clientX - rect.left) * (canvas.clientWidth / rect.width || 1);
            var my = (e.clientY - rect.top) * (canvas.clientHeight / rect.height || 1);
            var changed = false;

            if (viewMode === 'pie' && distBars.length) {
                var hover = null;
                for (var bi = 0; bi < distBars.length; bi++) {
                    if (mx >= distBars[bi].x0 - 1 && mx <= distBars[bi].x1 + 1) { hover = distBars[bi].rank; break; }
                }
                if (hover !== distHoverRank) { distHoverRank = hover; changed = true; }
            } else if (distHoverRank != null) {
                distHoverRank = null; changed = true;
            }

            if (viewMode === 'bars' && ptsRows.length) {
                var hover2 = null;
                for (var ri = 0; ri < ptsRows.length; ri++) {
                    if (my >= ptsRows[ri].y0 && my < ptsRows[ri].y1) { hover2 = ptsRows[ri].rank; break; }
                }
                if (hover2 !== ptsHoverRank) { ptsHoverRank = hover2; changed = true; }
            } else if (ptsHoverRank != null) {
                ptsHoverRank = null; changed = true;
            }

            if (viewMode === 'activity' && actPoints.length) {
                // 找最近的采样点（8px 内），高亮该用户的整条轨迹
                var bestId = null, bestD = 64;
                for (var ai = 0; ai < actPoints.length; ai++) {
                    var ap = actPoints[ai];
                    var dx = ap.x - mx, dy = ap.y - my;
                    var d2 = dx * dx + dy * dy;
                    if (d2 < bestD) { bestD = d2; bestId = ap.id; }
                }
                if (bestId !== actHoverId) { actHoverId = bestId; changed = true; }
            } else if (actHoverId != null) {
                actHoverId = null; changed = true;
            }

            if (changed) drawChart(canvas, lastRenderHistory);
        });

        canvas.addEventListener('mouseleave', function () {
            var changed = false;
            if (distHoverRank != null) { distHoverRank = null; changed = true; }
            if (ptsHoverRank != null) { ptsHoverRank = null; changed = true; }
            if (actHoverId != null) { actHoverId = null; changed = true; }
            if (changed) drawChart(canvas, lastRenderHistory);
        });
        wrap.appendChild(canvas);

        // ★ 统计文本覆盖层：HTML 渲染，可选中复制；占据顶部统计带，点击不会落到画布上
        var statsEl = document.createElement('div');
        statsEl.id = PANEL_ID + '-statstext';
        statsEl.style.cssText = 'position:absolute;left:6px;right:6px;top:0;height:44px;z-index:4;' +
            'font:11px/1.45 system-ui,sans-serif;color:var(--text-2,#a6adbb);user-select:text;-webkit-user-select:text;' +
            'cursor:text;display:none;padding:2px 175px 0 2px;pointer-events:auto;';
        wrap.appendChild(statsEl);

        // ★ 积分分布右上角：坐标轴模式
        var distCtrl = document.createElement('div');
        distCtrl.id = PANEL_ID + '-distctrl';
        distCtrl.style.cssText = 'position:absolute;top:2px;right:4px;display:none;gap:4px;z-index:5;align-items:center;';
        distCtrl.innerHTML =
            '<span style="color:var(--muted,#8b93a3);font-size:10px;">坐标轴模式：</span>' +
            '<button id="' + PANEL_ID + '-distlog" class="wfsim-tab" title="坐标轴 对数/线性">对数</button>';
        wrap.appendChild(distCtrl);

        function syncDistCtrl() {
            // ★ 用 distCtrl.querySelector：此时 wrap 还没挂到 document 上，document.getElementById 找不到
            var lb = distCtrl.querySelector('#' + PANEL_ID + '-distlog');
            if (lb) {
                lb.textContent = distLogScale ? '对数' : '线性';
                lb.classList.toggle('on', distLogScale);
            }
        }
        distCtrl.querySelector('#' + PANEL_ID + '-distlog').addEventListener('click', function () {
            distLogScale = !distLogScale;
            syncDistCtrl();
            drawChart(canvas, lastRenderHistory);
        });
        syncDistCtrl();

        // ★ 区间柱 / 活跃画像：坐标轴模式（按钮在名次筛选行右侧，两个模式共用）
        var ptsAxisBtn = rangeRow.querySelector('#' + PANEL_ID + '-ptsaxis');
        var ptsBarWrap = rangeRow.querySelector('#' + PANEL_ID + '-ptsbarwrap');

        function axisModeValue() {
            return (viewMode === 'activity') ? actLogScale : ptsBarLog;
        }
        function syncPtsBarUI() {
            if (ptsAxisBtn) {
                var on = axisModeValue();
                ptsAxisBtn.textContent = on ? '对数' : '线性';
                ptsAxisBtn.classList.toggle('on', on);
            }
            if (ptsBarWrap) {
                ptsBarWrap.style.display =
                    (viewMode === 'bars' || viewMode === 'activity') ? 'inline-flex' : 'none';
            }
        }
        if (ptsAxisBtn) {
            ptsAxisBtn.addEventListener('click', function () {
                if (viewMode === 'activity') actLogScale = !actLogScale;
                else ptsBarLog = !ptsBarLog;
                syncPtsBarUI();
                drawChart(canvas, lastRenderHistory);
            });
        }
        syncPtsBarUI();

        body.appendChild(wrap);

        var foot = document.createElement('div');
        foot.style.cssText = 'margin-top:6px;font-size:10px;color:var(--muted,#8b93a3);display:flex;justify-content:space-between;align-items:center;flex:0 0 auto;gap:6px;flex-wrap:nowrap;white-space:nowrap';

        // ★ 左下角：只放菜单按钮的容器。「图像平滑」单独在 readCenter 的左侧，右侧工具不动。
        var sliderWrap = document.createElement('div');
        sliderWrap.id = PANEL_ID + '-sliderwrap';
        sliderWrap.style.cssText = 'display:inline-flex;gap:12px;align-items:center;flex:0 0 auto;white-space:nowrap;';

        // 容差调节滑块：0 ~ 40%
        var SLIDER_MIN = 0;
        var SLIDER_MAX = 40;
        // ★ 像素容差滑块要在 jumpToDefault 里改，提到这里先声明（下面 buildPanel 才会赋值）
        var ratePxInp = null, ratioPxInp = null, globalPxInp = null, diffPxInp = null;
        var ratePxVal = null, ratioPxVal = null, globalPxVal = null, diffPxVal = null;
        function createSlider(label, id, initialVal, maxVal) {
            var wrap = document.createElement('div');
            wrap.id = PANEL_ID + '-' + id;
            wrap.style.cssText = 'display:flex;align-items:center;gap:4px;';
            wrap.innerHTML =
                '<span>' + label + '</span>' +
                '<input type="range" id="' + PANEL_ID + '-' + id + '-input" min="' + SLIDER_MIN + '" max="' + maxVal + '" value="' + initialVal + '" style="width:75px">' +
                '<b id="' + PANEL_ID + '-' + id + '-val" style="color:var(--text,#e8eaee)">' + initialVal + '</b>';
            return wrap;
        }
        function pctInit(v) {
            var n = Math.round(v * 100);
            return Math.max(SLIDER_MIN, Math.min(SLIDER_MAX, n));
        }
        // ★ 底栏左侧挨着菜单的「图像平滑」总滑块：0 = 原始，1..20 整数档越平滑，按时间选区长度联动容差 / 窗口 / 规则配比 / 画法
        var readGroup = createSlider('图像平滑', 'slider-read', dcReadLevel, DC_READ_MAX);
        readGroup.style.flex = '0 0 auto';
        var readInp = readGroup.querySelector('#' + PANEL_ID + '-slider-read-input');
        readInp.step = '1';
        var readVal = readGroup.querySelector('#' + PANEL_ID + '-slider-read-val');
        readVal.style.cssText = 'display:inline-block;flex:0 0 2.4ch;width:2.4ch;text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums;';
        var readState = document.createElement('span');
        readState.id = PANEL_ID + '-slider-read-state';
        readState.textContent = '已改单项';
        readState.style.cssText = 'font-size:9px;line-height:1;white-space:nowrap;color:#4a9eff;';
        readState.hidden = true;
        readGroup.appendChild(readState);
        readGroup.title = '0 = 原始折线；1–20 整数档，数字越大越平顺。按时间选区长度联动像素容差、增速平滑窗口、规则配比和画法；单项在菜单里改过后数字变蓝并标「已改单项」，再拖这里会重新统一四项设置。';
        var ratePxSlider = createSlider('增速', 'slider-rate-px', pctInit(CONFIG.RATE_SMOOTH_TOLERANCE_PX), SLIDER_MAX);
        var ratioPxSlider = createSlider('相对增速', 'slider-ratio-px', pctInit(CONFIG.RATIO_SMOOTH_TOLERANCE_PX), SLIDER_MAX);
        var globalPxSlider = createSlider('全站算力', 'slider-global-px', pctInit(CONFIG.GLOBAL_SMOOTH_TOLERANCE_PX), SLIDER_MAX);
        // ★ 分差：折线模式把它当弦误差去抖预算，曲线模式当保边平滑的范围尺度（0 = 原始）
        var diffPxSlider = createSlider('分差', 'slider-diff-px', pctInit(CONFIG.DIFF_SMOOTH_TOLERANCE_PX), SLIDER_MAX);

        var rateGroup = ratePxSlider;
        var ratioGroup = ratioPxSlider;
        var globalGroup = globalPxSlider;
        var diffGroup = diffPxSlider;

        // ★ 图像平滑自定义调节：增速的平滑窗口、平滑规则和线型（放在菜单打开的弹层里，不占底栏）
        var smoothRow = document.createElement('div');
        smoothRow.id = PANEL_ID + '-smoothrow';
        smoothRow.style.cssText = 'flex:0 0 auto;display:none;align-items:center;gap:8px;font-size:10px;color:var(--muted,#8b93a3);';
        smoothRow.innerHTML =
            '<span id="' + PANEL_ID + '-smoothwinwrap" style="display:inline-flex;align-items:center;gap:4px">' +
            '<span>平滑窗口</span>' +
            '<input type="range" id="' + PANEL_ID + '-slider-rate-window-input" min="0" max="12" step="0.1" value="' + rateSmoothWindowH + '" style="width:80px">' +
            '<b id="' + PANEL_ID + '-slider-rate-window-val" style="color:var(--text,#e8eaee);display:inline-block;flex:0 0 36px;width:36px;text-align:left">' + (rateSmoothWindowH > 0 ? rateSmoothWindowH + 'h' : '关闭') + '</b>' +
            '</span>';
        var rateRuleBtn = mkBtn('规则：' + dcReadRuleLabel(),
            '平滑规则。对称：取点前后各半个窗口的数据加权平均。\n向后：前面的窗口最多 30 分钟（小窗口取总宽度的 1/4），其余窗口取点之后的数据。\n联动：总滑块升高时，从对称连续偏向向后看。\nWFSim 要等另一名用户验算通过才发放积分，头部用户算得快时更多的信号来自后面的数据。',
            function () {
                dcReadAuto = false;
                rateSmoothRuleMix = rateSmoothRuleMix >= 0.5 ? 0 : 1;
                dcReadSave();
                render(lastRenderHistory);
            });
        var lineModeBtn = mkBtn('线条：' + (dcReadCurve ? '曲线' : '折线'),
            '默认画保形曲线（平滑转折，不会冲出数据点）。切到折线则只保留预算内的拐点并用直线连接。',
            function () {
                dcReadAuto = false;
                dcReadCurve = !dcReadCurve;
                dcReadSave();
                render(lastRenderHistory);
            });
        smoothRow.appendChild(rateRuleBtn);
        smoothRow.appendChild(lineModeBtn);
        var rateWinInp = smoothRow.querySelector('#' + PANEL_ID + '-slider-rate-window-input');
        var rateWinVal = smoothRow.querySelector('#' + PANEL_ID + '-slider-rate-window-val');

        // ★ 绘图采样间隔滑块：10~120 分钟，每 10 分钟一档；只做前端绘图抽稀
        var computeGroup = document.createElement('div');
        computeGroup.id = PANEL_ID + '-slider-compute-step';
        computeGroup.style.cssText = 'display:inline-flex;align-items:center;gap:4px;flex:0 0 auto;';
        computeGroup.title = '绘图采样间隔：每 N 分钟取一帧参与绘图计算（按实际采样间隔换算；当前采样每 ' + dcSampleLabel() + '一次）。只抽稀绘图计算，服务端仍按原采样间隔保存。';
        computeGroup.innerHTML =
            '<span>绘图采样间隔</span>' +
            '<input type="range" id="' + PANEL_ID + '-slider-compute-step-input" min="10" max="' + DC_COMPUTE_STEP_MAX + '" step="10" value="' + dcComputeStepMin + '" style="width:75px">' +
            '<b id="' + PANEL_ID + '-slider-compute-step-val" style="color:var(--text,#e8eaee);display:inline-block;flex:0 0 32px;width:32px;text-align:left">' + dcComputeStepMin + 'm</b>';

        // ★ 「数据」菜单：把原来散在页脚的 匿名备注 / 绕缓存 / 导出 收进一个按钮下的二级菜单。
        //   位置就沿用原来「匿名备注(n)」那一格。
        var remarkRow = document.createElement('div');
        remarkRow.id = PANEL_ID + '-remarkrow';
        remarkRow.style.cssText = 'position:relative;display:inline-flex;align-items:center;flex:0 0 auto;font-size:10px;color:var(--muted,#8b93a3);';
        remarkRow.innerHTML =
            '<div id="' + PANEL_ID + '-remarkhead" title="菜单：图像平滑自定义调节 / 用户备注 / 绕缓存 / 加速豁免 / 导出" ' +
            'style="cursor:pointer;user-select:none;color:var(--text-2,#a6adbb);white-space:nowrap;">' +
            '菜单 ▾</div>' +
            // 二级菜单（默认隐藏，点按钮展开，点外面/按 Esc 收起）
            '<div id="' + PANEL_ID + '-datamenu" style="display:none;position:absolute;left:0;bottom:20px;' +
            'min-width:168px;background:var(--surface,#221b0d);border:1px solid var(--line-strong,#2c323d);border-radius:6px;' +
            'padding:4px;z-index:9999;box-shadow:0 6px 18px rgba(0,0,0,.45);">' +
            // 绕缓存
            '<div class="' + PANEL_ID + '-mi" data-mi="bust" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;white-space:nowrap;user-select:none;">绕缓存:关</div>' +
            // 加速豁免
            '<div class="' + PANEL_ID + '-mi" data-mi="exempt" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;">加速豁免' +
            '<span id="' + PANEL_ID + '-exemptn" style="color:var(--muted,#8b93a3)"></span></div>' +
            // 采样间隔
            '<div class="' + PANEL_ID + '-mi" data-mi="tiers" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;">采样间隔…</div>' +
            '<div class="' + PANEL_ID + '-mi" data-mi="logline" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;">纵轴分界 ' + dcLogLineLabel() + '…</div>' +
            '<div class="' + PANEL_ID + '-mi" data-mi="readadvanced" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;">图像平滑自定义调节</div>' +
            // 主题（深色 / 浅色）
            '<div class="' + PANEL_ID + '-mi" data-mi="theme" style="padding:4px 8px;border-radius:4px;' +
            'cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;">主题：深色</div>' +
            '</div>';
        sliderWrap.appendChild(remarkRow);

        var dataMenuEl = remarkRow.querySelector('#' + PANEL_ID + '-datamenu');
        var remarkHeadEl = remarkRow.querySelector('#' + PANEL_ID + '-remarkhead');

        function openDataMenu(open) {
            dataMenuEl.style.display = open ? 'block' : 'none';
            remarkHeadEl.style.color = open ? 'var(--text,#e8eaee)' : 'var(--text-2,#a6adbb)';
        }
        function toggleDataMenu() {
            openDataMenu(dataMenuEl.style.display !== 'block');
        }
        remarkHeadEl.addEventListener('click', function (ev) {
            ev.stopPropagation();
            toggleDataMenu();
        });
        // 点菜单外部 / 按 Esc 收起
        document.addEventListener('click', function (ev) {
            if (dataMenuEl.style.display !== 'block') return;
            if (remarkRow.contains(ev.target)) return;
            openDataMenu(false);
        });
        document.addEventListener('keydown', function (ev) {
            if (ev.key === 'Escape' && dataMenuEl.style.display === 'block') openDataMenu(false);
        });

        // 菜单项悬停高亮（用 class 切换，不写内联背景，避免和"开/关"着色打架）
        Array.prototype.forEach.call(dataMenuEl.querySelectorAll('.' + PANEL_ID + '-mi'), function (mi) {
            mi.addEventListener('mouseenter', function () { mi.style.background = 'var(--hover,#262b35)'; });
            mi.addEventListener('mouseleave', function () { mi.style.background = 'transparent'; });
        });

        // ---- 菜单项：图像平滑自定义调节（在可拖动的弹层里改，底栏位置始终不变）----
        var readAdvMi = dataMenuEl.querySelector('[data-mi="readadvanced"]');
        if (readAdvMi) {
            readAdvMi.addEventListener('click', function (ev) {
                ev.stopPropagation();
                openReadDialog();
            });
        }

        // ---- 菜单项：深色 / 浅色主题 ----
        var themeMi = dataMenuEl.querySelector('[data-mi="theme"]');
        if (themeMi) {
            themeMi.addEventListener('click', function (ev) {
                ev.stopPropagation();
                dcApplyTheme(dcIsLight() ? 'dark' : 'light', true);
                dcSyncThemeMenu();
            });
            dcSyncThemeMenu();
        }

        // ---- 菜单项：绕缓存 ----
        var bustMi = dataMenuEl.querySelector('[data-mi="bust"]');
        function refreshBustMi() {
            bustMi.textContent = bustCache ? '绕缓存:开' : '绕缓存:关';
            bustMi.style.color = bustCache ? 'var(--text,#e8eaee)' : 'var(--text-2,#a6adbb)';
            bustMi.title = '绕开服务端 60 秒缓存，让数据更新更快。代价是服务端每次都要重算，' +
                           '而且只能快到「上一个 isolate 的 60 秒窗口」，不是真正的实时';
        }
        refreshBustMi();
        bustMi.addEventListener('click', function (ev) {
            ev.stopPropagation();
            bustCache = !bustCache;
            var u = loadUI() || {};
            u.bust = bustCache;
            saveUI(u);
            refreshBustMi();
            presetToast(bustCache ? '已绕开服务端缓存' : '回到服务端缓存');
            tick();
            scheduleNext(pollMs());
        });

        // ---- 菜单项：加速豁免 ----
        dataMenuEl.querySelector('[data-mi="exempt"]').addEventListener('click', function (ev) {
            ev.stopPropagation();
            openDataMenu(false);
            toggleExemptPanel();
        });

        // ---- 菜单项：采样间隔 ----
        var tiersMi = dataMenuEl.querySelector('[data-mi="tiers"]');
        if (tiersMi) {
            tiersMi.title = '分层降采样的间隔表：写得越密，历史越省空间；越松，界面越顺滑';
            tiersMi.addEventListener('click', function (ev) {
                ev.stopPropagation();
                openDataMenu(false);
                toggleTierPanel();
            });
        }
        // 菜单上的计数：手动豁免了几个
        function refreshExemptMenuCount() {
            var span = dataMenuEl.querySelector('#' + PANEL_ID + '-exemptn');
            if (!span) return;
            var cfg = loadExemptCfg();
            var n = exemptIds().length;
            span.textContent = n ? ' (' + n + (cfg.auto ? '+榜首' : '') + ')' : (cfg.auto ? ' (榜首)' : '');
        }
        exemptMenuCountFn = refreshExemptMenuCount;
        refreshExemptMenuCount();

// ---- 菜单项：线性 / 对数分界（增速图纵轴）----
        // 本地访问（网页本机）与油猴脚本版可用；网页远程访问时 shim 会把这一项藏起来
        var loglineMi = dataMenuEl.querySelector('[data-mi="logline"]');
        if (loglineMi) {
            loglineMi.addEventListener('click', function (ev) {
                ev.stopPropagation();
                openDataMenu(false);
                var cur = dcGetLogLine();
                var ans = window.prompt(
                    '增速图「线性 / 对数」分界（分/分钟）。\n' +
                    '窗口内最大值超过它时，超出部分压进对数段；填 0 表示永远不用对数段。\n' +
                    '默认 2000。',
                    cur >= 1e6 ? '0' : String(cur)
                );
                if (ans === null) return;
                var v = parseFloat(ans);
                if (!isFinite(v) || v < 0) return;
                try { localStorage.setItem('wfsim-hist-logline-v1', String(v)); } catch (e) {}
                // ★ 站点共享：本机改的值推给服务端，其他访客的默认值就跟着变（和记录点一样）
                if (window.__dcPushLogLine) { window.__dcPushLogLine(v); return; }
                location.reload();
            });
        }

        // ★ 底栏中段：总滑块「图像平滑」贴左挨着菜单，状态小字贴右挨着记录点/视角，两端各自顶到按钮旁。
        var readCenter = document.createElement('div');
        readCenter.id = PANEL_ID + '-readcenter';
        readCenter.style.cssText = 'display:flex;flex:1 1 auto;min-width:0;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;row-gap:4px;';
        readCenter.appendChild(readGroup);

        // ★ 图像平滑自定义调节收进菜单弹层，打开、拖动和关闭都不改底栏布局。
        smoothRow.style.display = 'flex';
        smoothRow.style.flexWrap = 'wrap';
        smoothRow.style.whiteSpace = 'normal';
        smoothRow.style.rowGap = '6px';
        smoothRow.style.fontSize = '11px';
        smoothRow.style.color = 'var(--text-2,#a6adbb)';
        var readMask = document.createElement('div');
        readMask.id = PANEL_ID + '-readmask';
        readMask.style.cssText = 'position:fixed;left:0;top:0;right:0;bottom:0;z-index:100050;display:none;background:rgba(0,0,0,.28);';
        readMask.innerHTML =
            '<div id="' + PANEL_ID + '-readdlg" role="dialog" aria-modal="true" aria-labelledby="' + PANEL_ID + '-readtitle" style="position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:min(390px,calc(100vw - 24px));max-height:calc(100vh - 24px);overflow:auto;box-sizing:border-box;padding:12px 14px;background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:12px;box-shadow:0 20px 56px rgba(0,0,0,.55);font:13px/1.5 system-ui,sans-serif;white-space:normal;text-align:left;">' +
              '<div id="' + PANEL_ID + '-readdrag" style="display:flex;align-items:center;gap:8px;margin:-6px -8px 6px;padding:6px 8px;cursor:move;touch-action:none;user-select:none;-webkit-user-select:none;"><b id="' + PANEL_ID + '-readtitle" style="font-size:13px;">图像平滑自定义调节</b><span style="flex:1"></span><button id="' + PANEL_ID + '-read-close" type="button" style="background:transparent;border:1px solid var(--line,#252a33);color:var(--text-2,#a6adbb);border-radius:8px;padding:2px 8px;font:inherit;font-size:11px;cursor:pointer;">关闭</button></div>' +
              '<div style="font-size:11px;line-height:1.6;color:var(--muted,#8b93a3);margin-bottom:8px;">在这里单独改某一项，就按单项值绘图；再拖底栏的「图像平滑」，会按总档位重新统一容差、增速窗口、规则配比和画法。</div>' +
              '<div style="font-size:11px;color:var(--muted,#8b93a3);margin:2px 0 4px;">像素容差 <span style="opacity:.8">（占图高 0–40%，0 = 关闭）</span></div>' +
              '<div id="' + PANEL_ID + '-readtols" style="display:flex;flex-direction:column;gap:5px;"></div>' +
              '<div style="border-top:1px solid var(--line,#252a33);margin:10px 0 6px;"></div>' +
              '<div style="font-size:11px;color:var(--muted,#8b93a3);margin-bottom:4px;">增速图的窗口、规则与线型</div>' +
              '<div id="' + PANEL_ID + '-readsmooth" style="display:flex;flex-direction:column;align-items:flex-start;gap:6px;"></div>' +
              '<div style="border-top:1px solid var(--line,#252a33);margin:10px 0 6px;"></div>' +
              '<div style="font-size:11px;color:var(--muted,#8b93a3);margin-bottom:4px;">绘图采样间隔（只影响前端取帧，不改原始历史）</div>' +
              '<div id="' + PANEL_ID + '-readcompute"></div>' +
            '</div>';
        document.documentElement.appendChild(readMask);
        var readDlg = readMask.querySelector('#' + PANEL_ID + '-readdlg');
        var readDragBar = readDlg.querySelector('#' + PANEL_ID + '-readdrag');
        readMask.querySelector('#' + PANEL_ID + '-readtols').appendChild(rateGroup);
        readMask.querySelector('#' + PANEL_ID + '-readtols').appendChild(ratioGroup);
        readMask.querySelector('#' + PANEL_ID + '-readtols').appendChild(globalGroup);
        readMask.querySelector('#' + PANEL_ID + '-readtols').appendChild(diffGroup);
        readMask.querySelector('#' + PANEL_ID + '-readsmooth').appendChild(smoothRow);
        readMask.querySelector('#' + PANEL_ID + '-readcompute').appendChild(computeGroup);
        var readLastFocus = null;
        var readDrag = null;
        function clampReadDialog() {
            if (readMask.style.display !== 'block' || readDlg.style.transform !== 'none') return;
            var dr = readDlg.getBoundingClientRect();
            var w = dr.width, h = dr.height;
            var nx = Math.max(0, Math.min(Math.max(0, window.innerWidth - w), parseFloat(readDlg.style.left) || 0));
            var ny = Math.max(0, Math.min(Math.max(0, window.innerHeight - h), parseFloat(readDlg.style.top) || 0));
            readDlg.style.left = nx + 'px';
            readDlg.style.top = ny + 'px';
        }
        function openReadDialog() {
            if (typeof openDataMenu === 'function') openDataMenu(false);
            readLastFocus = document.activeElement;
            readMask.style.display = 'block';
            clampReadDialog();
            var closeBtn = readMask.querySelector('#' + PANEL_ID + '-read-close');
            if (closeBtn && closeBtn.focus) { try { closeBtn.focus({ preventScroll: true }); } catch (e) {} }
        }
        function closeReadDialog() {
            if (readMask.style.display !== 'block') return;
            readDrag = null;
            readMask.style.display = 'none';
            if (readLastFocus && readLastFocus.focus) { try { readLastFocus.focus({ preventScroll: true }); } catch (e) {} }
        }
        readMask.querySelector('#' + PANEL_ID + '-read-close').addEventListener('click', closeReadDialog);
        // 点遮罩空白、点面板空白都不关闭；只能点「关闭」或按 Esc。
        readDragBar.addEventListener('pointerdown', function (ev) {
            if (ev.pointerType === 'mouse' && ev.button !== 0) return;
            if (ev.target && ev.target.closest && ev.target.closest('button')) return;
            var r = readDlg.getBoundingClientRect();
            readDlg.style.transform = 'none';
            readDlg.style.left = r.left + 'px';
            readDlg.style.top = r.top + 'px';
            readDrag = { id: ev.pointerId, x: ev.clientX, y: ev.clientY, left: r.left, top: r.top };
            try { readDragBar.setPointerCapture(ev.pointerId); } catch (e) {}
            ev.preventDefault();
        });
        readDragBar.addEventListener('pointermove', function (ev) {
            if (!readDrag || readDrag.id !== ev.pointerId) return;
            var dr = readDlg.getBoundingClientRect();
            var w = dr.width, h = dr.height;
            var nx = readDrag.left + ev.clientX - readDrag.x;
            var ny = readDrag.top + ev.clientY - readDrag.y;
            nx = Math.max(0, Math.min(Math.max(0, window.innerWidth - w), nx));
            ny = Math.max(0, Math.min(Math.max(0, window.innerHeight - h), ny));
            readDlg.style.left = nx + 'px';
            readDlg.style.top = ny + 'px';
        });
        function endReadDrag(ev) {
            if (!readDrag || (ev && ev.pointerId !== readDrag.id)) return;
            try { readDragBar.releasePointerCapture(readDrag.id); } catch (e) {}
            readDrag = null;
        }
        readDragBar.addEventListener('pointerup', endReadDrag);
        readDragBar.addEventListener('pointercancel', endReadDrag);
        window.addEventListener('resize', clampReadDialog);
        document.addEventListener('keydown', function (ev) {
            if ((ev.key === 'Escape' || ev.key === 'Esc') && readMask.style.display === 'block') { ev.preventDefault(); closeReadDialog(); }
        });

        // 底栏 DOM 顺序：[左下菜单][中段：左滑杆、右小字（由 shim 填入）][计数（隐藏）][右下工具]。
        foot.appendChild(sliderWrap);
        foot.appendChild(readCenter);


        // 原来的 cnt 和 tools 照常添加
        var cnt = document.createElement('span');
        cnt.id = PANEL_ID + '-count';
        cnt.style.cssText = 'flex-shrink:1;overflow:hidden;text-overflow:ellipsis;margin-left:auto;margin-right:10px'; // 让 cnt 靠右
        foot.appendChild(cnt);

        var tools = document.createElement('span');
        tools.style.cssText = 'display:inline-flex;gap:6px;align-items:center';
        function mkBtn(text, title, fn) {
            var b = document.createElement('button');
            b.textContent = text;
            b.title = title;
            b.style.cssText =
                'background:none;border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);border-radius:5px;' +
                'padding:1px 5px;font-size:10px;line-height:1.4;cursor:pointer;white-space:nowrap';
            b.addEventListener('click', fn);
            return b;
        }

        // ★ 刷新间隔下拉框已移除（原来可选 1/2/5/10/30 分钟）。
        //   现在间隔由 pollMs() 从「采样间隔」表的最近一档自动推出，见 pollMs() 的说明。

        // ★ 绕缓存 / 导出 已收进「数据 ▾」二级菜单（见 sliderWrap 的 remarkRow）
        tools.appendChild(mkBtn('刷新', '立即拉取榜单', function () {
            forceRefresh();
        }));
        tools.appendChild(mkBtn('清除20%', '删掉最早的数据', function () {
            trimByFraction(0.20, false);
        }));
        tools.appendChild(mkBtn('清除序号', '弹窗输入序号后剔除数据（1 = 最新，逗号分隔，减号表范围，如 1,3,5-7）', function () {
            trimByIndexList();
        }));

        // ★ 时间轴记录点起点：把当前时间选区的左端记下来，刷新网页后仍从这里开始。
        //   按「两组 × 榜单」共用：增速/相对增速/活跃画像/全站算力 一组，分差/积分 一组。
        //   语义 = 「网站故障修好之后的那个时间点」，左键按一次就覆盖，右键取消，不弹确认框。
        //   区间柱有自己的窗口记忆、积分分布没有时间轴，都不受影响。
        var defLeftBtnObj = mkBtn('记录点未设置', '', function () {
            var h = lastRenderHistory;
            // ★ 每次按下就用「当前左把手所在时刻」覆盖，不做二次确认
            var t = (curViewT0 != null) ? curViewT0 : (h.length ? h[0].t : null);
            if (t == null) { presetToast('还没有数据'); return; }
            dcUtcDayView = false;
            setLeftMark(viewMode, scopeMode, t);
            leftMarkClearedTab = null;
            delete leftMarkTemp[leftMarkSlotNow()];   // 落盘了就不再需要临时值
            leftMarkT = t;
            refreshDefLeftBtn();
            presetToast('时间轴记录点已更新');
            render(lastRenderHistory);
        });
        // ★ 固定宽度：mkBtn 用的是 flex 子项，只写 maxWidth 会跟文字一起「收缩到内容宽度」，
        //   文字一变（时间轴记录点:未设 → 时间轴记录点:已设）按钮就跳；同时 flex 子项默认 shrink:1，
        //   工具栏挤的时候它会缩，视觉上像是"宽度跑到别的按钮上"了。
        defLeftBtnObj.style.flex = '0 0 auto';
        defLeftBtnObj.style.width = '84px';
        defLeftBtnObj.style.maxWidth = '84px';
        defLeftBtnObj.style.boxSizing = 'border-box';
        defLeftBtnObj.style.overflow = 'hidden';
        defLeftBtnObj.style.textOverflow = 'ellipsis';
        defLeftBtnObj.style.textAlign = 'center';
        // ★ 右键 = 取消本组的时间轴记录点起点（左键每次按下都是覆盖，不再走确认框）
        defLeftBtnObj.addEventListener('contextmenu', function (ev) {
            ev.preventDefault();
            if (viewMode === 'bars' || viewMode === 'pie') return;
            if (loadLeftMark(viewMode, scopeMode) == null) return;
            dcUtcDayView = false;
            clearLeftMark(viewMode, scopeMode);
            leftMarkClearedTab = leftMarkSlotNow();
            delete leftMarkTemp[leftMarkSlotNow()];
            leftMarkT = null;
            viewSpanMs = VIEW_MAX_MS;
            viewEndT = null;
            followLatest = true;
            refreshDefLeftBtn();
            presetToast('已取消时间轴记录点');
            render(lastRenderHistory);
        });

        tools.appendChild(defLeftBtnObj);
        // 交给 IIFE 级的 refreshDefLeftBtn 接管（按钮本身也挂在那边的变量上）
        defLeftBtn = defLeftBtnObj;
        refreshDefLeftBtn();

        // dc: 「查看当前UTC日」按钮，放在记录点按钮右侧（眼睛图标）
        var defUtcDayBtnObj = mkBtn('', '查看当前UTC日', function () {
            if (viewMode === 'bars' || viewMode === 'pie') { presetToast('该模式不使用时间轴'); return; }
            var h = lastRenderHistory || [];
            if (!h.length) { presetToast('还没有数据'); return; }
            var tMax = h[h.length - 1].t;
            var todayStart = Math.floor(Date.now() / 86400000) * 86400000;
            if (tMax < todayStart) { presetToast('当前 UTC 日还没有数据'); return; }
            dcUtcDayView = true;
            followLatest = true;
            viewEndT = null;
            viewSpanMs = 86400000;
            refreshDefLeftBtn();
            presetToast('时间轴已切到当前 UTC 日');
            render(lastRenderHistory);
        });
        defUtcDayBtnObj.style.flex = '0 0 auto';
        defUtcDayBtnObj.style.display = 'inline-flex';
        defUtcDayBtnObj.style.alignItems = 'center';
        defUtcDayBtnObj.style.justifyContent = 'center';
        defUtcDayBtnObj.innerHTML = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" style="display:block;pointer-events:none"><path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z"/><circle cx="12" cy="12" r="3"/></svg>';
        defUtcDayBtnObj.setAttribute('aria-label', '查看当前UTC日');
        tools.appendChild(defUtcDayBtnObj);
        defUtcDayBtn = defUtcDayBtnObj;
        refreshDefLeftBtn();

        var scrollRow = document.createElement('div');
        scrollRow.id = PANEL_ID + '-scrollrow';   // dc: 积分分布模式要隐藏时间滑块
        scrollRow.style.cssText = 'margin-top:8px;flex:0 0 auto;font-size:10px;color:var(--muted,#8b93a3);width:100%;position:relative;padding-bottom:8px;';

        scrollRow.innerHTML =
            '<div style="display:flex;justify-content:center;margin-bottom:4px">' +
            '<span id="' + PANEL_ID + '-scrollLblSpan" style="color:var(--text,#e8eaee);white-space:nowrap">--</span>' +
            '</div>' +
            // 容器：留出高度放滑块
            '<div style="position:relative;height:16px;margin:0 6px;display:flex;align-items:center;">' +

            // 时间轴
            '<div id="' + PANEL_ID + '-track" style="position:relative;width:100%;height:8px;background:var(--panel2,#1e222b);border-radius:2px;user-select:none;cursor:pointer;border:1px solid var(--line,#252a33);">' +
            // 底层渐变
            '<div style="position:absolute;top:0;left:0;right:0;bottom:0;border-radius:2px;background:linear-gradient(to right, rgba(var(--accent-rgb,74,158,255),0.05) 0%, rgba(var(--accent-rgb,74,158,255),0.05) 40%, rgba(var(--accent-rgb,74,158,255),0.35) 100%);pointer-events:none;"></div>' +
            // 非线性分界线
            '<div style="position:absolute;top:0;bottom:0;left:60%;width:2px;background:var(--line-strong,rgba(255,255,255,0.2));pointer-events:none;box-shadow: -1px 0 3px rgba(0,0,0,0.5);"></div>' +
            // 选区背景
            '<div id="' + PANEL_ID + '-sel" style="position:absolute;top:0;bottom:0;background:rgba(var(--accent-rgb,74,158,255),0.4);border-radius:2px;pointer-events:auto;cursor:grab;"></div>' +
            '</div>' +

            // 左滑块：12x12px，左半圆 (z-index更高，显示在右滑块之上)
            '<div id="' + PANEL_ID + '-hL" style="position:absolute;width:12px;height:12px;margin-left:-6px;background:var(--accent,#4a9eff);border-radius:6px 0 0 6px;cursor:ew-resize;z-index:10;box-shadow:2px 0 6px rgba(0,0,0,0.6);">' +
            '<div style="position:absolute;top:0;bottom:0;left:-6px;right:0;"></div>' +
            '</div>' +

            // 右滑块：12x12px，右半圆 (z-index较低)
            '<div id="' + PANEL_ID + '-hR" style="position:absolute;width:12px;height:12px;margin-left:-6px;background:var(--accent,#4a9eff);border-radius:0 6px 6px 0;cursor:ew-resize;z-index:5;box-shadow:-2px 0 6px rgba(0,0,0,0.6);">' +
            '<div style="position:absolute;top:0;bottom:0;left:0;right:-6px;"></div>' +
            '</div>' +
            '</div>';
        foot.appendChild(cnt);
        foot.appendChild(tools);
        body.appendChild(scrollRow);

        // ★ 积分分布专用：用户选区滑块（复用时间选区的样式）
        var distRow = document.createElement('div');
        distRow.id = PANEL_ID + '-distrow';
        distRow.style.cssText = 'margin-top:8px;flex:0 0 auto;font-size:10px;color:var(--muted,#8b93a3);width:100%;position:relative;padding-bottom:8px;display:none;';
        distRow.innerHTML =
            '<div style="display:flex;justify-content:center;margin-bottom:4px">' +
            '<span id="' + PANEL_ID + '-distlbl" style="color:var(--text,#e8eaee);white-space:nowrap">--</span>' +
            '</div>' +
            '<div id="' + PANEL_ID + '-distwrap" style="position:relative;height:16px;margin:0 6px;">' +
            '<div id="' + PANEL_ID + '-disttrack" style="position:absolute;left:0;right:0;top:4px;height:8px;background:var(--panel2,#1e222b);border-radius:2px;user-select:none;cursor:pointer;border:1px solid var(--line,#252a33);">' +
            '<div id="' + PANEL_ID + '-distsel" style="position:absolute;top:0;bottom:0;background:rgba(var(--accent-rgb,74,158,255),0.4);border-radius:2px;pointer-events:auto;cursor:grab;"></div>' +
            '</div>' +
            '<div id="' + PANEL_ID + '-disthL" style="position:absolute;top:2px;left:0;width:12px;height:12px;margin-left:-6px;background:var(--accent,#4a9eff);border-radius:6px 0 0 6px;cursor:ew-resize;z-index:10;box-shadow:2px 0 6px rgba(0,0,0,0.6);"></div>' +
            '<div id="' + PANEL_ID + '-disthR" style="position:absolute;top:2px;left:100%;width:12px;height:12px;margin-left:-6px;background:var(--accent,#4a9eff);border-radius:0 6px 6px 0;cursor:ew-resize;z-index:5;box-shadow:-2px 0 6px rgba(0,0,0,0.6);"></div>' +
            '</div>';
        body.appendChild(distRow);

        var distTrackEl = distRow.querySelector('#' + PANEL_ID + '-disttrack');
        var distSelEl   = distRow.querySelector('#' + PANEL_ID + '-distsel');
        var distHLEl    = distRow.querySelector('#' + PANEL_ID + '-disthL');
        var distHREl    = distRow.querySelector('#' + PANEL_ID + '-disthR');

        function distTotal() {
            // ★ 用「当前榜单里积分>0 的人数」，三个榜单人数不同，切榜单后要跟着变
            return distItemCount();
        }
        var distTouched = false;      // 用户手动拖过之后就不再自动重置
        function syncDistUI() {
            var total = distTotal();
            var lbl = distRow.querySelector('#' + PANEL_ID + '-distlbl');
            // ★ 榜单还没到手时不要夹取，否则会被永久压成 1~1（之后再也拖不动）
            if (!total) {
                distHLEl.style.left = '0%';
                distHREl.style.left = '100%';
                distSelEl.style.left = '0%';
                distSelEl.style.width = '100%';
                if (lbl) lbl.textContent = '--';
                return;
            }
            if (!distTouched) {
                distFrom = 1;
                distTo = Math.min(30, total);
            }
            if (distTo > total) distTo = total;
            if (distTo < 1) distTo = 1;
            if (distFrom < 1) distFrom = 1;
            if (distFrom >= distTo) {
                distFrom = 1;
                distTo = Math.min(30, total);
                if (distTo <= distFrom) distTo = Math.min(total, distFrom + 1);
            }
            var pL = total > 1 ? (distFrom - 1) / (total - 1) : 0;
            var pR = total > 1 ? (distTo - 1) / (total - 1) : 1;
            distHLEl.style.left = (pL * 100) + '%';
            distHREl.style.left = (pR * 100) + '%';
            distSelEl.style.left = (pL * 100) + '%';
            distSelEl.style.width = ((pR - pL) * 100) + '%';
            if (lbl) lbl.textContent = '当前显示第' + distFrom + '~' + distTo + '名，' +
                (distTo - distFrom + 1) + '/' + total + '人';
        }
        globalSyncDistUI = syncDistUI;
        globalSetDist = function (a, b) { distTouched = true; distFrom = a; distTo = b; syncDistUI(); };
        function distIndexFromX(clientX) {
            var r = distTrackEl.getBoundingClientRect();
            var pct = r.width > 0 ? (clientX - r.left) / r.width : 0;
            pct = Math.max(0, Math.min(1, pct));
            var total = distTotal();
            if (total <= 1) return 1;
            return Math.round(pct * (total - 1)) + 1;
        }
        function dragDistHandle(isLeft) {
            return function (downEv) {
                downEv.preventDefault();
                downEv.stopPropagation();
                function move(ev) {
                    var total = distTotal();
                    if (!total) return;
                    var idx = distIndexFromX(ev.clientX);
                    distTouched = true;
                    if (isLeft) {
                        distFrom = Math.max(1, Math.min(idx, distTo));
                    } else {
                        distTo = Math.min(total, Math.max(idx, distFrom));
                    }
                    syncDistUI();
                    drawChart(canvas, lastRenderHistory);
                }
                function up() {
                    document.removeEventListener('mousemove', move);
                    document.removeEventListener('mouseup', up);
                }
                document.addEventListener('mousemove', move);
                document.addEventListener('mouseup', up);
            };
        }
        distHLEl.addEventListener('mousedown', dragDistHandle(true));
        distHREl.addEventListener('mousedown', dragDistHandle(false));
        distTrackEl.addEventListener('mousedown', function (ev) {
            // 点轨道：移动最近的手柄
            var total = distTotal();
            if (!total) return;
            var idx = distIndexFromX(ev.clientX);
            distTouched = true;
            if (Math.abs(idx - distFrom) <= Math.abs(idx - distTo)) {
                distFrom = Math.max(1, Math.min(idx, distTo));
            } else {
                distTo = Math.min(total, Math.max(idx, distFrom));
            }
            syncDistUI();
            drawChart(canvas, lastRenderHistory);
        });

        // ★ 选区整块拖动：按住选区内部左右拖动，前后边界一起移动
        var distSelEl2 = distRow.querySelector('#' + PANEL_ID + '-distsel');
        if (distSelEl2) {
            distSelEl2.addEventListener('mousedown', function (ev) {
                var total0 = distTotal();
                if (!total0) return;
                ev.preventDefault();
                ev.stopPropagation();
                var trackRect = distTrackEl.getBoundingClientRect();
                var startX = ev.clientX;
                var from0 = distFrom, to0 = distTo;
                var span = to0 - from0;
                var moved = false;
                function move(ev2) {
                    var dPx = ev2.clientX - startX;
                    if (Math.abs(dPx) > 2) moved = true;
                    if (!moved) return;
                    var dIdx = Math.round(dPx / Math.max(1, trackRect.width) * (total0 - 1));
                    var nf = from0 + dIdx;
                    if (nf < 1) nf = 1;
                    if (nf + span > total0) nf = total0 - span;
                    distFrom = nf;
                    distTo = nf + span;
                    distTouched = true;
                    syncDistUI();
                    drawChart(canvas, lastRenderHistory);
                }
                function up() {
                    document.removeEventListener('mousemove', move);
                    document.removeEventListener('mouseup', up);
                }
                document.addEventListener('mousemove', move);
                document.addEventListener('mouseup', up);
            });
        }

        body.appendChild(foot);

        var trackEl = scrollRow.querySelector('#' + PANEL_ID + '-track');
        var selEl   = scrollRow.querySelector('#' + PANEL_ID + '-sel');
        var hLEl    = scrollRow.querySelector('#' + PANEL_ID + '-hL');
        var hREl    = scrollRow.querySelector('#' + PANEL_ID + '-hR');

        // movedLeft：这次拖动是否动了左把手（'mid' 平移也算动了）

    // ★ 时间选区相关状态都是 IIFE 级变量（viewSpanMs / viewEndT / followLatest / leftMarkT），
    //   所以 applyWindow 也提到 IIFE 级用 var 定义，而不是 buildPanel 里的函数声明——
    //   否则 getPct / updateHandles / bindDrag 这些在 buildPanel 作用域里，调用它就报
    //   "applyWindow is not defined"（上一版只把 refreshDefLeftBtn 提出来，漏了它）。
    // ★ movedLeft：
    //   'L'   = 只动了左把手（改左界，右端不动）
    //   'mid' = 拖动整块选区（时间窗平移，左界跟着走 —— 切榜单回来时用它恢复）
    //   'R'   = 只动右把手
    //   其它（点击空白轨道等）= 按几何关系判断
    var applyWindow = function(pctL, pctR, movedLeft) {
        var h = lastRenderHistory;
        if (!h.length) return;
        var tMin = h[0].t, tMax = h[h.length - 1].t;
        var total = tMax - tMin;
        if (total <= 0) return;

        dcUtcDayView = false;   // dc: 手动拖动时间轴即退出「查看当前UTC日」视图

        var RECENT_SPAN = 3 * 86400e3;
        var RECENT_PCT = 0.4;
        var recentStart = Math.max(tMin, tMax - RECENT_SPAN);
        var LINEAR_PCT = RECENT_PCT;
        var CURVE_PCT = 1 - LINEAR_PCT;

        // pct → time：左段二次，右段线性（最近 3 天）
        function pctToTime(pct) {
            pct = Math.max(0, Math.min(1, pct));
            if (pct >= CURVE_PCT) {
                var subPct = (pct - CURVE_PCT) / LINEAR_PCT;
                return recentStart + subPct * (tMax - recentStart);
            } else {
                var subPct2 = pct / CURVE_PCT;
                return tMin + subPct2 * subPct2 * (recentStart - tMin);
            }
        }

        var minSpan = 3600e3;   // ★ 选区最短 1 小时
        // ★ 「默认左边界」不锁右端：记左界的那个模式/榜单下，右把手照常自由拖动；
        //   一旦右端离开最新数据（开始看历史），左界才变成硬约束。
        //   这样「拖动整段选区」照样能把窗口挪到历史区间，不会因为左界钉着就拖不动。
        // ★ 存档本来就是「当前页签 × 榜单」那一格，不需要再比 mode/scope 了
        var lmStored = (viewMode !== 'bars' && viewMode !== 'pie') ? loadLeftMark(viewMode, scopeMode) : null;

        var t0 = pctToTime(pctL);
        var t1 = pctToTime(pctR);

        // ★ 存档已经贴着最新数据（没有可看的跨度）→ 这一格作废，避免把选区钉死
        if (lmStored != null && lmStored >= tMax - 60e3) {
            clearLeftMark(viewMode, scopeMode);
            delete leftMarkTemp[leftMarkSlotNow()];
            lmStored = null;
        }

        // ★ 区间柱模式：周榜/月榜锁死最早可选范围（周一 / 1 号 08:00）
        if (viewMode === 'bars') {
            barsTouchPending = true;
            var bsDrag = scopeStartT(t1);
            if (bsDrag != null && t0 < bsDrag) {
                t0 = bsDrag;
                if (t1 - t0 < minSpan) t1 = Math.min(tMax, t0 + minSpan);
                if (t1 - t0 < 60e3) return;
            }
        }

        if (t1 - t0 < minSpan) {
            var mid = (t0 + t1) / 2;
            t0 = mid - minSpan / 2;
            t1 = mid + minSpan / 2;
            if (t0 < tMin) { t0 = tMin; t1 = tMin + minSpan; }
            if (t1 > tMax) { t1 = tMax; t0 = tMax - minSpan; }
        }

        if (leftMarkT != null && viewMode !== 'bars' && viewMode !== 'pie') {
            // 记过默认左边界：拖左把手 → 内存里临时更新（不写回存档）；
            // 只拖右把手 / 平移选区 → 左把手钉在记住的时刻，别让左边界跑掉。
            // 右把手拖到记住的时刻之前时，把右端顶到「记住的时刻 + 1 小时」，
            // 免得左把手把整块选区钉死、右把手白拖。
            if (movedLeft) {
                // ★ 必须同时写进 leftMarkTemp：drawChart 每次绘制都会按页签重新取「存档 / 临时」值，
                //   只改 leftMarkT 的话，拖完立刻 render() 就被存档值盖回去（左把手像拖不动）。
                leftMarkT = t0;
                leftMarkTemp[leftMarkSlotNow()] = t0;
            } else if (t1 - minSpan < leftMarkT) {
                t1 = Math.min(tMax, leftMarkT + minSpan);
            }
            t0 = (leftMarkT < tMin) ? tMin : Math.min(leftMarkT, t1 - minSpan);
        }

        viewSpanMs = t1 - t0;
        viewEndT = t1;
        followLatest = (t1 >= tMax - Math.max(1000, total * 0.001));
        if (followLatest) viewEndT = null;
        // ★ 先落状态再刷新按钮：即使刷新按钮出问题，也不会让「拖了没反应」
        refreshDefLeftBtn();
        render(lastRenderHistory);
    };

    // 时间轴鼠标坐标 → 百分比（track 宽度是 offsetWidth）
    function pctFromClientX(clientX) {
        var trackEl = document.getElementById(PANEL_ID + '-track');
        if (!trackEl) return 0;
        var r = trackEl.getBoundingClientRect();
        if (!r.width) return 0;
        return Math.max(0, Math.min(1, (clientX - r.left) / r.width));
    }

    // ★ 「默认左边界」按钮（页脚）放在这里：buildPanel 和 applyWindow 都要用，
    //   放在构建面板之后、使用之前，避免暂时性死区；按钮点击靠 refreshDefLeftBtn 临时挂上。
    // ★ 只声明、不要写 = null：这一行在 buildPanel 里赋值（tools.appendChild 之后）之后才执行，
    //   带初始化会把它重新清成 null，按钮就永远不刷新文字。
    var defLeftBtn;
    var defLeftBtnOnClick;
    var defUtcDayBtn;

    function refreshDefLeftBtn() {
        if (!defLeftBtn) return;
        // ★ 只看「当前组 × 榜单」那一格：同组页签共用一份，按钮文字不显示具体时间
        var stored = (viewMode !== 'bars' && viewMode !== 'pie') ? loadLeftMark(viewMode, scopeMode) : null;
        var tickable = (viewMode !== 'bars' && viewMode !== 'pie');
        var groupName = (leftMarkGroup(viewMode) === LEFT_MARK_GROUP_A)
            ? '增速 · 相对增速 · 活跃画像 · 全站算力' : '分差 · 积分';

        if (stored != null) {
            defLeftBtn.textContent = '记录点已设置';
            defLeftBtn.style.color = 'var(--text,#e8eaee)';
            defLeftBtn.title =
                '时间轴记录点已设（' + groupName + ' 组共用）。\n' +
                '每次打开网页，时间轴的左端都从这个时刻开始，右端跟随最新数据。\n' +
                '用途：网站故障/补分结束后按一下，从此只从恢复点往后看，避免把故障期的假高峰算进来。\n' +
                '再按一次 = 用当前左端覆盖；右键 = 取消。\n' +
                '区间柱、积分分布不受影响。';
        } else if (!tickable) {
            defLeftBtn.textContent = '记录点不可用';
            defLeftBtn.style.color = 'var(--muted-dim,#5c5546)';
            defLeftBtn.title = '区间柱/积分分布模式不使用时间轴记录点。';
        } else {
            defLeftBtn.textContent = '记录点未设置';
            defLeftBtn.style.color = 'var(--text-2,#a6adbb)';
            defLeftBtn.title =
                '单击 = 把当前时间选区的左端记为时间轴记录点（' + groupName + ' 组共用）。\n' +
                '之后每次打开网页都从这个时刻开始显示，右端跟随最新数据。\n' +
                '再按一次覆盖，右键取消。区间柱、积分分布不受影响。';
        }
        if (defUtcDayBtn) {
            var utcable = tickable;
            var dayActive = !!dcUtcDayView && utcable;
            defUtcDayBtn.style.background = dayActive ? 'var(--accent)' : 'transparent';
            defUtcDayBtn.style.color = !utcable ? 'var(--muted-dim)' : (dayActive ? 'var(--accent-ink)' : 'var(--text-2)');
            defUtcDayBtn.style.borderColor = dayActive ? 'var(--accent)' : 'var(--line-strong)';
            defUtcDayBtn.style.boxShadow = dayActive ? '0 0 12px var(--glow)' : 'none';
            defUtcDayBtn.style.fontWeight = dayActive ? '700' : '400';
            defUtcDayBtn.style.opacity = utcable ? '1' : '.55';
            defUtcDayBtn.setAttribute('aria-pressed', dayActive ? 'true' : 'false');
            defUtcDayBtn.title = utcable
                ? '查看当前UTC日：时间轴固定为当前 UTC 日（本地 08:00 至次日 08:00）。\n' +
                  '新一天的数据会覆盖前一天同位置的数据，并在最新数据末尾画一条竖线。\n' +
                  '匿名用户只保留当日的记录，跨天后不再显示前一天的数据。\n' +
                  '拖动时间轴或点记录点会退出这个视图。'
                : '区间柱/积分分布模式不使用时间轴。';
        }
    }

        function getPct() {
            return {
                l: parseFloat(trackEl.dataset.pctL) || 0,
                r: parseFloat(trackEl.dataset.pctR) || 1
            };
        }

        function updateHandles(l, rr) {
            var trackWidth = trackEl.clientWidth;
            var offsetLeft = trackEl.offsetLeft;
            var totalWidth = trackWidth + offsetLeft * 2;

            // 滑块宽 12px，中心点偏移 6px
            var pL = offsetLeft + (l * trackWidth) - 6;
            var pR = offsetLeft + (rr * trackWidth) - 6;

            hLEl.style.left = (pL / totalWidth * 100) + '%';
            hREl.style.left = (pR / totalWidth * 100) + '%';

            selEl.style.left = (l * 100) + '%';
            selEl.style.width = ((rr - l) * 100) + '%';
        }

        // ★ 核心拖拽逻辑：基于鼠标物理像素移动
        function bindDrag(el, kind) {
            if (!el) return;
            el.addEventListener('mousedown', function (e) {
                e.preventDefault();
                e.stopPropagation();

                var trackRect = trackEl.getBoundingClientRect();
                var startX = e.clientX;
                var start = getPct();
                var startL = start.l, startR = start.r;

                function onMove(ev) {
                    // 鼠标移动距离直接除以轨道像素宽度，实现 1:1 跟手
                    var dx = (ev.clientX - startX) / trackRect.width;
                    var l = startL, rr = startR;

                    if (kind === 'L') {
                        l = Math.max(0, Math.min(startR - 0.001, startL + dx));
                    } else if (kind === 'R') {
                        rr = Math.min(1, Math.max(startL + 0.001, startR + dx));
                    } else {
                        var w = startR - startL;
                        l = startL + dx;
                        if (l < 0) l = 0;
                        if (l + w > 1) l = 1 - w;
                        rr = l + w;
                    }

                    trackEl.dataset.pctL = l;
                    trackEl.dataset.pctR = rr;
                    updateHandles(l, rr);
                    applyWindow(l, rr, kind === 'L' || kind === 'mid');
                }
                function onUp() {
                    window.removeEventListener('mousemove', onMove);
                    window.removeEventListener('mouseup', onUp);
                }
                window.addEventListener('mousemove', onMove);
                window.addEventListener('mouseup', onUp);
            });
        }

        bindDrag(selEl, 'mid');
        bindDrag(hLEl, 'L');
        bindDrag(hREl, 'R');

        // ★ 点击空白轨道：让离得最近的滑块跟过来，并直接进入拖拽
        trackEl.addEventListener('mousedown', function (e) {
            // 如果点的是滑块或选区，说明正在触发它们自身的 bindDrag，直接放行
            if (e.target !== trackEl) return;
            e.preventDefault(); e.stopPropagation();

            var trackRect = trackEl.getBoundingClientRect();
            var clickX = e.clientX - trackRect.left;
            var clickPct = clickX / trackRect.width;

            var start = getPct();
            var distL = Math.abs(clickPct - start.l);
            var distR = Math.abs(clickPct - start.r);

            var l = start.l, rr = start.r;
            var dragTarget = null;
            var dragKind = null;

            // 修改离鼠标近的那个滑块的 pct 数据
            if (distL < distR) {
                l = Math.max(0, Math.min(start.r - 0.001, clickPct));
                dragTarget = hLEl;
                dragKind = 'L';
            } else {
                rr = Math.min(1, Math.max(start.l + 0.001, clickPct));
                dragTarget = hREl;
                dragKind = 'R';
            }

            trackEl.dataset.pctL = l;
            trackEl.dataset.pctR = rr;
            updateHandles(l, rr);
            applyWindow(l, rr, dragKind === 'L');

            // ★ 关键：手动触发刚被移动滑块的 mousedown，实现“点哪儿滑块跟过来并直接拖拽”的效果
            // 我们需要伪造一个位于该滑块中心点的 mousedown 事件
            setTimeout(function() {
                var newRect = dragTarget.getBoundingClientRect();
                var fakeX = newRect.left + newRect.width / 2;
                var fakeY = newRect.top + newRect.height / 2;
                var mousedownEvent = new MouseEvent('mousedown', {
                    clientX: fakeX,
                    clientY: fakeY,
                    bubbles: true,
                    cancelable: true
                });
                // 同时记录下鼠标真实的按下位置
                mousedownEvent._realClientX = e.clientX;
                dragTarget.dispatchEvent(mousedownEvent);
            }, 0);
        });
        document.documentElement.appendChild(panel);
// dc: 面板挂载后水平居中（改宽度时两边一起动，见 grip 的缩放补丁）
        (function () {
            var dcW0 = panel.offsetWidth || parseFloat(panel.style.width) || 560;
            var dcL0 = Math.round((window.innerWidth - dcW0) / 2);
            panel.style.left = Math.max(0, Math.min(dcL0, Math.max(0, window.innerWidth - dcW0))) + 'px';
        })();

    // ★ dc: 触屏 → 鼠标事件桥接
    //   脚本里所有拖拽（时间轴选区、分布图选段、面板移动、右下角改大小）都只监听
    //   mousedown / mousemove / mouseup，手机上完全没反应。这里把单指触摸翻译成同样的
    //   鼠标事件序列，原有的拖拽逻辑一行不改就能跑。
    (function () {
        var hasTouch = ('ontouchstart' in window) || (navigator.maxTouchPoints || 0) > 0;
        if (!hasTouch) return;
        // 这些元素上按住是要「拖」的，不能让它同时滚动页面
        var DRAG_SEL = '[id$="-track"],[id$="-sel"],[id$="-hL"],[id$="-hR"],' +
            '[id$="-disttrack"],[id$="-distsel"],[id$="-disthL"],[id$="-disthR"],' +
            '[id$="-grip"]';
        var touching = false, dragMode = false, lastTouch = null;

        function fire(type, t, target) {
            var ev = new MouseEvent(type, {
                bubbles: true, cancelable: true, view: window,
                clientX: t.clientX, clientY: t.clientY,
                screenX: t.screenX, screenY: t.screenY,
                button: 0, buttons: (type === 'mouseup') ? 0 : 1
            });
            (target || t.target).dispatchEvent(ev);
        }

        panel.addEventListener('touchstart', function (e) {
            if (e.touches.length !== 1) return;
            var t = e.touches[0];
            var el = e.target;
            if (!el || el.nodeType !== 1) return;
            // 原生 range 滑块、输入框交给浏览器自己处理
            if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') return;
            // 顶栏里模式/榜单那两条横滑区：交给浏览器做左右滚动，别翻译成「拖面板」
            if (el.closest && el.closest('.module-tabs')) return;
            touching = true;
            dragMode = (el.id === PANEL_ID + '-bar') || !!(el.closest && el.closest(DRAG_SEL));
            fire('mousedown', t, el);
        }, { passive: true });

        document.addEventListener('touchmove', function (e) {
            if (!touching || e.touches.length !== 1) return;
            var t = e.touches[0];
            lastTouch = t;
            if (dragMode) e.preventDefault();   // 拖控件时别让页面跟着滚
            fire('mousemove', t, window);
        }, { passive: false });

        function endTouch(e) {
            if (!touching) return;
            touching = false;
            dragMode = false;
            var t = (e.changedTouches && e.changedTouches[0]) || lastTouch;
            lastTouch = null;
            if (t) fire('mouseup', t, window);
        }
        document.addEventListener('touchend', endTouch, { passive: true });
        document.addEventListener('touchcancel', endTouch, { passive: true });
    })();
        var grip = document.createElement('div');
        grip.id = PANEL_ID + '-grip';
        grip.style.cssText =
            'position:absolute;right:2px;bottom:2px;width:16px;height:16px;cursor:nwse-resize;' +
            'background:linear-gradient(135deg,transparent 50%,var(--accent,#4a9eff) 50%,var(--accent,#4a9eff) 60%,transparent 60%,transparent 70%,var(--accent,#4a9eff) 70%,var(--accent,#4a9eff) 80%,transparent 80%);' +
            'opacity:.7';
        panel.appendChild(grip);

        // ★ 图像平滑：拖到任意档位都按档位和当前选区重新统一四项设置
        readInp.addEventListener('input', function () {
            var v = parseFloat(this.value);
            if (!isFinite(v)) v = 0;
            dcReadLevel = Math.max(0, Math.min(DC_READ_MAX, Math.round(v)));
            dcReadAuto = true;
            render(lastRenderHistory);
            dcReadSave();
        });

        // 以下逐项控制只在菜单的「图像平滑自定义调节」弹层里露出；任一项改动都会标为「已改单项」。
        var ratePxInp = document.querySelector('#' + PANEL_ID + '-slider-rate-px-input');
        var ratePxVal = document.querySelector('#' + PANEL_ID + '-slider-rate-px-val');
        ratePxInp.addEventListener('input', function () {
            var value = parseInt(this.value, 10) / 100;
            dcReadAuto = false;
            CONFIG.RATE_SMOOTH_TOLERANCE_PX = value;
            RATE_SMOOTH_TOLERANCE_PX = value;
            if (value > 0) dcReadCurve = true;
            dcReadSave();
            render(lastRenderHistory);
        });

        var ratioPxInp = document.querySelector('#' + PANEL_ID + '-slider-ratio-px-input');
        var ratioPxVal = document.querySelector('#' + PANEL_ID + '-slider-ratio-px-val');
        ratioPxInp.addEventListener('input', function () {
            var value = parseInt(this.value, 10) / 100;
            dcReadAuto = false;
            CONFIG.RATIO_SMOOTH_TOLERANCE_PX = value;
            RATIO_SMOOTH_TOLERANCE_PX = value;
            if (value > 0) dcReadCurve = true;
            dcReadSave();
            render(lastRenderHistory);
        });

        var globalPxInp = document.querySelector('#' + PANEL_ID + '-slider-global-px-input');
        var globalPxVal = document.querySelector('#' + PANEL_ID + '-slider-global-px-val');
        globalPxInp.addEventListener('input', function () {
            var value = parseInt(this.value, 10) / 100;
            dcReadAuto = false;
            CONFIG.GLOBAL_SMOOTH_TOLERANCE_PX = value;
            GLOBAL_SMOOTH_TOLERANCE_PX = value;
            if (value > 0) dcReadCurve = true;
            dcReadSave();
            render(lastRenderHistory);
        });

        var diffPxInp = document.querySelector('#' + PANEL_ID + '-slider-diff-px-input');
        var diffPxVal = document.querySelector('#' + PANEL_ID + '-slider-diff-px-val');
        diffPxInp.addEventListener('input', function () {
            var value = parseInt(this.value, 10) / 100;
            dcReadAuto = false;
            CONFIG.DIFF_SMOOTH_TOLERANCE_PX = value;
            DIFF_SMOOTH_TOLERANCE_PX = value;
            if (value > 0) dcReadCurve = true;
            dcReadSave();
            render(lastRenderHistory);
        });

        rateWinInp.addEventListener('input', function () {
            dcReadAuto = false;
            rateSmoothWindowH = parseFloat(this.value);
            if (!isFinite(rateSmoothWindowH)) rateSmoothWindowH = 0;
            if (rateSmoothWindowH > 0) dcReadCurve = true;
            dcReadSave();
            render(lastRenderHistory);
        });

        // 绘图采样间隔是独立的前端抽稀，不参与总滑块的四项联动。
        var computeStepInp = document.querySelector('#' + PANEL_ID + '-slider-compute-step-input');
        var computeStepVal = document.querySelector('#' + PANEL_ID + '-slider-compute-step-val');
        computeStepInp.addEventListener('input', function () {
            var v = parseInt(this.value, 10);
            if (!isFinite(v)) v = 10;
            v = Math.max(10, Math.min(DC_COMPUTE_STEP_MAX, Math.round(v / 10) * 10));
            dcComputeStepMin = v;
            computeStepVal.textContent = v + 'm';
            dcSaveComputeStep();
            render(lastRenderHistory);
        });

        // 总控联动后把派生值回写到滑块 / 文字，逐项视图永远显示当前真正生效的值。
        function syncReadabilityUi() {
            readInp.value = String(dcReadLevel);
            readVal.textContent = String(Math.round(dcReadLevel));
            readState.hidden = dcReadAuto;
            // 面板样式给 b 设了 !important 的正文色，这里用行内 important 才能真正让自改状态变色。
            readVal.style.setProperty('color', dcReadAuto ? '#e8eaee' : '#4a9eff', 'important');
            ratePxInp.value = String(pctInit(RATE_SMOOTH_TOLERANCE_PX));
            ratePxVal.textContent = String(pctInit(RATE_SMOOTH_TOLERANCE_PX));
            ratioPxInp.value = String(pctInit(RATIO_SMOOTH_TOLERANCE_PX));
            ratioPxVal.textContent = String(pctInit(RATIO_SMOOTH_TOLERANCE_PX));
            globalPxInp.value = String(pctInit(GLOBAL_SMOOTH_TOLERANCE_PX));
            globalPxVal.textContent = String(pctInit(GLOBAL_SMOOTH_TOLERANCE_PX));
            diffPxInp.value = String(pctInit(DIFF_SMOOTH_TOLERANCE_PX));
            diffPxVal.textContent = String(pctInit(DIFF_SMOOTH_TOLERANCE_PX));
            rateWinInp.value = String(rateSmoothWindowH);
            rateWinVal.textContent = rateSmoothWindowH > 0 ? (Math.round(rateSmoothWindowH * 10) / 10) + 'h' : '关闭';
            rateRuleBtn.textContent = '规则：' + dcReadRuleLabel();
            lineModeBtn.textContent = '线条：' + (dcReadCurve ? '曲线' : '折线');
        }
        dcReadUiSync = syncReadabilityUi;

        // 根据模式控制总滑块显隐；单项与绘图采样间隔始终留在图像平滑自定义调节弹层里。
        function updateSliderVisibility() {
            var hasReadability = (viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'global' || viewMode === 'diff');
            // 底栏只按当前视图决定总滑块是否适用；逐项控件始终留在菜单弹层里，不随视图搬进搬出。
            readGroup.style.display = hasReadability ? 'inline-flex' : 'none';
        }

        // 初始化显隐
        updateSliderVisibility();

        document.documentElement.appendChild(panel);

        if (!document.getElementById('wfsim-hb-style')) {
            var st = document.createElement('style');
            st.id = 'wfsim-hb-style';
            st.textContent =
                '.wfsim-hb{background:transparent;border:1px solid var(--line);color:var(--text-2);' +
                'border-radius:8px;padding:2px 8px;font:inherit;font-size:12px;cursor:pointer}' +
                '.wfsim-hb:hover{background:var(--panel3);color:var(--text)}' +
                '.wfsim-tab,.seg{background:var(--panel2);border:1px solid var(--line);color:var(--text-2);' +
                'border-radius:999px;padding:3px 11px;font:inherit;font-size:12px;line-height:1.5;cursor:pointer}' +
                '.wfsim-tab:hover,.seg:hover{background:var(--panel3);color:var(--text)}' +
                '.wfsim-tab.on,.seg.on{background:var(--accent);color:var(--accent-ink);border-color:var(--accent);font-weight:600}';
            document.head.appendChild(st);
        }

        (function () {
            var dragging = false, sx = 0, sy = 0, ox = 0, oy = 0;
            bar.addEventListener('mousedown', function (e) {
                if (e.target.tagName === 'BUTTON') return;
                dragging = true;
                var r = panel.getBoundingClientRect();
                panel.style.left = r.left + 'px';
                panel.style.top = r.top + 'px';
                sx = e.clientX; sy = e.clientY;
                ox = r.left; oy = r.top;
                e.preventDefault();
            });
            window.addEventListener('mousemove', function (e) {
                if (!dragging) return;
                var nx = Math.max(0, Math.min(window.innerWidth - 60, ox + (e.clientX - sx)));
                var ny = Math.max(0, Math.min(window.innerHeight - 30, oy + (e.clientY - sy)));
                panel.style.left = nx + 'px';
                panel.style.top = ny + 'px';
            });
            window.addEventListener('mouseup', function () {
                if (!dragging) return;
                dragging = false;
                var r = panel.getBoundingClientRect();
                var ui2 = loadUI() || {};
                ui2.left = r.left; ui2.top = r.top;
                ui2.w = panel.offsetWidth; ui2.h = panel.offsetHeight;
                saveUI(ui2);
            });
        })();

        (function () {
            var resizing = false, sx = 0, sy = 0, ow = 0, oh = 0, dcOx = 0;
            grip.addEventListener('mousedown', function (e) {
                resizing = true;
                sx = e.clientX; sy = e.clientY;
                ow = panel.offsetWidth; oh = panel.offsetHeight;
                dcOx = panel.getBoundingClientRect().left;
                e.preventDefault(); e.stopPropagation();
            });
            window.addEventListener('mousemove', function (e) {
                if (!resizing) return;
var dcW3 = Math.max(380, ow + (e.clientX - sx));
                // dc: 改宽度时两边一起动（左边界跟着让一半，保持居中）
                panel.style.width = dcW3 + 'px';
                panel.style.left = Math.max(0, Math.min(
                    Math.round(dcOx - (dcW3 - ow) / 2),
                    Math.max(0, window.innerWidth - dcW3)
                )) + 'px';
                panel.style.height = Math.max(240, oh + (e.clientY - sy)) + 'px';
            });
            window.addEventListener('mouseup', function () {
                if (!resizing) return;
                resizing = false;
                var r = panel.getBoundingClientRect();
                var ui2 = loadUI() || {};
                ui2.left = r.left; ui2.top = r.top;
                ui2.w = panel.offsetWidth; ui2.h = panel.offsetHeight;
                saveUI(ui2);
            });
        })();

        var wrapEl = document.getElementById(PANEL_ID + '-wrap');
        if (window.ResizeObserver) {
            var roW = 0, roH = 0;
            var ro = new ResizeObserver(function (entries) {
                var cv = document.getElementById(PANEL_ID + '-canvas');
                if (!cv || panel.style.display === 'none') return;

                // ★ 宽高都要监听：只监听宽度时，纯纵向拉伸面板不会重绘，
                //   画布位图还是旧高度，图像就会被纵向拉伸/压缩（调整宽度后才"恢复正常"）
                var w = entries[0].contentRect.width;
                var h = entries[0].contentRect.height;
                if (Math.abs(w - roW) < 1 && Math.abs(h - roH) < 1) return;
                roW = w; roH = h;

                requestAnimationFrame(function () {
                    if (cv) drawChart(cv, lastRenderHistory);
                    updateLegendUI();
                });
            });
            ro.observe(wrapEl);
        }

        document.getElementById(PANEL_ID + '-x').addEventListener('click', function () {
            panel.style.display = 'none';
            var ui2 = loadUI() || {};
            ui2.closed = true;
            saveUI(ui2);
            showReopen();
        });

        // 模式切换
        var viewBtns = bar.querySelectorAll('[data-view]');
        Array.prototype.forEach.call(viewBtns, function (btn) {
            btn.addEventListener('click', function () {
                viewMode = btn.getAttribute('data-view');
                dcSaveTabs();
                Array.prototype.forEach.call(viewBtns, function (b) { b.classList.toggle('on', b === btn); });

                // 积分/增速/相对增速/饼图 都显示左侧范围滑块；分差显示 pickrow
                closeDiffMenus();
                document.getElementById(PANEL_ID + '-range').style.display =
                    (viewMode === 'diff' || viewMode === 'pie' || viewMode === 'global') ? 'none' : 'flex';

                document.getElementById(PANEL_ID + '-pickrow').style.display =
                    (viewMode === 'diff') ? 'flex' : 'none';

                // ★ 倒三角：积分、增速、相对增速显示；分差改用两个下拉框
                document.getElementById(PANEL_ID + '-tribox').style.display =
                    (viewMode === 'pts' || viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'activity') ? 'block' : 'none';

                // ★ 榜单切换：只有积分、分差、积分分布才显示
                document.getElementById(PANEL_ID + '-scopebox').style.display =
                    (viewMode === 'pts' || viewMode === 'diff' || viewMode === 'pie' || viewMode === 'bars' || viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'activity') ? 'inline-flex' : 'none';

                updateSliderVisibility();
                syncTriHighlight();   // dc: 切模式后按钮组要立刻反映当前选区
                // ★ 积分分布：隐藏时间滑块，改显示用户选区滑块
                var scrollRowEl = document.getElementById(PANEL_ID + '-scrollrow');
                if (scrollRowEl) {
                    scrollRowEl.style.display = (viewMode === 'pie') ? 'none' : '';
                }
                var distRowEl2 = document.getElementById(PANEL_ID + '-distrow');
                if (distRowEl2) {
                    distRowEl2.style.display = (viewMode === 'pie') ? '' : 'none';
                }
                var distCtrlEl2 = document.getElementById(PANEL_ID + '-distctrl');
                if (distCtrlEl2) {
                    distCtrlEl2.style.display = (viewMode === 'pie') ? 'flex' : 'none';
                }
                if (typeof syncPtsBarUI === 'function') syncPtsBarUI();
                // ★ 切页签要刷新时间轴记录点按钮：同组页签共用一份，跨组各自独立，
                //   文字/颜色得跟着当前组变（refreshDefLeftBtn 只读当前组）。
                //   按钮文字/颜色得跟着当前格变（refreshDefLeftBtn 只读当前格）。
                refreshDefLeftBtn();
                render(lastRenderHistory);
            });
        });

        // 范围滑块（积分/增速/相对增速）
        var fromEl = document.getElementById(PANEL_ID + '-from');
        var toEl = document.getElementById(PANEL_ID + '-to');
        var fromV = document.getElementById(PANEL_ID + '-fromv');
        var toV = document.getElementById(PANEL_ID + '-tov');

        function syncRange() {
            if (showFrom > showTo) {
                var tmp = showFrom; showFrom = showTo; showTo = tmp;
            }
            fromEl.value = showFrom;
            toEl.value = showTo;
            fromV.textContent = showFrom;
            toV.textContent = showTo;
            syncTriHighlight();
        }
        fromEl.addEventListener('input', function () {
            var v = parseInt(this.value, 10);
            if (isNaN(v)) return;
            showFrom = v;
            if (showFrom > showTo) showTo = showFrom;
            syncRange();
            var triBtns = document.querySelectorAll('#' + PANEL_ID + '-tribox button');
            Array.prototype.forEach.call(triBtns, function (x) { x.classList.remove('on'); });
            render(lastRenderHistory);
        });
        toEl.addEventListener('input', function () {
            var v = parseInt(this.value, 10);
            if (isNaN(v)) return;
            showTo = v;
            if (showTo < showFrom) showFrom = showTo;
            syncRange();
            var triBtns = document.querySelectorAll('#' + PANEL_ID + '-tribox button');
            Array.prototype.forEach.call(triBtns, function (x) { x.classList.remove('on'); });
            render(lastRenderHistory);
        });

        // 分差名次（两个下拉框）
        function syncDiffRange() {
            if (diffFrom > diffTo) {
                var tmp = diffFrom; diffFrom = diffTo; diffTo = tmp;
            }
            syncDiffPickers();
        }

        var scrollRowEl = document.getElementById(PANEL_ID + '-scrollrow');
        if (scrollRowEl) {
            scrollRowEl.style.display = (viewMode === 'pie') ? 'none' : '';
        }

        // 倒三角
        var triBtns = triBox.querySelectorAll('button');
        Array.prototype.forEach.call(triBtns, function (b) {
            b.addEventListener('click', function () {
                var a = parseInt(this.getAttribute('data-pick-a'), 10);
                var bb = parseInt(this.getAttribute('data-pick-b'), 10);
                showFrom = a;
                showTo = bb;
                syncRange();
                render(lastRenderHistory);
            });
        });

        // 榜单切换
        var scopeBoxEl = document.getElementById(PANEL_ID + '-scopebox');
        var scopeBtns = scopeBoxEl.querySelectorAll('button');
        Array.prototype.forEach.call(scopeBtns, function (b) {
            b.addEventListener('click', function () {
                scopeMode = this.getAttribute('data-scope');
                dcSaveTabs();
                Array.prototype.forEach.call(scopeBtns, function (x) { x.classList.remove('on'); });
                this.classList.add('on');
                // ★ 三个榜单人数不同：切换后重置选区并重新计算人数
                distTouched = false;
            // ★ 换榜单 = 换时间轴记录点存档格，按钮要立刻反映新格的状态
                // ★ 换榜单 = 换「左界」存档格，按钮要立刻反映新格的状态
                refreshDefLeftBtn();
                syncTriHighlight();   // dc: 换榜单后按钮组同步
                render(lastRenderHistory);
            });
        });

        // ★ 初始化模式显隐
        Array.prototype.forEach.call(viewBtns, function (b) {
            b.classList.toggle('on', b.getAttribute('data-view') === viewMode);
        });
        // ★ dc: 榜单按钮原来只在「点击」时才点亮，HTML 里写死总榜亮 —— 面板重建（关掉再打开）
        //   或油猴脚本环境里就会变成「数据是周榜、亮着总榜」。这里按当前 scopeMode 点一次。
        Array.prototype.forEach.call(scopeBtns, function (b) {
            b.classList.toggle('on', b.getAttribute('data-scope') === scopeMode);
        });
        document.getElementById(PANEL_ID + '-range').style.display =
            (viewMode === 'diff' || viewMode === 'pie' || viewMode === 'global') ? 'none' : 'flex';
        document.getElementById(PANEL_ID + '-pickrow').style.display =
            (viewMode === 'diff') ? 'flex' : 'none';
        document.getElementById(PANEL_ID + '-tribox').style.display =
            (viewMode === 'pts' || viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'activity') ? 'block' : 'none';
        document.getElementById(PANEL_ID + '-scopebox').style.display =
            (viewMode === 'pts' || viewMode === 'diff' || viewMode === 'pie' || viewMode === 'bars' || viewMode === 'rate' || viewMode === 'ratio' || viewMode === 'activity') ? 'inline-flex' : 'none';
        var distRowInit = document.getElementById(PANEL_ID + '-distrow');
        if (distRowInit) {
            distRowInit.style.display = (viewMode === 'pie') ? '' : 'none';
        }
        var distCtrlInit = document.getElementById(PANEL_ID + '-distctrl');
        if (distCtrlInit) {
            distCtrlInit.style.display = (viewMode === 'pie') ? 'flex' : 'none';
        }

        syncRange();
        syncDiffRange();
        syncTriHighlight();
        syncDistUI();
        syncPtsBarUI();
        return panel;
    }

    function showReopen() {
        if (document.getElementById(PANEL_ID + '-reopen')) return;
        var b = document.createElement('button');
        b.id = PANEL_ID + '-reopen';
        b.textContent = '📈 积分变化图';
        b.style.cssText =
            'position:fixed;right:14px;bottom:14px;z-index:99999;' +
            'background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:8px;' +
            'padding:6px 12px;font:12px system-ui,sans-serif;cursor:pointer;box-shadow:0 3px 10px rgba(0,0,0,.4)';
        b.addEventListener('click', function () {
            var p = document.getElementById(PANEL_ID);
            if (p) p.style.display = '';
            b.remove();
            var ui = loadUI() || {};
            ui.closed = false;
            saveUI(ui);
            render(lastRenderHistory);
        });
        document.documentElement.appendChild(b);
    }

    function syncScrollUI() {
        // ★ 积分分布也用时间选区（区间柱依赖它），不再提前返回
        var lblSpan = document.getElementById(PANEL_ID + '-scrollLblSpan');
        var hLEl = document.getElementById(PANEL_ID + '-hL');
        var hREl = document.getElementById(PANEL_ID + '-hR');
        var selEl = document.getElementById(PANEL_ID + '-sel');
        if (!hLEl || !hREl || !selEl) return;

        var h = lastRenderHistory;
        if (!h || !h.length) {
            return;
        }
        var tMin = h[0].t, tMax = h[h.length - 1].t;
        var total = tMax - tMin;

        var RECENT_SPAN = 3 * 86400e3;
        var RECENT_PCT = 0.4;
        var recentStart = Math.max(tMin, tMax - RECENT_SPAN);
        var LINEAR_PCT = RECENT_PCT;
        var CURVE_PCT = 1 - LINEAR_PCT;

        // time → pct：pctToTime 的逆函数
        function timeToPct(t) {
            if (total <= 0) return 0;
            if (t >= recentStart) {
                var recentSpan = tMax - recentStart;
                var subPct = recentSpan > 0 ? (t - recentStart) / recentSpan : 0;
                return CURVE_PCT + subPct * LINEAR_PCT;
            } else {
                var olderSpan = recentStart - tMin;
                if (olderSpan <= 0) return 0;
                var subPct = Math.sqrt(Math.max(0, (t - tMin) / olderSpan));  // 开方 = 二次的逆
                return subPct * CURVE_PCT;
            }
        }

        var vT0 = curViewT0 != null ? curViewT0 : tMin;
        var vT1 = curViewT1 != null ? curViewT1 : tMax;

        var pctL = timeToPct(vT0);
        var pctR = timeToPct(vT1);
        pctL = Math.max(0, Math.min(1, pctL));
        pctR = Math.max(0, Math.min(1, pctR));

        var trackEl = document.getElementById(PANEL_ID + '-track');
        if (!trackEl) return;

        // ★ 修正滑块的位置对齐（容器宽度 + margin 偏移）
        var trackWidth = trackEl.clientWidth;
        var offsetLeft = trackEl.offsetLeft;
        var totalWidth = trackWidth + offsetLeft * 2;

        var pL = offsetLeft + (pctL * trackWidth) - 6;
        var pR = offsetLeft + (pctR * trackWidth) - 6;

        hLEl.style.left = (pL / totalWidth * 100) + '%';
        hREl.style.left = (pR / totalWidth * 100) + '%';
        selEl.style.left = (pctL * 100) + '%';
        selEl.style.width = ((pctR - pctL) * 100) + '%';

        // ★ 当前选中时间长度，格式化为「X 天 Y 小时」
        if (lblSpan) {
            var totalHours = Math.round((vT1 - vT0) / 3600000);
            var days = Math.floor(totalHours / 24);
            var hours = totalHours % 24;

            var spanText = '';
            if (days > 0) spanText += days + ' 天 ';
            if (hours > 0 || days === 0) spanText += hours + ' 小时';

            lblSpan.textContent = spanText.trim();
        }

        if (trackEl) {
            trackEl.dataset.pctL = pctL;
            trackEl.dataset.pctR = pctR;
        }
    }

    // ---------- 渲染 ----------
    function render(history) {
        lastRenderHistory = history || [];
        // dc: 网页版不自己采样，lastNames 永远是空的 —— 用服务端下发的 id→名字回填，
        //     否则相对增速 / 区间柱 / 活跃画像 的图例和统计带里只有 #id，没有用户名。
        (function () {
            var dcN = loadIdNames();
            var dcAny = false;
            for (var dcQ in dcN) { dcAny = true; break; }
            if (!dcAny) return;
            var dcE = (history && history.length) ? history[history.length - 1] : null;
            if (!dcE || !dcE.i) return;
            lastNames = dcE.i.map(function (id) {
                var v = (id == null) ? null : (dcN[id] || dcN[String(id)]);
                return dcShowName(v || '');
            });
        })();
        var panel = document.getElementById(PANEL_ID) || buildPanel();
        var head = document.getElementById(PANEL_ID + '-head');
        var diffLine = document.getElementById(PANEL_ID + '-diff');
        var legend = document.getElementById(PANEL_ID + '-legend');
        var canvas = document.getElementById(PANEL_ID + '-canvas');
        var cnt = document.getElementById(PANEL_ID + '-count');
        if (!head || !canvas) return;
        if (globalSyncDiffPickers) globalSyncDiffPickers();
        if (!history.length) {
            head.textContent = '还没有记录';
            diffLine.textContent = '';
            legend.textContent = '';
            drawChart(canvas, []);
            cnt.textContent = '0 次快照';
            return;
        }

        var last = history[history.length - 1].p;
        if (!last || !last.length) {
            head.textContent = '快照为空';
            return;
        }

        head.textContent = '';   // dc: 有数据了，清掉首屏空渲染留下的提示
        drawChart(canvas, history);
        updateLegendUI();
        syncScrollUI();
        updateRemarkUI();
        renderStatsPanel();
        updateTopNames();
        if (globalSyncDistUI) globalSyncDistUI();
        var dcEngineState = engineStatusText();
        cnt.textContent = history.length + '次快照' + (dcEngineState ? ' · ' + dcEngineState : '');
    }

    // ★ 面板第一行：当前榜单前 6 名（只显示名字，不显示积分）—— 只在分差模式显示
    function updateTopNames() {
        var el = document.getElementById(PANEL_ID + '-topnames');
        if (!el) return;
        if (viewMode !== 'diff') { el.style.display = 'none'; return; }
        var h = lastRenderHistory || [];
        var lastE = h.length ? h[h.length - 1] : null;
        if (!lastE || !lastE.i) { el.style.display = 'none'; return; }

        function esc(t) {
            return String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
        }
        var scopeName = scopeMode === 'week' ? '周榜' : scopeMode === 'month' ? '月榜' : '总榜';
        var parts = [];
        var topRows = [];
        var rankArr = scopeRankArray(lastE);
        if (Array.isArray(rankArr) && rankArr.length === lastE.i.length) {
            // 实际名次含匿名位置：只列具名贡献者，名次照原样显示，中断处留空。
            for (var ti = 0; ti < lastE.i.length; ti++) {
                if (lastE.i[ti] == null || rankArr[ti] == null) continue;
                topRows.push({ id: lastE.i[ti], rank: rankArr[ti], name: lastNames[ti] || '' });
            }
            topRows.sort(function (x, y) { return x.rank - y.rank; });
            topRows = topRows.slice(0, 5);
        } else {
            for (var r = 1; r <= 5; r++) {
                var hit0 = scopeRankedEntry(lastE, r);
                if (!hit0) break;
                topRows.push({ id: hit0.id, rank: r, name: hit0.name || '' });
            }
        }
        for (var ti2 = 0; ti2 < topRows.length; ti2++) {
            var topRow = topRows[ti2];
            var name = dcNameForId(topRow.id, topRow.name || '');
            var rmk = (topRow.id != null) ? loadRemarks()[topRow.id] : null;
            var shown = (rmk && rmk.text)
                ? '<i style="font-style:italic;color:var(--gold,#e8c37a);">' + esc(rmk.text) + '</i>'
                : esc(name);
            parts.push('<span style="color:var(--muted-dim,#6f6653);">' + topRow.rank + '.</span>' + shown);
        }
        if (!parts.length) { el.style.display = 'none'; return; }
        el.innerHTML = '<span style="color:var(--accent,#4a9eff);font-weight:600;">' + scopeName + '</span>　' + parts.join('&nbsp;&nbsp;');
        el.style.display = '';
    }

    // ---------- 匿名备注：独立浮动窗口 ----------
    var remarkPanelEl = null;

    function ensureRemarkStyle() {
        if (document.getElementById(PANEL_ID + '-rstyle')) return;
        var st = document.createElement('style');
        st.id = PANEL_ID + '-rstyle';
        st.textContent =
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll{' +
            'overflow-y:auto;overflow-x:hidden;' +
            'scrollbar-width:thin;scrollbar-color:var(--line-strong,#2c323d) var(--panel-head,#1a1e26);}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll::-webkit-scrollbar{width:9px;height:0;}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll::-webkit-scrollbar-track{' +
            'background:var(--panel-head,#1a1e26);border-radius:5px;}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll::-webkit-scrollbar-thumb{' +
            'background:var(--line-strong,#2c323d);border-radius:5px;border:1px solid var(--panel-head,#1a1e26);}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll::-webkit-scrollbar-thumb:hover{' +
            'background:var(--accent,#4a9eff);}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rscroll::-webkit-scrollbar-corner{background:transparent;}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rinput{min-width:0;width:100%;' +
            'background:var(--panel2,#1e222b);border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);border-radius:4px;' +
            'padding:2px 6px;font:italic 11px system-ui,sans-serif;outline:none;box-sizing:border-box;}' +
            '#' + PANEL_ID + '-remarkpanel .wfsim-rinput:focus{border-color:var(--accent,#4a9eff);}' +
            // ★ 加速豁免窗口复用同一套滚动条样式
            '#' + PANEL_ID + '-exemptpanel .wfsim-rscroll{' +
            'overflow-y:auto;overflow-x:hidden;' +
            'scrollbar-width:thin;scrollbar-color:var(--line-strong,#2c323d) var(--panel-head,#1a1e26);}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-rscroll::-webkit-scrollbar{width:9px;height:0;}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-rscroll::-webkit-scrollbar-track{' +
            'background:var(--panel-head,#1a1e26);border-radius:5px;}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-rscroll::-webkit-scrollbar-thumb{' +
            'background:var(--line-strong,#2c323d);border-radius:5px;border:1px solid var(--panel-head,#1a1e26);}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-rscroll::-webkit-scrollbar-thumb:hover{' +
            'background:var(--accent,#4a9eff);}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-xinput{' +
            'background:var(--panel2,#1e222b);border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);border-radius:4px;' +
            'padding:2px 6px;font:11px system-ui,sans-serif;outline:none;box-sizing:border-box;min-width:0;}' +
            '#' + PANEL_ID + '-exemptpanel .wfsim-xinput:focus{border-color:var(--accent,#4a9eff);}';
        (document.head || document.documentElement).appendChild(st);
    }

    function buildRemarkPanel() {
        if (remarkPanelEl) return remarkPanelEl;
        ensureRemarkStyle();

        var p = document.createElement('div');
        p.id = PANEL_ID + '-remarkpanel';
        var ui = loadUI() || {};
        p.style.cssText =
            'position:fixed;z-index:100001;display:none;flex-direction:column;' +
            'width:' + (ui.rw || 360) + 'px;height:' + (ui.rh || 380) + 'px;' +
            'left:' + (ui.rl != null ? ui.rl : Math.max(10, Math.round(window.innerWidth / 2 - 180))) + 'px;' +
            'top:' + (ui.rt != null ? ui.rt : 90) + 'px;' +
            'background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:10px;' +
            'box-shadow:0 8px 26px rgba(0,0,0,.65);font:12px/1.5 system-ui,sans-serif;overflow:hidden;';

        p.innerHTML =
            '<div id="' + PANEL_ID + '-rhead" style="display:flex;align-items:center;gap:8px;' +
            'padding:7px 10px;background:var(--panel-head,#1a1e26);border-bottom:1px solid var(--line,#252a33);cursor:move;user-select:none;flex:0 0 auto;">' +
            '><span style="color:var(--text,#e8eaee);font-weight:600;">用户备注</span>' +
            '<span id="' + PANEL_ID + '-rcount" style="color:var(--muted,#8b93a3);font-size:11px;"></span>' +
            '<span style="flex:1"></span>' +
            '<button id="' + PANEL_ID + '-rclose" title="关闭" style="background:none;border:none;' +
            'color:var(--muted,#8b93a3);font-size:14px;line-height:1;cursor:pointer;padding:0 2px;">✕</button>' +
            '</div>' +
            '<div id="' + PANEL_ID + '-rlist" class="wfsim-rscroll" style="flex:1 1 auto;min-height:0;padding:6px 8px;"></div>' +
            '<div style="flex:0 0 auto;padding:6px 10px;border-top:1px solid var(--line,#252a33);' +
            'color:var(--muted,#8b93a3);font-size:10px;">备注会覆盖图表里的名字并自动跟随该用户</div>';

        document.documentElement.appendChild(p);
        remarkPanelEl = p;

        p.querySelector('#' + PANEL_ID + '-rclose').addEventListener('click', function () {
            closeRemarkPanel();
        });

        // 标题栏拖动
        var head = p.querySelector('#' + PANEL_ID + '-rhead');
        head.addEventListener('mousedown', function (downEv) {
            if (downEv.target && downEv.target.id === PANEL_ID + '-rclose') return;
            downEv.preventDefault();
            var r = p.getBoundingClientRect();
            var ox = downEv.clientX - r.left, oy = downEv.clientY - r.top;
            function move(ev) {
                p.style.left = Math.max(0, Math.min(window.innerWidth - 120, ev.clientX - ox)) + 'px';
                p.style.top = Math.max(0, Math.min(window.innerHeight - 40, ev.clientY - oy)) + 'px';
            }
            function up() {
                document.removeEventListener('mousemove', move);
                document.removeEventListener('mouseup', up);
                var u2 = loadUI() || {};
                u2.rl = parseInt(p.style.left, 10);
                u2.rt = parseInt(p.style.top, 10);
                saveUI(u2);
            }
            document.addEventListener('mousemove', move);
            document.addEventListener('mouseup', up);
        });

        return p;
    }

    function clampRemarkPanel() {
        if (!remarkPanelEl) return;
        var r = remarkPanelEl.getBoundingClientRect();
        var w = remarkPanelEl.offsetWidth || 360;
        var left = r.left, top = r.top;
        left = Math.max(0, Math.min(window.innerWidth - w - 4, left));
        top = Math.max(0, Math.min(window.innerHeight - 40, top));
        remarkPanelEl.style.left = left + 'px';
        remarkPanelEl.style.top = top + 'px';
    }

    function toggleRemarkPanel() {
        var p = buildRemarkPanel();
        if (p.style.display === 'flex') {
            closeRemarkPanel();
        } else {
            // 先显示再夹取：display:none 时 getBoundingClientRect 拿不到真实位置
            p.style.display = 'flex';
            clampRemarkPanel();
            updateRemarkUI();
        }
    }
    function closeRemarkPanel() {
        if (remarkPanelEl) remarkPanelEl.style.display = 'none';
    }

    // ---------- 加速豁免窗口 ----------
    // 增速/相对增速会丢掉「单段每分钟 > 2000 分」的跳变（故障补分、跨天错配）。
    // 榜首这种人本来就跑得快，所以留一份豁免名单，从这里维护。
    var exemptPanelEl = null;

    function exemptIds() {
        var cfg = loadExemptCfg();
        var out = [];
        for (var k in cfg.ids) if (cfg.ids[k]) out.push(k);
        out.sort(function (a, b) { return (+a) - (+b); });
        return out;
    }
    function exemptNameOf(id) {
        var m = loadIdNames();
        return dcShowName(m[id] || m[String(id)] || '');
    }
    function setExemptId(id, on) {
        var cfg = loadExemptCfg();
        var k = String(id);
        if (on) cfg.ids[k] = 1; else delete cfg.ids[k];
        saveExemptCfg(cfg);
    }
    // 解析 "+123 -456 789" 这种输入；没有符号的按「添加」处理
    function parseExemptText(text) {
        var added = [], removed = [], bad = [];
        var parts = String(text || '').split(/[\s,，、;；]+/);
        for (var i = 0; i < parts.length; i++) {
            var t = parts[i];
            if (!t) continue;
            var m = /^([+-]?)(\d+)$/.exec(t);
            if (!m) { bad.push(t); continue; }
            var id = parseInt(m[2], 10);
            if (!(id > 0)) { bad.push(t); continue; }
            if (m[1] === '-') removed.push(id); else added.push(id);
        }
        return { added: added, removed: removed, bad: bad };
    }
    function applyExemptText(text) {
        var r = parseExemptText(text);
        r.added.forEach(function (id) { setExemptId(id, true); });
        r.removed.forEach(function (id) { setExemptId(id, false); });
        return r;
    }
    // 控制台识别代码：页面上下文里读脚本自己存下的 id→名字 映射
    var EXEMPT_SNIPPET =
        '(function(q){var m={};try{m=JSON.parse(localStorage["wfsim-contrib-names-v1"]||"{}")}catch(e){}\n' +
        'var r=Object.keys(m).map(function(k){return{id:+k,name:m[k]}})\n' +
        '  .filter(function(o){return !q||String(o.name).indexOf(q)>=0});\n' +
        'if(!r.length)return console.log("没找到，把 q 改成空字符串看全部");\n' +
        'console.table(r);if(r.length===1)console.log("豁免 ID："+r[0].id);})("")';

    function copyText(text, okMsg) {
        function done() { presetToast(okMsg || '已复制'); }
        function fallback() {
            // 剪贴板 API 不可用（非 https / 无用户手势）→ 退化成「选中让用户自己 Ctrl+C」
            var ta = document.createElement('textarea');
            ta.value = text;
            ta.style.cssText = 'position:fixed;left:-9999px;top:0;';
            document.documentElement.appendChild(ta);
            ta.select();
            var ok = false;
            try { ok = document.execCommand('copy'); } catch (e) {}
            document.documentElement.removeChild(ta);
            if (ok) done(); else window.prompt('手动复制下面的代码：', text);
        }
        if (navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(text).then(done, fallback);
        } else fallback();
    }

    function buildExemptPanel() {
        if (exemptPanelEl) return exemptPanelEl;
        ensureRemarkStyle();

        var p = document.createElement('div');
        p.id = PANEL_ID + '-exemptpanel';
        var ui = loadUI() || {};
        p.style.cssText =
            'position:fixed;z-index:100002;display:none;flex-direction:column;' +
            'width:' + (ui.xw || 420) + 'px;height:' + (ui.xh || 470) + 'px;' +
            'left:' + (ui.xl != null ? ui.xl : Math.max(10, Math.round(window.innerWidth / 2 - 210))) + 'px;' +
            'top:' + (ui.xt != null ? ui.xt : 80) + 'px;' +
            'background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:10px;' +
            'box-shadow:0 8px 26px rgba(0,0,0,.65);font:12px/1.5 system-ui,sans-serif;overflow:hidden;';

        p.innerHTML =
            '<div id="' + PANEL_ID + '-xhead" style="display:flex;align-items:center;gap:8px;' +
            'padding:7px 10px;background:var(--panel-head,#1a1e26);border-bottom:1px solid var(--line,#252a33);cursor:move;user-select:none;flex:0 0 auto;">' +
            '<span style="color:var(--text,#e8eaee);font-weight:600;">加速豁免</span>' +
            '<span id="' + PANEL_ID + '-xcount" style="color:var(--muted,#8b93a3);font-size:11px;"></span>' +
            '<span style="flex:1"></span>' +
            '<button id="' + PANEL_ID + '-xclose" title="关闭" style="background:none;border:none;' +
            'color:var(--muted,#8b93a3);font-size:14px;line-height:1;cursor:pointer;padding:0 2px;">✕</button>' +
            '</div>' +
            // 说明
            '<div style="flex:0 0 auto;padding:7px 10px 5px;color:var(--muted,#8b93a3);font-size:10px;line-height:1.55;">' +
            '增速 / 相对增速会把「单段增量折成每分钟超过 <b style="color:var(--text,#e8eaee)">2000 分</b>」的跳变' +
            '判成故障补分或跨天错配并丢弃。榜首这种人本来就可能跑得更快，' +
            '现在所有人默认豁免，这条上限不再区别对待任何用户。' +
            '</div>' +
            // 工具行
            '<div style="flex:0 0 auto;display:flex;gap:6px;padding:0 10px 6px;align-items:center;">' +
            '<button id="' + PANEL_ID + '-xauto" style="background:none;border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);' +
            'border-radius:5px;padding:1px 6px;font-size:10px;cursor:pointer;white-space:nowrap;"></button>' +
            '<button id="' + PANEL_ID + '-xcopysnip" title="复制一段控制台代码，用名字查出数据库 ID" ' +
            'style="background:none;border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);border-radius:5px;' +
            'padding:1px 6px;font-size:10px;cursor:pointer;white-space:nowrap;">复制识别代码</button>' +
            '</div>' +
            // 输入行
            '<div style="flex:0 0 auto;display:flex;gap:6px;padding:0 10px 7px;align-items:center;">' +
            '<input id="' + PANEL_ID + '-xinput" class="wfsim-xinput" style="flex:1 1 auto;" ' +
            'placeholder="+123 添加 / -123 取消，可一次多个">' +
            '<button id="' + PANEL_ID + '-xapply" style="background:var(--hover,#262b35);border:1px solid var(--accent,#4a9eff);' +
            'color:var(--text,#e8eaee);border-radius:5px;padding:2px 10px;font-size:11px;cursor:pointer;white-space:nowrap;">确定</button>' +
            '</div>' +
            // 两个列表：当前豁免 / 图中用户
            '<div style="flex:1 1 auto;min-height:0;display:flex;flex-direction:column;border-top:1px solid var(--line,#252a33);">' +
            '<div style="flex:0 0 auto;padding:4px 10px;color:var(--muted,#8b93a3);font-size:10px;">当前豁免名单' +
            '<span style="color:var(--muted-dim,#5c5546)">（点 ✕ 移除）</span></div>' +
            '<div id="' + PANEL_ID + '-xlist" class="wfsim-rscroll" style="flex:1 1 0;min-height:0;overflow-y:auto;padding:0 8px 4px;"></div>' +
            '<div style="flex:0 0 auto;padding:4px 10px;border-top:1px solid var(--line,#252a33);color:var(--muted,#8b93a3);font-size:10px;">' +
            '图中用户<span style="color:var(--muted-dim,#5c5546)">（点 ＋ 直接加入）</span></div>' +
            '<div id="' + PANEL_ID + '-xusers" class="wfsim-rscroll" style="flex:1 1 0;min-height:0;overflow-y:auto;padding:0 8px 6px;"></div>' +
            '</div>';

        document.documentElement.appendChild(p);
        exemptPanelEl = p;

        p.querySelector('#' + PANEL_ID + '-xclose').addEventListener('click', closeExemptPanel);

        var input = p.querySelector('#' + PANEL_ID + '-xinput');
        function doApply() {
            var txt = input.value;
            if (!txt.trim()) return;
            var r = applyExemptText(txt);
            input.value = '';
            refreshExemptUI();
            render(lastRenderHistory);
            var msg = [];
            if (r.added.length) msg.push('已豁免 ' + r.added.length + ' 个');
            if (r.removed.length) msg.push('已取消 ' + r.removed.length + ' 个');
            if (r.bad.length) msg.push('无法识别：' + r.bad.join(' '));
            if (exemptMenuCountFn) exemptMenuCountFn();
            presetToast(msg.join('，') || '没有变化');
        }
        p.querySelector('#' + PANEL_ID + '-xapply').addEventListener('click', doApply);
        input.addEventListener('keydown', function (ev) {
            if (ev.key === 'Enter') { ev.preventDefault(); doApply(); }
        });
        p.querySelector('#' + PANEL_ID + '-xauto').addEventListener('click', function () {
            var cfg = loadExemptCfg();
            cfg.auto = !cfg.auto;
            saveExemptCfg(cfg);
            refreshExemptUI();
            render(lastRenderHistory);
            presetToast(cfg.auto ? '已自动豁免当前榜首' : '不再自动豁免榜首');
        });
        p.querySelector('#' + PANEL_ID + '-xcopysnip').addEventListener('click', function () {
            copyText(EXEMPT_SNIPPET, '识别代码已复制，粘贴到控制台回车即可');
        });

        // 标题栏拖动
        var head = p.querySelector('#' + PANEL_ID + '-xhead');
        head.addEventListener('mousedown', function (downEv) {
            if (downEv.target && downEv.target.id === PANEL_ID + '-xclose') return;
            downEv.preventDefault();
            var r = p.getBoundingClientRect();
            var ox = downEv.clientX - r.left, oy = downEv.clientY - r.top;
            function move(ev) {
                p.style.left = Math.max(0, Math.min(window.innerWidth - 120, ev.clientX - ox)) + 'px';
                p.style.top = Math.max(0, Math.min(window.innerHeight - 40, ev.clientY - oy)) + 'px';
            }
            function up() {
                document.removeEventListener('mousemove', move);
                document.removeEventListener('mouseup', up);
                var u2 = loadUI() || {};
                u2.xl = parseInt(p.style.left, 10);
                u2.xt = parseInt(p.style.top, 10);
                saveUI(u2);
            }
            document.addEventListener('mousemove', move);
            document.addEventListener('mouseup', up);
        });

        return p;
    }

    function refreshExemptUI() {
        var p = exemptPanelEl;
        if (!p) return;
        var cfg = loadExemptCfg();
        var ids = exemptIds();

        var countEl = p.querySelector('#' + PANEL_ID + '-xcount');
        if (countEl) {
            countEl.textContent = '（已默认全体豁免，本名单暂不生效）';
        }
        var autoBtn = p.querySelector('#' + PANEL_ID + '-xauto');
        if (autoBtn) {
            autoBtn.textContent = '自动豁免榜首:' + (cfg.auto ? '开' : '关');
            autoBtn.style.color = cfg.auto ? 'var(--text,#e8eaee)' : 'var(--text-2,#a6adbb)';
        }
        if (exemptMenuCountFn) exemptMenuCountFn();

        // 当前豁免名单
        var listEl = p.querySelector('#' + PANEL_ID + '-xlist');
        if (listEl) {
            if (!ids.length) {
                listEl.innerHTML = '<div style="color:var(--muted-dim,#5c5546);padding:2px 2px 6px;">还没有手动豁免的人' +
                    (cfg.auto ? '（榜首已自动豁免）' : '') + '</div>';
            } else {
                var html = [];
                ids.forEach(function (id) {
                    var nm = exemptNameOf(id) || '（未知用户）';
                    html.push('<div style="display:flex;align-items:center;gap:6px;min-width:0;padding:1px 0;">' +
                        '<span style="flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;' +
                        'white-space:nowrap;color:var(--text-2,#a6adbb);">' + nm + '</span>' +
                        '<span style="color:var(--muted-dim,#5c5546);font-size:10px;flex:0 0 auto;">#' + id + '</span>' +
                        '<button data-xdel="' + id + '" title="取消豁免" style="background:none;border:none;' +
                        'color:var(--muted,#8b93a3);cursor:pointer;font-size:12px;line-height:1;padding:0 2px;flex:0 0 auto;">✕</button>' +
                        '</div>');
                });
                listEl.innerHTML = html.join('');
                Array.prototype.forEach.call(listEl.querySelectorAll('[data-xdel]'), function (b) {
                    b.addEventListener('click', function () {
                        setExemptId(parseInt(b.getAttribute('data-xdel'), 10), false);
                        refreshExemptUI();
                        render(lastRenderHistory);
                    });
                });
            }
        }

        // 图中用户：名字来自最后一帧，id 用来加豁免
        var usersEl = p.querySelector('#' + PANEL_ID + '-xusers');
        if (usersEl) {
            var lst = (lastPeopleList || []).slice(0, 30);
            if (!lst.length) {
                usersEl.innerHTML = '<div style="color:var(--muted-dim,#5c5546);padding:2px 2px 6px;">还没有数据</div>';
            } else {
                var uh = [];
                lst.forEach(function (u) {
                    var on = !!cfg.ids[String(u.id)];
                    var nm = dcNameForId(u.id, u.name);
                    uh.push('<div style="display:flex;align-items:center;gap:6px;min-width:0;padding:1px 0;">' +
                        '<span style="color:var(--muted-dim,#5c5546);font-size:10px;flex:0 0 auto;">' + (u.rank || '') + '</span>' +
                        '<span style="flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;' +
                        'white-space:nowrap;color:' + (on ? 'var(--text,#e8eaee)' : 'var(--text-2,#a6adbb)') + ';' +
                        (u.isRemark ? 'font-style:italic;' : '') + '">' + nm + '</span>' +
                        '<span style="color:var(--muted-dim,#5c5546);font-size:10px;flex:0 0 auto;">#' + u.id + '</span>' +
                        '<button data-xadd="' + u.id + '" title="' + (on ? '已在名单里' : '加入豁免') + '" ' +
                        'style="background:none;border:none;color:' + (on ? 'var(--text,#e8eaee)' : 'var(--muted,#8b93a3)') + ';' +
                        'cursor:pointer;font-size:12px;line-height:1;padding:0 2px;flex:0 0 auto;">' +
                        (on ? '✓' : '＋') + '</button>' +
                        '</div>');
                });
                usersEl.innerHTML = uh.join('');
                Array.prototype.forEach.call(usersEl.querySelectorAll('[data-xadd]'), function (b) {
                    b.addEventListener('click', function () {
                        var id = parseInt(b.getAttribute('data-xadd'), 10);
                        var on = !!loadExemptCfg().ids[String(id)];
                        setExemptId(id, !on);
                        refreshExemptUI();
                        render(lastRenderHistory);
                    });
                });
            }
        }
    }

    function toggleExemptPanel() {
        var p = buildExemptPanel();
        if (p.style.display === 'flex') {
            closeExemptPanel();
        } else {
            p.style.display = 'flex';
            // 夹到视口内（display:none 时拿不到真实尺寸）
            var r = p.getBoundingClientRect();
            p.style.left = Math.max(0, Math.min(window.innerWidth - (p.offsetWidth || 420) - 4, r.left)) + 'px';
            p.style.top = Math.max(0, Math.min(window.innerHeight - 40, r.top)) + 'px';
            refreshExemptUI();
        }
    }
    function closeExemptPanel() {
        if (exemptPanelEl) exemptPanelEl.style.display = 'none';
    }

    // ---------- 采样间隔（分层降采样）设置 ----------
    var tierPanelEl = null;

    function buildTierPanel() {
        if (tierPanelEl) return tierPanelEl;
        ensureRemarkStyle();

        var p = document.createElement('div');
        p.id = PANEL_ID + '-tierpanel';
        var ui = loadUI() || {};
        p.style.cssText =
            'position:fixed;z-index:100002;display:none;flex-direction:column;' +
            'width:430px;max-height:80vh;' +
            'left:' + (ui.xl2 != null ? ui.xl2 : Math.max(10, Math.round(window.innerWidth / 2 - 215))) + 'px;' +
            'top:' + (ui.xt2 != null ? ui.xt2 : 110) + 'px;' +
            'background:var(--panel3,#12151b);color:var(--text,#e8eaee);border:1px solid var(--accent,#4a9eff);border-radius:10px;' +
            'box-shadow:0 8px 26px rgba(0,0,0,.65);font:12px/1.5 system-ui,sans-serif;overflow:hidden;';

        p.innerHTML =
            '<div id="' + PANEL_ID + '-thead" style="display:flex;align-items:center;gap:8px;' +
            'padding:7px 10px;background:var(--panel-head,#1a1e26);border-bottom:1px solid var(--line,#252a33);cursor:move;user-select:none;flex:0 0 auto;">' +
            '<span style="color:var(--text,#e8eaee);font-weight:600;">采样间隔</span>' +
            '<span style="flex:1"></span>' +
            '<button id="' + PANEL_ID + '-tclose" title="关闭" style="background:none;border:none;' +
            'color:var(--muted,#8b93a3);font-size:14px;line-height:1;cursor:pointer;padding:0 2px;">✕</button>' +
            '</div>' +
            '<div style="flex:0 0 auto;padding:7px 10px 4px;color:var(--muted,#8b93a3);font-size:10px;line-height:1.6;">' +
            '历史超过上限时会自动分桶压缩。每一行写 <b style="color:var(--text,#e8eaee)">小时,分钟</b>：' +
            '比该小时数更早的数据，采样间隔劣化成该分钟数。用 <b style="color:var(--text,#e8eaee)">;</b> 分隔多行，' +
            '小时可以写 <b style="color:var(--text,#e8eaee)">3*24</b> 这样的算式。第一行之前的数据原样保留。' +
            '</div>' +
            '<div style="flex:0 0 auto;padding:0 10px 6px;">' +
            '<textarea id="' + PANEL_ID + '-ttext" spellcheck="false" style="width:100%;box-sizing:border-box;' +
            'height:52px;resize:vertical;background:var(--panel-head,#1a1e26);border:1px solid var(--line-strong,#2c323d);border-radius:6px;' +
            'color:var(--text,#e8eaee);font:11px/1.5 ui-monospace,Consolas,monospace;padding:5px 7px;outline:none;"></textarea>' +
            '</div>' +
            '<div style="flex:0 0 auto;padding:0 10px 6px;color:var(--muted,#8b93a3);font-size:10px;">解析结果</div>' +
            '<div id="' + PANEL_ID + '-tprev" class="wfsim-rscroll" style="flex:1 1 auto;min-height:60px;' +
            'overflow-y:auto;padding:0 10px 6px;"></div>' +
            '<div style="flex:0 0 auto;display:flex;gap:6px;padding:7px 10px;border-top:1px solid var(--line,#252a33);align-items:center;">' +
            '<button id="' + PANEL_ID + '-tsave" style="background:var(--hover,#262b35);border:1px solid var(--accent,#4a9eff);color:var(--text,#e8eaee);' +
            'border-radius:5px;padding:2px 12px;font-size:11px;cursor:pointer;">保存</button>' +
            '<button id="' + PANEL_ID + '-treset" style="background:none;border:1px solid var(--line-strong,#2c323d);color:var(--text-2,#a6adbb);' +
            'border-radius:5px;padding:2px 10px;font-size:11px;cursor:pointer;">恢复默认</button>' +
            '<span id="' + PANEL_ID + '-tmsg" style="color:var(--muted,#8b93a3);font-size:10px;"></span>' +
            '</div>';

        document.documentElement.appendChild(p);
        tierPanelEl = p;

        var ta = p.querySelector('#' + PANEL_ID + '-ttext');
        ta.value = tierStr;

        function renderPreview() {
            var prev = p.querySelector('#' + PANEL_ID + '-tprev');
            var list = parseTierStr(ta.value);
            if (!list.length) {
                prev.innerHTML = '<div style="color:var(--critical,#e05656);padding:4px 0;">没有解析出有效行，保存会被忽略</div>';
                return;
            }
            var html = '<table style="width:100%;border-collapse:collapse;font-size:11px;color:var(--text-2,#a6adbb);">' +
                '<tr style="color:var(--muted,#8b93a3);"><th style="text-align:left;font-weight:400;padding:2px 0;">时间范围</th>' +
                '<th style="text-align:right;font-weight:400;">间隔</th>' +
                '<th style="text-align:right;font-weight:400;">约合</th></tr>';
            for (var i = 0; i < list.length; i++) {
                var from = list[i].fromMs;
                var to = (i + 1 < list.length) ? list[i + 1].fromMs : null;
                var rangeTxt = fmtDur(from) + ' 以前' + (to != null ? '，到 ' + fmtDur(to) : '');
                var stepMin = list[i].step / 60e3;
                html += '<tr style="border-top:1px solid var(--line,rgba(255,255,255,.06));">' +
                    '<td style="padding:3px 0;">' + rangeTxt + '</td>' +
                    '<td style="text-align:right;color:var(--text,#e8eaee);">' + stepMin + ' 分钟</td>' +
                    '<td style="text-align:right;color:var(--muted,#8b93a3);">' + fmtDur(list[i].step) + '</td></tr>';
            }
            prev.innerHTML = html + '</table>';
        }
        function fmtDur(ms) {
            var h = ms / 3600e3;
            if (h < 1) return Math.round(ms / 60e3) + ' 分钟';
            if (h < 48) return (Math.round(h * 10) / 10) + ' 小时';
            return (Math.round(h / 24 * 10) / 10) + ' 天';
        }
        ta.addEventListener('input', renderPreview);
        renderPreview();

        p.querySelector('#' + PANEL_ID + '-tsave').addEventListener('click', function () {
            var list = parseTierStr(ta.value);
            var msg = p.querySelector('#' + PANEL_ID + '-tmsg');
            if (!list.length) { msg.textContent = '没有有效行，未保存'; return; }
            tierStr = ta.value.trim();
            tierList = list;
            var u = loadUI() || {};
            u.tiers = tierStr;
            saveUI(u);
            msg.textContent = '已保存（下次压缩生效）';
            presetToast('采样间隔已更新，刷新间隔改为每 ' + pollLabel());
            scheduleNext(500);          // 轮询间隔跟着最近一档走，改完立即按新值排期
            setTimeout(function () { if (msg) msg.textContent = ''; }, 2200);
        });
        p.querySelector('#' + PANEL_ID + '-treset').addEventListener('click', function () {
            ta.value = TIER_STR_DEFAULT;
            renderPreview();
        });
        p.querySelector('#' + PANEL_ID + '-tclose').addEventListener('click', closeTierPanel);

        var head = p.querySelector('#' + PANEL_ID + '-thead');
        head.addEventListener('mousedown', function (downEv) {
            if (downEv.target && downEv.target.id === PANEL_ID + '-tclose') return;
            downEv.preventDefault();
            var r = p.getBoundingClientRect();
            var ox = downEv.clientX - r.left, oy = downEv.clientY - r.top;
            function move(ev) {
                p.style.left = Math.max(0, Math.min(window.innerWidth - 120, ev.clientX - ox)) + 'px';
                p.style.top = Math.max(0, Math.min(window.innerHeight - 40, ev.clientY - oy)) + 'px';
            }
            function up() {
                document.removeEventListener('mousemove', move);
                document.removeEventListener('mouseup', up);
                var u2 = loadUI() || {};
                u2.xl2 = parseInt(p.style.left, 10);
                u2.xt2 = parseInt(p.style.top, 10);
                saveUI(u2);
            }
            document.addEventListener('mousemove', move);
            document.addEventListener('mouseup', up);
        });

        return p;
    }

    function toggleTierPanel() {
        var p = buildTierPanel();
        if (p.style.display === 'none' || !p.style.display) {
            p.style.display = 'flex';
            var ta = p.querySelector('#' + PANEL_ID + '-ttext');
            if (ta) { ta.value = tierStr; ta.dispatchEvent(new Event('input')); }
        } else {
            closeTierPanel();
        }
    }
    function closeTierPanel() {
        if (tierPanelEl) tierPanelEl.style.display = 'none';
    }

    // ★ 列出当前总榜前 20 的匿名用户，支持填写备注（备注用斜体）
    function updateRemarkUI() {
        var nEl = document.getElementById(PANEL_ID + '-remarkn');
        var list = document.getElementById(PANEL_ID + '-rlist');
        var cntEl = document.getElementById(PANEL_ID + '-rcount');

        var h = lastRenderHistory || [];
        var lastSnap = h.length ? h[h.length - 1] : null;
        var remarks = loadRemarks();
        var rows = [];
        if (lastSnap && lastSnap.i && lastSnap.p) {
            var dcIdsMap = loadIdNames();
            // dc: 按「当前榜单」（周榜 / 月榜 / 总榜）的名次排 1..20 —— 榜单里排在前面的优先展示
            for (var r = 1; r <= 20; r++) {
                var hit = scopeRankedEntry(lastSnap, r);
                if (!hit || hit.id == null) continue;
                var nm = dcNameForId(hit.id, hit.name || '');
                rows.push({ k: r - 1, id: hit.id, name: nm, r: remarks[hit.id] });
            }
        }
        // 页脚计数与窗口标题计数都要更新（面板没打开时也要对）
        if (nEl) nEl.textContent = '';   // dc: 菜单按钮上不再显示匿名人数
        if (cntEl) cntEl.textContent = '(' + rows.length + ' 人)';
        if (!list) return;   // 面板还没创建，下面无需渲染

        var html = '';
        rows.forEach(function (row) {
            var text = row.r ? row.r.text : '';
            var tag = '';
            if (row.r && row.r.lost) tag = '<span style="color:var(--danger-soft,#f08a8a);flex:0 0 auto;">未匹配</span>';
            else if (row.r && row.r.named) tag = '<span style="color:var(--good,#3ddc84);flex:0 0 auto;">已实名</span>';
            else if (row.r && row.r.rematched) tag = '<span style="color:var(--text,#e8eaee);flex:0 0 auto;">已重连</span>';
            html += '<div style="display:flex;align-items:center;gap:6px;padding:3px 1px;min-width:0;' +
                'border-bottom:1px solid var(--line-soft,rgba(255,255,255,.05));">' +
                '<span style="flex:0 0 36px;color:var(--muted,#8b93a3);">#' + (row.k + 1) + '</span>' +
                '<span style="flex:0 0 90px;min-width:0;overflow:hidden;text-overflow:ellipsis;' +
                'white-space:nowrap;color:var(--text-2,#a6adbb);" title="' + row.name + '">' + row.name + '</span>' +
                '<input class="wfsim-rinput" type="text" data-rid="' + row.id + '" value="' +
                String(text).replace(/"/g, '&quot;') + '" placeholder="备注…">' +
                tag + '</div>';
        });
        if (!rows.length) html = '<div style="color:var(--muted,#8b93a3);padding:8px 2px;">当前榜单前 20 名里没有用户</div>';
        list.innerHTML = html;

        list.querySelectorAll('input[data-rid]').forEach(function (inp) {
            inp.addEventListener('change', function () {
                var remarks2 = loadRemarks();
                var id = parseInt(this.getAttribute('data-rid'), 10);
                var text = this.value.trim();
                if (!text) {
                    delete remarks2[id];
                } else {
                    var h2 = lastRenderHistory || [];
                    var ls = h2.length ? h2[h2.length - 1] : null;
                    var idx = -1;
                    if (ls && ls.i) {
                        for (var q = 0; q < ls.i.length; q++) {
                            if (ls.i[q] === id) { idx = q; break; }
                        }
                    }
                    remarks2[id] = {
                        id: id,
                        text: text,
                        name: idx >= 0 ? (lastNames[idx] || '') : '',
                        rank: idx + 1,
                        lastPts: (idx >= 0 && ls && ls.p) ? ls.p[idx] : null,
                        lastT: (idx >= 0 && ls) ? ls.t : Date.now()
                    };
                }
                saveRemarks(remarks2);
                presetToast(text ? '备注已保存' : '备注已删除');
                render(loadHistory());
            });
        });
    }

    function updateLegendUI() {
        var legend = document.getElementById(PANEL_ID + '-legend');
        if (!legend) return;

        // ★ 积分柱状 / 全站算力：隐藏颜色图例
        if (viewMode === 'bars' || viewMode === 'global') {
            legend.innerHTML = '';
            return;
        }

        if ( viewMode === 'pie') {
            legend.innerHTML ='';
        } else if (viewMode === 'diff') {
            if (!lastDiffStats) {
                legend.innerHTML = '';
            } else {
                var a = Math.min(diffFrom, diffTo);
                var b = Math.max(diffFrom, diffTo);
                // ★ 名字按「锚定的那个用户 id」取，不再按名次重新查一遍：
                //   分差现在是跟着这两个人走的，名次随时会变，按名次查名字会张冠李戴。
                var anc = lastDiffAnchor;
                var infoA, infoB;
                var hitE = lastRenderHistory && lastRenderHistory.length ? lastRenderHistory[lastRenderHistory.length - 1] : null;
                if (anc && anc.idA != null && hitE && hitE.i) {
                    var ia = hitE.i.indexOf(anc.idA);
                    var rA = loadRemarks()[anc.idA];
                    infoA = (rA && rA.text) ? { name: rA.text, isRemark: true }
                                           : { name: dcNameForId(anc.idA, ''), isRemark: false };
                } else {
                    infoA = displayNameInfo(a);
                }
                if (anc && anc.idB != null && hitE && hitE.i) {
                    var ib = hitE.i.indexOf(anc.idB);
                    var rB = loadRemarks()[anc.idB];
                    infoB = (rB && rB.text) ? { name: rB.text, isRemark: true }
                                           : { name: dcNameForId(anc.idB, ''), isRemark: false };
                } else {
                    infoB = displayNameInfo(b);
                }
                var nmA = infoA.isRemark
                    ? '<i style="font-style:italic;color:var(--gold,#e8c37a);">' + infoA.name + '</i>'
                    : infoA.name;
                var nmB = infoB.isRemark
                    ? '<i style="font-style:italic;color:var(--gold,#e8c37a);">' + infoB.name + '</i>'
                    : infoB.name;

                var cStr = fmtDiff(lastDiffStats.current);
                var maxStr = fmtDiff(lastDiffStats.max);
                var minStr = fmtDiff(lastDiffStats.min);
                var changeStr = (lastDiffStats.change1h > 0 ? '+' : '') + fmtDiff(lastDiffStats.change1h);

                var colorChange = lastDiffStats.change1h >= 0 ? 'var(--good,#3ddc84)' : 'var(--danger-soft,#f08a8a)';

                legend.innerHTML =
                    '<span style="font-weight:600; color:var(--text,#e8eaee);">' + nmA + '（第' + a + '名） − ' + nmB + '（第' + b + '名）</span>' +
                    '<span>当前分差: <b>' + cStr + '</b></span>' +
                    '<span>最高: <b>' + maxStr + '</b></span>' +
                    '<span>最低: <b>' + minStr + '</b></span>' +
                    '<span>近1小时: <b style="color:' + colorChange + '">' + changeStr + '</b></span>';
            }
        }else {
            var MAX_LEGEND = 20;
            var html = [];
            var list = lastPeopleList.slice(0, MAX_LEGEND);
            list.forEach(function (p) {
                var color = p.color || COLOR_A[0];
                var nm = p.name || '?';
                if (nm.length > 10) nm = nm.slice(0, 9) + '…';
                // ★ 备注用斜体显示
                var itStyle = p.isRemark ? 'font-style:italic;' : '';
                // 活跃画像：把该用户实际用到的滚动窗口长度写进 tooltip
                var tipExtra = (viewMode === 'activity' && p.windowMs)
                    ? '，滚动窗口 ' + (p.windowMs / 3600e3).toFixed(1) + 'h' : '';
                html.push(
                    '<span title="' + nm + '（当前第' + p.rank + '名' + tipExtra + '）" style="' + itStyle + '">' +
                    '<span style="display:inline-block;width:8px;height:8px;border-radius:50%;' +
                    'background:' + color + ';margin-right:4px"></span>' +
                    nm +
                    '</span>'
                );
            });
            if (lastPeopleList.length > MAX_LEGEND) {
                html.push('<span style="color:var(--muted,#8b93a3)">… 还有 ' + (lastPeopleList.length - MAX_LEGEND) + ' 人</span>');
            }
            legend.innerHTML = html.join('');
        }
    }

    // dc: 已废弃 —— 身份改由 profile 决定，record() 不再调用（保留定义只为兼容旧引用）
    function reconnectIds(newIds, top, last, historyRef, nowRef) {
        var out = newIds.slice();
        var used = {}; // 标记 last（昨天）的索引是否已被匹配
        var nameMap = loadIdNames();

        // 1. 阶段一：尝试用非匿名名字精确匹配
        //    ★ 名字必须取「昨天那个 id 的名字」，不能取 lastNames[j]（那是今天第 j 位的名字）
        for (var i = 0; i < top.length; i++) {
            var cur = top[i];
            var bestJ = -1;

            if (cur.name && cur.name !== '匿名' && cur.name.indexOf('匿名_') !== 0) {
                for (var j = 0; j < last.p.length; j++) {
                    if (used[j] || last.i[j] == null) continue;
                    if (nameMap[last.i[j]] === cur.name) {
                        bestJ = j;
                        break;
                    }
                }
            }

            if (bestJ >= 0) {
                out[i] = last.i[bestJ];
                used[bestJ] = 1;
            }
        }

        // 2. 收集剩下的未匹配用户（分为“昨日分数”和“今日分数”）
        var yesterdayRemaining = [];
        for (var j = 0; j < last.p.length; j++) {
            if (!used[j] && last.i[j] != null) {
                yesterdayRemaining.push({
                    idx: j,
                    pts: last.p[j],
                    id: last.i[j]
                });
            }
        }

        // 3. 阶段二：严格分数匹配（三阶容差）
        // 容差设置：0（完全一样）、50（微小网络波动）、500（极小幅度掉分）
        var tolerances = [0, 50, 500];

        for (var t = 0; t < tolerances.length; t++) {
            var tol = tolerances[t];

            for (var i = 0; i < top.length; i++) {
                if (out[i] !== newIds[i]) continue; // 该位置已匹配
                if (yesterdayRemaining.length === 0) break;

                var curPts = top[i].pts;
                var bestK = -1;
                var minDiff = Infinity;

                for (var k = 0; k < yesterdayRemaining.length; k++) {
                    var oldPts = yesterdayRemaining[k].pts;
                    var diff = Math.abs(oldPts - curPts);

                    // 如果旧分数和新分数都在 50 以内，直接认定
                    if (diff <= tol && diff < minDiff) {
                        minDiff = diff;
                        bestK = k;
                    }
                }

                if (bestK >= 0) {
                    out[i] = yesterdayRemaining[bestK].id;
                    yesterdayRemaining.splice(bestK, 1);
                }
            }
        }

        // 4. 阶段三：按「近期增速预测」做全局最优匹配
        //    ★ 原实现只看绝对分差（≤5000 且 ≤30%），升级后名次互换的两个人
        //      分差往往正好落在同一档，谁先被遍历就配给谁 → 两人生生被交换。
        //    现在用「昨天分数 + 该用户近期每分钟增速 × 经过时长」预测今天应在的位置，
        //    再按预测误差从小到大全局贪心分配（一对一并保证 id 不重复），互换名次也能认回本尊。
        var rates = recentRates(historyRef, last);
        var elapsedMin = last && last.t ? Math.max(0, (nowRef - last.t) / 60000) : 0;
        var maxGain = 2000;   // 用户积分每分钟最快增长（上限）

        var pairs = [];
        for (var rk = 0; rk < yesterdayRemaining.length; rk++) {
            var rem = yesterdayRemaining[rk];
            var oldPts = rem.pts;
            var rt = rates[rem.id];
            if (rt == null) rt = 0;
            if (rt < 0) rt = 0;
            if (rt > maxGain) rt = maxGain;
            var predicted = oldPts + rt * elapsedMin;
            // 允许误差：随经过时长放宽（增速估计本身有波动）
            var tol = Math.max(600, elapsedMin * 500);

            for (var i = 0; i < top.length; i++) {
                if (out[i] !== newIds[i]) continue;      // 该位置已被占用
                var curPts = top[i].pts;
                if (curPts == null) continue;
                // 暴跌拦截：清榜/异常掉分不硬拉匹配
                if (oldPts > 1000 && curPts < oldPts * 0.5) continue;
                // 涨幅不可能超过生理上限
                if (curPts > oldPts + maxGain * elapsedMin + 2000) continue;

                var err = Math.abs(curPts - predicted);
                if (err <= tol) pairs.push({ ri: rk, ti: i, err: err });
            }
        }
        pairs.sort(function (a, b) { return a.err - b.err; });

        var remUsed = {}, posUsed = {};
        for (var pi = 0; pi < pairs.length; pi++) {
            var pr = pairs[pi];
            if (remUsed[pr.ri] || posUsed[pr.ti]) continue;
            remUsed[pr.ri] = 1;
            posUsed[pr.ti] = 1;
            out[pr.ti] = yesterdayRemaining[pr.ri].id;
        }

        return out;
    }

    // 取每个 id 最近两点的值，估算每分钟增速（用于跨天匹配的预测）
    function recentRates(history, last) {
        var rates = {};
        if (!last || !last.i) return rates;
        var need = {};
        for (var i2 = 0; i2 < last.i.length; i2++) {
            if (last.i[i2] != null) need[last.i[i2]] = 1;
        }
        var samples = {};      // id -> [{t,v}]（新→旧）
        var remaining = Object.keys(need).length;
        for (var e = history.length - 1; e >= 0 && remaining > 0; e--) {
            var en = history[e];
            if (!en.i || !en.p) continue;
            for (var k = 0; k < en.i.length && k < en.p.length; k++) {
                var id = en.i[k];
                if (!need[id] || en.p[k] == null) continue;
                var arr = samples[id] || (samples[id] = []);
                if (arr.length >= 2) continue;
                arr.push({ t: en.t, v: en.p[k] });
                if (arr.length === 2) remaining--;
            }
        }
        for (var id2 in samples) {
            var s = samples[id2];
            if (s.length === 2 && s[0].t > s[1].t) {
                rates[id2] = (s[0].v - s[1].v) / ((s[0].t - s[1].t) / 60000);
            }
        }
        return rates;
    }

    var fetching = false;

    function record(top, fullTop) {
        // ★ 同一 key 只记一次：接口偶发重复行会让两个名次共用一个 id，
        //   同一条快照里出现两个同 id 点 → 图上就是「一段垂直 + 一段斜向上」的锯齿
        (function () {
            var seenKey = {}, out = [];
            for (var i = 0; i < top.length; i++) {
                var r = top[i];
                var k = (r && r.key != null) ? String(r.key) : null;
                if (k != null && seenKey[k]) continue;
                if (k != null) seenKey[k] = 1;
                out.push(r);
            }
            if (out.length !== top.length) {
                console.warn('[WFSim] 检测到重复用户行，已去重 ' + (top.length - out.length) + ' 条');
                top = out;
            }
        })();

        // ★ 记录集合 = 总榜前 N + 周榜前 N + 月榜前 N（各自按本榜单排名取）
        //   原来只记总榜前 N，周榜/月榜里排在前面但总榜靠后的人根本没被记录。
        //   合并成一个集合后，entry.p / w / r 仍然是同一批人的三个维度。
        if (fullTop && fullTop.length) {
            var rec = top.slice();
            var seen = {};
            for (var i0 = 0; i0 < rec.length; i0++) {
                if (rec[i0] && rec[i0].key != null) seen[rec[i0].key] = 1;
            }
            var addTopBy = function (list, valKey) {
                var arr = [];
                for (var i = 0; i < list.length; i++) {
                    if (list[i] && typeof list[i][valKey] === 'number') arr.push(list[i]);
                }
                arr.sort(function (a, b) { return b[valKey] - a[valKey]; });
                var added = 0;
                for (var j = 0; j < arr.length && added < 20; j++) {
                    var k = arr[j].key;
                    if (k == null || seen[k]) continue;
                    seen[k] = 1;
                    rec.push(arr[j]);
                    added++;
                }
            };
            addTopBy(fullTop, 'week');
            addTopBy(fullTop, 'recent');
            top = rec;
        }

        lastNames = top.map(function (r) { return dcShowName(r.name); });
        lastRecent = top.map(function (r) { return typeof r.recent === 'number' ? r.recent : null; });
        lastWeek = top.map(function (r) { return typeof r.week === 'number' ? r.week : null; });

        var history = loadHistory();
        var last = history[history.length - 1];

// dc: 上游偶发返回全 0 榜单（站点抽风）→ 直接丢弃，别写进历史（服务端也有同样的判断）
        var dcAnyPos = false;
        for (var zi = 0; zi < nowPts.length; zi++) { if (nowPts[zi] > 0) { dcAnyPos = true; break; } }
        if (!nowPts.length || !dcAnyPos) {
            console.warn('[WFSim] 上游返回全 0 榜单，本次快照丢弃');
            return;
        }
        var nowPts = top.map(function (r) { return r.pts; });
        var nowW = top.map(function (r) { return r.week || 0; });
        var nowR = top.map(function (r) { return r.recent || 0; });

        // ★ 重复快照处理：CDN 约每 10 分钟才更新一次，而轮询可能更密集。
        // 若总榜分数与上一条快照完全相同（典型情况：10 分钟内重复拉取），
        // 不再新增快照——否则相邻两点数值相同，增速/相对增速会被算成一串 0。
        // 但周榜/月榜/全站字段可能已经变化，就地更新到上一条快照上，避免丢数据。
        // 例外：超过 6 小时都没有任何变化时仍记一条，避免时间轴长时间停滞。
        var DUP_HEARTBEAT_MS = 6 * 3600e3;
        if (last && last.p && top.length >= TOP_N && last.p.length >= TOP_N &&
            pointsEqual(last.p.slice(0, TOP_N), nowPts.slice(0, TOP_N)) &&
            (Date.now() - last.t) < DUP_HEARTBEAT_MS) {
            var dirty = false;
            if (!arraysEqual(last.w, nowW)) { last.w = nowW; dirty = true; }
            if (!arraysEqual(last.r, nowR)) { last.r = nowR; dirty = true; }
            if (lastGlobalTotals) {
                last.g = {
                    t: lastGlobalTotals.total,
                    w: lastGlobalTotals.week,
                    r: lastGlobalTotals.recent
                };
                lastGlobalTotals = null;
                dirty = true;
            }
            if (dirty) saveHistory(history);
            retryDelay = 0;
            retryCount = 0;
            return false;   // 丢弃这条重复快照
        }

        var sigTop = top.slice(0, TOP_N);
        var sig = signatureOfPoints(sigTop.map(function (r) { return r.pts; })) +
            signatureOfPoints(sigTop.map(function (r) { return r.week || 0; })) +
            signatureOfPoints(sigTop.map(function (r) { return r.recent || 0; }));

        var lastSig = last ? (
            signatureOfPoints(last.p.slice(0, TOP_N)) +
            signatureOfPoints((last.w || []).slice(0, TOP_N)) +
            signatureOfPoints((last.r || []).slice(0, TOP_N))
        ) : "";

        if (last && last.p.length >= TOP_N && top.length >= TOP_N && lastSig === sig) {
            retryDelay = 0;
            retryCount = 0;
            return false;
        }

        // ★ 1. 计算当前时间对应的清榜临界点
        var nowDate = new Date();
        var nowT = nowDate.getTime();

        // ★ 本周清榜时间（本地时间周一 08:00——与匿名 key 轮换同时刻）
        // 之前用 UTC 08:00（=北京 16:00），导致早 8 点清榜检测不到、线一直连着
        var weekResetDate = new Date(nowDate);
        weekResetDate.setHours(8, 0, 0, 0);
        var dayOfWeek = weekResetDate.getDay();
        var daysToMonday = dayOfWeek === 0 ? 6 : dayOfWeek - 1;
        weekResetDate.setDate(weekResetDate.getDate() - daysToMonday);
        var weekResetT = weekResetDate.getTime();
        if (nowT < weekResetT) weekResetT -= 7 * 86400e3;

        // 本月清榜时间（本地每月 1 日 08:00）
        var monthResetDate = new Date(nowDate);
        monthResetDate.setHours(8, 0, 0, 0);
        monthResetDate.setDate(1);
        var monthResetT = monthResetDate.getTime();
        if (nowT < monthResetT) {
            monthResetDate.setMonth(monthResetDate.getMonth() - 1);
            monthResetT = monthResetDate.getTime();
        }

        var dropped = 0;
        var isResetWindow = false;
        var clearWeek = false;
        var clearMonth = false;

        if (last && last.p.length >= TOP_N && top.length >= TOP_N) {
            var lastT = last.t;
            // ★ 判断上一条快照是否在清榜前，而当前这条在清榜后
            var isWeekCrossed = (lastT < weekResetT && nowT >= weekResetT);
            var isMonthCrossed = (lastT < monthResetT && nowT >= monthResetT);

            var weekVerified = false, monthVerified = false;
            var weekHadData = false, monthHadData = false;

            // ★ 只比较前 TOP_N 位（总榜部分位置稳定；后面追加的周/月榜用户成员会变动）
            for (var d = 0; d < TOP_N && d < top.length; d++) {
                if (top[d].pts < last.p[d]) dropped++;

                if (last.w && last.w[d] != null) {
                    weekHadData = true;
                    // 只有当“跨过清榜时间点”且“跌幅超过 50%”时，才认定为清榜
                    if (isWeekCrossed && last.w[d] > 1000 && top[d].week < last.w[d] * 0.5) {
                        weekVerified = true;
                    }
                }
                if (last.r && last.r[d] != null) {
                    monthHadData = true;
                    if (isMonthCrossed && last.r[d] > 1000 && top[d].recent < last.r[d] * 0.5) {
                        monthVerified = true;
                    }
                }
            }

            // ★ 兜底：明明是清榜时刻却没有可比的旧值（老版本把历史 w/r 删光了），
            //   也按「清榜点」处理，保证周/月视图能断开
            clearWeek = weekVerified || (isWeekCrossed && !weekHadData);
            clearMonth = monthVerified || (isMonthCrossed && !monthHadData);
        }

        // ★ 清榜不再删除历史周榜/月榜数据（那是仅有的历史，删了就永远找不回来）。
        //   改为在快照上打「本期清榜点」标记，绘图时按需断线：
        //     xw = 周榜清榜点，xr = 月榜清榜点，x = 数据异常（真实掉分）
        //   这样：总榜/增速/相对增速曲线在清榜前后保持连续，
        //         周榜/月榜视图只在自己的清榜点断开。
        if (clearWeek) console.log('[WFSim] 检测到周榜清空（已保留历史，仅标记断点）');
        if (clearMonth) console.log('[WFSim] 检测到月榜清空（已保留历史，仅标记断点）');

        // ★ 启动清榜冷却：清榜后周榜/月榜从 0 起算、名次剧烈抖动，
        // 这段时间的周/月字段先不记录（总榜照常），避免画出贴底噪声
        if (clearWeek) {
            weekCooldownUntil = Math.max(weekCooldownUntil, nowT + CONFIG.RESET_COOLDOWN_MS);
        }
        if (clearMonth) {
            monthCooldownUntil = Math.max(monthCooldownUntil, nowT + CONFIG.RESET_COOLDOWN_MS);
        }
        var inWeekCooldown = nowT < weekCooldownUntil;
        var inMonthCooldown = nowT < monthCooldownUntil;

        // ★ 判断是否在清榜保护期（前后 15 分钟内），防止退避机制生效
        var inResetWindow = Math.abs(nowT - weekResetT) < 15 * 60000 ||
            Math.abs(nowT - monthResetT) < 15 * 60000;

        var isManualForce = (retryCount > 0 && retryCount <= RETRY_MAX_STREAK);

        if (dropped > DROP_THRESHOLD && !inResetWindow && !clearWeek && !clearMonth) {
            if (isManualForce) {
                retryCount++;
                console.warn('[WFSim 积分历史] 手动连续刷新触发（第 ' + retryCount + ' 次）');
            } else {
                retryCount = 1;
            }

            var giveUp = retryCount > RETRY_MAX_STREAK;

            if (!giveUp) {
                retryDelay = retryDelay ? Math.min(retryDelay * 2, RETRY_MAX_MS) : RETRY_BASE_MS;
                presetToast('数据异常（' + dropped + ' 人下降），'
                            + (retryDelay / 1000) + ' 秒后重试（第 ' + retryCount + ' 次）');
                return false;
            } else {
                console.warn('[WFSim 积分历史] 连续 ' + retryCount + ' 次异常，强制记录并断开曲线');
                presetToast('数据连续异常，已强制记录');
            }
        }

        var now = Date.now();
        var entry = {
            t: now,
            p: top.map(function (r) { return r.pts; }),
            w: top.map(function (r) { return r.week || 0; }),
            r: top.map(function (r) { return r.recent || 0; })
        };

        if (lastGlobalTotals) {
            entry.g = {
                t: lastGlobalTotals.total,
                w: lastGlobalTotals.week,
                r: lastGlobalTotals.recent
            };
            lastGlobalTotals = null;
        }

        // ★ 断点标记：清榜只影响对应榜单的视图，异常掉分才全局断开
        if (dropped > DROP_THRESHOLD) entry.x = 1;
        if (clearWeek) entry.xw = 1;
        if (clearMonth) entry.xr = 1;

        // ★ 清榜冷却：清榜后最初几十分钟周/月分数从 0 起、名次随机，
        //   这段时间的周/月字段不写入（总榜照常），避免画出贴底噪声。
        //   设为 0 即关闭（默认关闭，尽量保留历史）。
        if (inWeekCooldown && entry.w) delete entry.w;
        if (inMonthCooldown && entry.r) delete entry.r;

        var ids = idsOf(top, now);
        if (ids) {
// ★ dc: 身份优先跟着上游 profile（稳定用户 id）走。
            //   上游的 key 会每日轮换，改名之后连名字也对不上，
            //   以前只靠「名字 / 分数」重连，次日 08:00 就会把同一个人当成新用户，
            //   历史线在那一刻断成两条、旧的那条看着像被清零。
            (function () {
                var pm = loadProfiles(), dirty = false, claimed = {};
                for (var q = 0; q < ids.length; q++) {
                    var pf = top[q] && top[q].profile;
                    if (!pf) continue;
                    var pk = 'p:' + pf;
                    var known = pm[pk];
                    if (typeof known === 'number' && claimed[known] == null) {
                        if (ids[q] !== known) { ids[q] = known; dirty = true; }
                        claimed[known] = 1;
                    } else if (known == null) {
                        pm[pk] = ids[q];
                        dirty = true;
                    }
                }
                if (dirty) {
                    saveProfiles(pm);
                    // 把纠正后的 id 写回当日 key 映射，本次会话后续采样直接沿用，
                    // 也免得下一次日界重连又靠名字去猜。
                    try { rebindTodayKeys(top, ids); } catch (e) {}
                }
            })();
            if (last && last.i && last.t) {
                var lastDay = utcDay(last.t);
                var thisDay = utcDay(now);
                if (thisDay !== lastDay) {
                    // dc: 跨天不再做名字/分数匹配 —— 身份由 profile 统一接续
                    console.log('[WFSim] 跨天：profile 接续，不再重新匹配');
                }
            }
            // ★ 强制 id 唯一：同一 id 不能占两个名次，否则曲线会出现「垂直 + 斜向」锯齿。
            //   出现重复时给后面那位分配新的 id，并把它对应 key 的映射改过来（自愈旧污染）。
            (function () {
                var seenId = {};
                var ksU = null, fixed = 0;
                for (var q = 0; q < ids.length; q++) {
                    if (seenId[ids[q]] == null) { seenId[ids[q]] = 1; continue; }
                    if (!ksU) ksU = loadKeyState(utcDay(now));
                    var nid = ksU.next++;
                    ids[q] = nid;
                    seenId[nid] = 1;
                    if (top[q] && top[q].key != null) ksU.map[String(top[q].key)] = nid;
                    if (top[q] && top[q].profile) { var pmU = loadProfiles(); pmU['p:' + top[q].profile] = nid; saveProfiles(pmU); }
                    fixed++;
                }
                if (ksU) saveKeyState();
                if (fixed) console.warn('[WFSim] 修正重复 id ' + fixed + ' 个（已分配新 id）');
            })();

            entry.i = ids.slice();

            if (last && last.t && utcDay(last.t) !== utcDay(now)) {
                entry.nf = 1;
            }

            // ★ 维护匿名用户备注（重匹配跟踪）
            maintainRemarks(top, ids, now);

            // ★ 记录 id → 用户名，供以后跨天重新匹配使用
            rememberIdNames(top, ids, history);
        }

        history.push(entry);
        saveHistory(history);

        if (curViewT0 != null && curViewT1 != null) {
            viewSpanMs = Math.max(60e3, now - curViewT0);
            followLatest = true;
            viewEndT = null;
        } else {
            followLatest = true;
            viewSpanMs = VIEW_MAX_MS;
            viewEndT = null;
        }

        if (SHOW_PANEL_HERE) render(loadHistory());
        return true;
    }

    function signatureOfPoints(p) {
        var s = '';
        for (var i = 0; i < p.length; i++) s += p[i] + ',';
        return s;
    }

    // 两组分数是否完全相同（null/undefined 视为相等，避免剔除数据后误判）
    function pointsEqual(a, b) {
        if (!a || !b || a.length !== b.length) return false;
        for (var i = 0; i < a.length; i++) {
            var x = a[i], y = b[i];
            if (x == null && y == null) continue;
            if (x !== y) return false;
        }
        return true;
    }

    function arraysEqual(a, b) {
        if (!a && !b) return true;
        if (!a || !b) return false;
        if (a.length !== b.length) return false;
        for (var i = 0; i < a.length; i++) {
            if (a[i] !== b[i]) return false;
        }
        return true;
    }

    function snapshotOnce() {
        if (window.__dcServerMode) {
            // dc: 网页版的历史由服务端给，这里只补「完整榜单」（积分分布 / 区间柱 / 活跃画像要用）
            if (fetching) return Promise.resolve(false);
            fetching = true;
            return fetchTopFull().then(function (fullTop) {
                fetching = false;
                if (fullTop) lastFullLeaderboard = fullTop;
                if (lastRenderHistory && lastRenderHistory.length) render(lastRenderHistory);
                return false;
            }, function () { fetching = false; return false; });
        }
        if (fetching) return Promise.resolve(false);
        fetching = true;

        // 并行拉取：历史记录用 50 人，饼图用完整榜单
        return Promise.all([
            fetchTop(),
            fetchTopFull()
        ]).then(function (results) {
            var top = results[0];
            var fullTop = results[1];

            fetching = false;

            if (fullTop) {
                lastFullLeaderboard = fullTop;
            }

            if (!top) top = scrapeTop();
            if (!top) return false;

            // ★ 这里必须确保 top 里面的名字被正确记录（fullTop 用于补齐周/月榜前 20）
            var changed = record(top, fullTop);
            // ★ 即使这条快照被去重丢弃（分数没变），完整榜单也可能刚到手，
            //   需要重绘一次，否则积分分布图会一直停在"正在获取完整榜单数据"
            if (!changed && fullTop && SHOW_PANEL_HERE) render(loadHistory());
            return changed;
        }).catch(function () {
            fetching = false;
            var top = scrapeTop();
            if (!top) return false;
            return record(top);
        });
    }

    function forceRefresh() {
        fetching = false;
        // ★ 强制带上时间戳绕缓存
        var oldBust = bustCache;
        bustCache = true;

        // 需要稍微延迟一点点，确保 URL 的 timestamp 一定不同
        setTimeout(function() {
            tick();
            // 恢复原来的状态
            bustCache = oldBust;
        }, 50);

        presetToast('正在强制拉取...');
    }

    var pollTimer = null;

    function scheduleNext(delayMs) {
        if (pollTimer) { clearTimeout(pollTimer); pollTimer = null; }

        var d;
        if (delayMs != null) {
            d = delayMs;
        } else if (retryDelay > 0) {
            d = retryDelay;
        } else {
            d = pollMs();
            if (inDenseWindow(Date.now() + d)) {
                d = DENSE_INTERVAL_MS;
            }
        }

        pollTimer = setTimeout(function () {
            pollTimer = null;
            tick();
        }, d);
    }

    function inDenseWindow(ts) {
        var d = new Date(ts);
        var minutes = d.getHours() * 60 + d.getMinutes();
        var target = 8 * 60;
        var lo = target - DENSE_BEFORE_MIN;
        var hi = target + DENSE_AFTER_MIN;
        return minutes >= lo && minutes <= hi;
    }

    function tick() {
        var p;
        try { p = snapshotOnce(); }
        catch (e) { scheduleNext(); return; }
        Promise.resolve(p).then(function () {
            scheduleNext();
        }, function () {
            scheduleNext();
        });
    }

    (function () {
        var ui0 = loadUI() || {};
        if (ui0.bust != null) bustCache = !!ui0.bust;

        if (!SHOW_PANEL_HERE) {
            tick();
            return;
        }

        if (ui0 && ui0.closed) {
            var h0 = loadHistory();
            if (h0.length) lastRenderHistory = h0;
            showReopen();
        } else {
            buildPanel();
// dc: 还原上次手选的视图 / 榜单；没存过就按默认（周榜 / 增速）把按钮态对齐
            (function dcRestoreTabs() {
                var dcU = loadUI() || {};
                var dcScopeWant = dcU.s || scopeMode;
                var dcSb = document.getElementById(PANEL_ID + '-scopebox');
                if (dcScopeWant && dcSb) {
                    var dcBs = dcSb.querySelector('[data-scope="' + dcScopeWant + '"]');
                    if (dcBs && !dcBs.classList.contains('on')) dcBs.click();
                }
                var dcViewWant = dcU.v || viewMode;
                if (dcViewWant) {
                    var dcBv = document.querySelector('#' + PANEL_ID + '-bar [data-view="' + dcViewWant + '"]');
                    if (dcBv && !dcBv.classList.contains('on')) dcBv.click();
                }
            })();
            var h = loadHistory();
            if (h.length) render(h);
        }
        tick();
    })();

    // ================= 数据导出（控制台用） =================
    // 下载一个文本文件
    function downloadText(filename, text, mime) {
        try {
            var blob = new Blob([text], { type: mime || 'text/plain;charset=utf-8' });
            var url = URL.createObjectURL(blob);
            var a = document.createElement('a');
            a.href = url;
            a.download = filename;
            document.body.appendChild(a);
            a.click();
            setTimeout(function () {
                document.body.removeChild(a);
                URL.revokeObjectURL(url);
            }, 1000);
            return true;
        } catch (e) {
            console.error('[WFSim] 下载失败', e);
            return false;
        }
    }
    function tsName() {
        var d = new Date();
        function p(n) { return (n < 10 ? '0' : '') + n; }
        return d.getFullYear() + p(d.getMonth() + 1) + p(d.getDate()) + '-' + p(d.getHours()) + p(d.getMinutes());
    }

    // 相对增速明细：每行 = 某用户某个时刻的 1 小时窗口 分子/分母/占比
    function exportRatioCSV() {
        var history = loadHistory();
        if (history.length < 2) {
            console.warn('[WFSim] 快照不足，无法导出');
            return null;
        }
        var LOOKBACK_MS = 60 * 60 * 1000;
        var people = {};
        history.forEach(function (entry) {
            if (!entry.i) return;
            for (var k = 0; k < entry.p.length && k < entry.i.length; k++) {
                var v = entry.w ? entry.w[k] : null;
                if (v == null) continue;
                var id = entry.i[k];
                if (!people[id]) people[id] = { pts: [], lastRank: k + 1 };
                people[id].pts.push({ t: entry.t, v: v });
                people[id].lastRank = k + 1;
            }
        });
        var ids = Object.keys(people).map(Number);
        rankByCurrentScope(ids, people, history[history.length - 1]);
        ids.sort(function (a, b) { return people[a].lastRank - people[b].lastRank; });
        var lo = Math.min(showFrom, showTo), hi = Math.max(showFrom, showTo);
        ids = ids.filter(function (id) {
            var r = people[id].lastRank;
            return r >= lo && r <= hi;
        });

        var gPre = new Array(history.length).fill(-1);
        var lastG = -1;
        for (var q = 0; q < history.length; q++) {
            if (history[q].g && typeof history[q].g.w === 'number') lastG = q;
            gPre[q] = lastG;
        }

        var lines = ['time,window_start,rank,name,user_id,user_delta,global_delta,ratio_pct,over100'];
        var over = 0, maxRatio = 0, maxInfo = '';
        for (var i = 1; i < history.length; i++) {
            var currT = history[i].t;
            var loIdx = lowerIdxT(history, currT - LOOKBACK_MS);
            if (loIdx >= i) loIdx = i - 1;
            if (loIdx < 0 || i - loIdx < 1) continue;
            var gNowI = gPre[i], gBaseI = gPre[loIdx];
            if (gNowI < 0 || gBaseI < 0 || gNowI <= gBaseI) continue;
            var gDelta = history[gNowI].g.w - history[gBaseI].g.w;
            if (gDelta <= 0) continue;

            for (var a = 0; a < ids.length; a++) {
                var pid = ids[a], arr = people[pid].pts;
                var dsum = 0;
                for (var j = loIdx + 1; j <= i; j++) {
                    var vp = null, vn = null;
                    for (var m = 0; m < arr.length; m++) {
                        if (arr[m].t === history[j - 1].t) vp = arr[m].v;
                        if (arr[m].t === history[j].t) vn = arr[m].v;
                    }
                    if (vp != null && vn != null && vn - vp > 0) dsum += vn - vp;
                }
                if (dsum <= 0) continue;
                var ratio = dsum / gDelta * 100;
                if (ratio > 100) { over++; }
                if (ratio > maxRatio) { maxRatio = ratio; maxInfo = new Date(currT).toLocaleString() + ' 第' + people[pid].lastRank + '名 id=' + pid; }
                lines.push([
                    new Date(currT).toISOString(),
                    new Date(history[gBaseI].t).toISOString(),
                    people[pid].lastRank,
                    '"' + (people[pid].name || '') + '"',
                    pid,
                    Math.round(dsum),
                    Math.round(gDelta),
                    ratio.toFixed(3),
                    ratio > 100 ? 1 : 0
                ].join(','));
            }
        }

        var csv = '\ufeff' + lines.join('\r\n');
        var name = 'wfsim-ratio-' + tsName() + '.csv';
        downloadText(name, csv, 'text/csv;charset=utf-8');
        console.log('[WFSim] 已导出 ' + name + '，共 ' + (lines.length - 1) + ' 行');
        console.log('[WFSim] >100% 的行数: ' + over + '；最大占比 ' + maxRatio.toFixed(2) + '%  ' + maxInfo);
        try { console.log('[WFSim] CSV 内容（可复制）:\n' + csv); } catch (e) {}
        return csv;
    }

    // 原始历史快照 JSON
    // ================= 导入数据 =================
    // 「导出数据」写出的是裸数组 [{t,p,i?,w?,r?,g?,x?,nf?…}]，
    // 这里放宽到裸数组 / {history:[…]} / {h:[…]} 三种外层包装，逐个快照清洗后入库。
    var IMPORT_DLG_ID = PANEL_ID + '-importdlg';
    var IMPORT_KEEP_KEYS = ['i', 'w', 'r', 'g', 'x', 'xw', 'xr', 'nf'];

    function sanitizeImportList(raw) {
        var arr = null;
        if (Array.isArray(raw)) arr = raw;
        else if (raw && Array.isArray(raw.history)) arr = raw.history;
        else if (raw && Array.isArray(raw.h)) arr = raw.h;
        if (!arr) return null;

        var out = [];
        for (var i = 0; i < arr.length; i++) {
            var e = arr[i];
            if (!validEntry(e)) continue;
            var o = { t: e.t };
            if (Array.isArray(e.p)) o.p = e.p;
            else o.p = e.snap.map(function (r) { return r ? r.pts : null; });
            for (var k = 0; k < IMPORT_KEEP_KEYS.length; k++) {
                var key = IMPORT_KEEP_KEYS[k];
                if (e[key] !== undefined && e[key] !== null) o[key] = e[key];
            }
            out.push(o);
        }
        out.sort(function (a, b) { return a.t - b.t; });
        // 同一时刻只留一条（后出现的赢）
        var dedup = [];
        for (var j = 0; j < out.length; j++) {
            if (dedup.length && dedup[dedup.length - 1].t === out[j].t) dedup[dedup.length - 1] = out[j];
            else dedup.push(out[j]);
        }
        return dedup;
    }

    function closeImportDialog() {
        var el = document.getElementById(IMPORT_DLG_ID);
        if (el && el.parentNode) el.parentNode.removeChild(el);
    }

    // 导出文件除 history 外还带两张表：
    //   names = id → 用户名（跨天重新匹配的唯一依据，缺了就会张冠李戴）
    //   keys  = 当日「站点 key → 内部 id」映射（只在同一天有效，隔天自动作废）
    function importExtras(raw) {
        var out = { names: {}, keys: null, profiles: {} };
        if (!raw || Array.isArray(raw)) return out;

        var nm = raw.names || raw.idNames || raw.nameMap;
        if (nm && typeof nm === 'object') {
            for (var k in nm) {
                if (!Object.prototype.hasOwnProperty.call(nm, k)) continue;
                if (typeof nm[k] === 'string' && nm[k]) out.names[k] = nm[k];
            }
        }
        var pm = raw.profiles || raw.profileMap;
        if (pm && typeof pm === 'object') {
            for (var pk in pm) {
                if (!Object.prototype.hasOwnProperty.call(pm, pk)) continue;
                if (typeof pm[pk] === 'number') out.profiles[pk] = pm[pk];
            }
        }
        var ks = raw.keys || raw.keyState;
        if (ks && typeof ks === 'object' && ks.map && typeof ks.map === 'object') {
            out.keys = { day: String(ks.day || ''), next: ks.next | 0, map: {} };
            for (var k2 in ks.map) {
                if (!Object.prototype.hasOwnProperty.call(ks.map, k2)) continue;
                var v2 = ks.map[k2];
                if (typeof v2 === 'number') out.keys.map[k2] = v2;
            }
        }
        return out;
    }

    function applyImportExtras(extras) {
        var res = { names: 0, keys: 0, profiles: 0, keysSkipped: false };
        if (!extras) return res;

        var nKeys = Object.keys(extras.names);
        if (nKeys.length) {
            var m = loadIdNames();
            for (var i = 0; i < nKeys.length; i++) {
                var id = nKeys[i], nm = extras.names[id];
                if (m[id] !== nm) { m[id] = nm; res.names++; }
            }
            saveIdNames(m);
        }

        if (extras.profiles) {
            var pk2 = Object.keys(extras.profiles);
            if (pk2.length) {
                var pmL = loadProfiles();
                for (var pi = 0; pi < pk2.length; pi++) {
                    // 本地已经认领过的 profile 不覆盖（和「不改已认领的人」同一条底线）
                    if (typeof pmL[pk2[pi]] === 'number') continue;
                    pmL[pk2[pi]] = extras.profiles[pk2[pi]];
                    res.profiles++;
                }
                if (res.profiles) saveProfiles(pmL);
            }
        }

        if (extras.keys) {
            var kk = Object.keys(extras.keys.map);
            if (kk.length) {
                var today = utcDay(Date.now());
                if (extras.keys.day && extras.keys.day === today) {
                    var ks = loadKeyState(today);
                    if (ks.day === today) {
                        var maxId = -1;
                        for (var j = 0; j < kk.length; j++) {
                            var key = kk[j], idv = extras.keys.map[key];
                            if (ks.map[key] !== idv) { ks.map[key] = idv; res.keys++; }
                            if (idv > maxId) maxId = idv;
                        }
                        // next 是「下一个新 key 用的 id」，必须越过导入里出现过的最大 id
                        if (maxId + 1 > ks.next) ks.next = maxId + 1;
                        if (res.keys) saveKeyState();
                    }
                } else {
                    res.keysSkipped = true;    // 不是今天的 key 表，merge 会制造错配
                }
            }
        }
        return res;
    }

    function applyImport(list, mode, extras) {
        var base = (mode === 'replace') ? [] : (loadHistory() || []);
        // ★ dc: 两边的 id 各自分配，合并前先对齐（规则同服务端 planImportIdRemap）
        (function () {
            if (mode === 'replace' || !base.length) return;
            var srcNames = (extras && extras.names) || {};
            var localNames = loadIdNames() || {};
            var used = {}, bi, bk, k2;
            for (bi = 0; bi < base.length; bi++) {
                var bIds = base[bi].i;
                if (!bIds) continue;
                for (bk = 0; bk < bIds.length; bk++) used[bIds[bk]] = 1;
            }
            var byName = {}, nid;
            for (nid in localNames) {
                if (!Object.prototype.hasOwnProperty.call(localNames, nid)) continue;
                var ln = localNames[nid];
                if (!ln || /^匿名/.test(ln)) continue;
                ln = String(ln).trim();
                if (!ln) continue;
                if (!byName[ln]) byName[ln] = [];
                byName[ln].push(Number(nid));
            }
            var remap = {}, moved = 0, ksR = null, nextId = -1;
            for (var li = 0; li < list.length; li++) {
                var ids = list[li].i;
                if (!ids) continue;
                for (k2 = 0; k2 < ids.length; k2++) {
                    var id = ids[k2];
                    if (remap[id] != null) { ids[k2] = remap[id]; continue; }
                    var nm2 = srcNames[id];
                    var cand = (nm2 && !/^匿名/.test(nm2)) ? (byName[String(nm2).trim()] || []) : [];
                    if (cand.length === 1 && cand[0] !== id) { remap[id] = cand[0]; ids[k2] = cand[0]; moved++; continue; }
                    if (!used[id]) continue;
                    var cur = localNames[id];
                    if (cur && nm2 && cur === nm2) continue;
                    if (!ksR) { ksR = loadKeyState(utcDay(Date.now())); nextId = ksR.next; }
                    remap[id] = nextId; ids[k2] = nextId; nextId++; moved++;
                }
            }
            if (ksR) { ksR.next = Math.max(ksR.next, nextId); saveKeyState(); }
            if (moved) console.log('[WFSim] 导入时重排 id ' + moved + ' 个（避免撞号）');
        })();
        var map = {}, i, k;
        for (i = 0; i < base.length; i++) map[base[i].t] = base[i];
        var added = 0;
        for (i = 0; i < list.length; i++) {
            if (!map[list[i].t]) added++;
            map[list[i].t] = list[i];          // 同刻以导入的为准
        }
        var merged = [];
        for (k in map) {
            if (Object.prototype.hasOwnProperty.call(map, k)) merged.push(map[k]);
        }
        merged.sort(function (a, b) { return a.t - b.t; });
        if (!merged.length) { closeImportDialog(); presetToast('没有可写入的数据'); return; }

        saveHistory(merged);
        var ex = applyImportExtras(extras);
        closeImportDialog();
        var extraTxt = '';
        if (ex.names) extraTxt += '，名字映射 +' + ex.names;
        if (ex.keys) extraTxt += '，当日映射 +' + ex.keys;
        if (ex.keysSkipped) extraTxt += '，当日映射已过期跳过';
        presetToast(mode === 'replace'
            ? ('已覆盖为 ' + merged.length + ' 条快照' + extraTxt)
            : ('已合并：共 ' + merged.length + ' 条，新增 ' + added + ' 条' + extraTxt));
        tick();
        scheduleNext(pollMs());
    }

    function showImportDialog(list, fileName, fileSize, extras) {
        closeImportDialog();
        extras = extras || { names: {}, keys: null };
        var cur = loadHistory() || [];
        var t0 = list[0].t, t1 = list[list.length - 1].t;
        var maxP = 0;
        for (var i = 0; i < list.length; i++) {
            if (list[i].p && list[i].p.length > maxP) maxP = list[i].p.length;
        }
        var spanDays = ((t1 - t0) / 86400000);
        var nName = Object.keys(extras.names).length;
        var nKey = extras.keys ? Object.keys(extras.keys.map).length : 0;
        var keyTxt;
        if (!nKey) keyTxt = '无';
        else if (extras.keys.day === utcDay(Date.now())) keyTxt = nKey + ' 条（今天，可合并）';
        else keyTxt = nKey + ' 条（' + (extras.keys.day || '未知日期') + '，已过期，跳过）';
        var rows = [
            ['文件', fileName + '（' + (fileSize / 1024).toFixed(0) + ' KB）'],
            ['快照', list.length + ' 条'],
            ['时间', fmtDayTime(t0) + ' → ' + fmtDayTime(t1)],
            ['跨度', (spanDays >= 1 ? spanDays.toFixed(1) + ' 天' : ((t1 - t0) / 3600000).toFixed(1) + ' 小时')],
            ['人数', '单条最多 ' + maxP + ' 人'],
            ['名字映射', nName ? nName + ' 条（id → 用户名）' : '无'],
            ['当日映射', keyTxt],
            ['现有', cur.length + ' 条快照']
        ];

        var dlg = document.createElement('div');
        dlg.id = IMPORT_DLG_ID;
        dlg.style.cssText = 'position:fixed;left:50%;top:50%;transform:translate(-50%,-50%);' +
            'width:352px;padding:12px 14px 10px;background:var(--panel3,#1b1710);border:1px solid var(--line-strong,#2c323d);' +
            'border-radius:8px;box-shadow:0 10px 30px rgba(0,0,0,.6);z-index:100003;' +
            'font:11px/1.6 system-ui,sans-serif;color:var(--text-2,#a6adbb);user-select:none;';

        var html = '<div style="font-size:12px;color:var(--text,#e8eaee);margin-bottom:8px;">导入历史数据</div>';
        for (var r = 0; r < rows.length; r++) {
            html += '<div style="display:flex;gap:8px;white-space:nowrap;">' +
                '<span style="color:var(--muted,#8b93a3);flex:0 0 42px;">' + rows[r][0] + '</span>' +
                '<span style="flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;' +
                'white-space:nowrap;text-align:right;">' + rows[r][1] + '</span></div>';
        }
        html += '<div id="' + IMPORT_DLG_ID + '-msg" style="margin-top:8px;color:var(--muted,#8b93a3);' +
            'font-size:10px;line-height:1.5;">合并 = 历史按时间合并（同一时刻以导入的为准）；' +
            '覆盖 = 丢弃现有历史，只留这份文件。两种方式都会把「id → 用户名」映射并进来；' +
            '当日映射只有文件日期是今天时才合并（站点 key 每天重分配，旧表合并会错配）。</div>' +
            '<div style="display:flex;gap:8px;justify-content:flex-end;margin-top:10px;"></div>';
        dlg.innerHTML = html;

        var btnRow = dlg.lastChild;
        function mkDlgBtn(text, primary) {
            var b = document.createElement('button');
            b.textContent = text;
            b.style.cssText = 'padding:3px 10px;font:11px system-ui,sans-serif;border-radius:4px;' +
                'cursor:pointer;background:' + (primary ? 'var(--hover,#2a2318)' : 'var(--card-2,#221c12)') + ';' +
                'border:1px solid ' + (primary ? 'var(--accent,#4a9eff)' : 'var(--line-strong,#2c323d)') + ';' +
                'color:' + (primary ? 'var(--text,#e8eaee)' : 'var(--text-2,#a6adbb)') + ';';
            return b;
        }
        var btnMerge = mkDlgBtn('合并导入', true);
        var btnReplace = mkDlgBtn('覆盖导入', false);
        var btnCancel = mkDlgBtn('取消', false);
        btnMerge.addEventListener('click', function () { applyImport(list, 'merge', extras); });
        btnReplace.addEventListener('click', function () {
            if (!confirm('覆盖导入会丢弃现有的 ' + cur.length + ' 条快照（名字映射会保留并合并），确定继续？')) return;
            applyImport(list, 'replace', extras);
        });
        btnCancel.addEventListener('click', closeImportDialog);
        btnRow.appendChild(btnMerge);
        btnRow.appendChild(btnReplace);
        btnRow.appendChild(btnCancel);

        document.body.appendChild(dlg);
    }

    function pickHistoryFile() {
        var inp = document.createElement('input');
        inp.type = 'file';
        inp.accept = '.json,application/json';
        inp.style.cssText = 'position:fixed;left:-9999px;top:0;';
        function clean() {
            if (inp.parentNode) inp.parentNode.removeChild(inp);
        }
        inp.addEventListener('change', function () {
            var f = inp.files && inp.files[0];
            if (!f) { clean(); return; }
            var rd = new FileReader();
            rd.onload = function () {
                var list = null, extras = null, err = '';
                try {
                    var json = JSON.parse(String(rd.result || ''));
                    list = sanitizeImportList(json);
                    extras = importExtras(json);
                } catch (e) {
                    err = (e && e.message) ? e.message : '解析失败';
                }
                clean();
                if (err) { presetToast('导入失败：' + err); return; }
                if (!list || !list.length) { presetToast('导入失败：文件里没有可用的快照'); return; }
                showImportDialog(list, f.name, f.size, extras);
            };
            rd.onerror = function () { clean(); presetToast('导入失败：文件读取错误'); };
            rd.readAsText(f, 'utf-8');
        });
        document.body.appendChild(inp);
        inp.click();
    }

    function exportHistoryJSON() {
        var h = loadHistory();
        var names = loadIdNames();
        var profiles = loadProfiles();
        var today = utcDay(Date.now());
        var ks = loadKeyState(today);
        var nName = Object.keys(names).length;
        var nKey = (ks.day === today) ? Object.keys(ks.map).length : 0;

        var payload = {
            v: 2,
            exported: new Date().toISOString(),
            history: h,
            names: names,
            profiles: profiles
        };
        if (nKey) payload.keys = { day: today, next: ks.next, map: ks.map };

        var json = JSON.stringify(payload);
        var name = 'wfsim-history-' + tsName() + '.json';
        downloadText(name, json, 'application/json;charset=utf-8');
        console.log('[WFSim] 已导出 ' + name + '，' + h.length + ' 条快照，' +
            nName + ' 条名字映射，' + nKey + ' 条当日映射，' + (json.length / 1024).toFixed(0) + ' KB');
        return json;
    }

    // ★ 存储占用体检：逐条列出脚本用到的 localStorage 键的真实大小
    //   Chrome 的配额按 UTF-16 计：字节数 = (键长 + 值长) × 2
    function storageInfo() {
        var keys = (function () {
            var out = [];
            try { out = Object.keys(localStorage); } catch (e) { out = []; }
            return out.filter(function (k) { return k.indexOf('wfsim') === 0; });
        })();

        var rows = [], totalBytes = 0, totalChars = 0;
        keys.forEach(function (k) {
            var v = '';
            try { v = localStorage.getItem(k) || ''; } catch (e) { v = ''; }
            var bytes = (k.length + v.length) * 2;
            totalBytes += bytes;
            totalChars += v.length;
            rows.push({ key: k, chars: v.length, bytes: bytes });
        });
        rows.sort(function (a, b) { return b.bytes - a.bytes; });

        var QUOTA = 5 * 1024 * 1024;   // Chrome 每源约 5MB（按 UTF-16 字节计）
        console.log('%c[WFSim] localStorage 占用', 'color:var(--accent,#4a9eff);font-weight:600');
        rows.forEach(function (r) {
            console.log('  ' + r.key.padEnd(30) +
                String((r.bytes / 1024).toFixed(1)).padStart(9) + ' KB  (' +
                r.chars.toLocaleString() + ' 字符)' +
                '  ' + (r.bytes / QUOTA * 100).toFixed(1) + '% 配额');
        });
        console.log('%c  合计 ' + (totalBytes / 1024).toFixed(1) + ' KB / ' +
            (totalBytes / QUOTA * 100).toFixed(1) + '% 配额' +
            '（' + (totalChars).toLocaleString() + ' 字符 × 2 字节）',
            'color:var(--accent,#4a9eff)');

        // 导出文件大小 vs 实存大小
        try {
            var exported = JSON.stringify(loadHistory());
            var raw = localStorage.getItem(STORE_KEY) || '';
            console.log('  历史键实存: ' + raw.length.toLocaleString() + ' 字符（' +
                (raw.length * 2 / 1024).toFixed(1) + ' KB 配额占用）');
            console.log('  导出 JSON : ' + exported.length.toLocaleString() + ' 字符（UTF-8 下载后约 ' +
                (new Blob([exported]).size / 1024).toFixed(1) + ' KB）');
            console.log('  差值      : ' + (raw.length - exported.length).toLocaleString() +
                ' 字符（导出经过字段白名单过滤，会略小）');

            // 还能存多少条
            var h = loadHistory();
            if (h.length) {
                var perSnap = raw.length / h.length;      // 每条快照平均字符
                var quotaChars = QUOTA / 2;               // 5MB 按 UTF-16 折成字符数
                var roomChars = Math.max(0, quotaChars - totalChars);
                var more = Math.floor(roomChars / perSnap);
                console.log('  每条快照约 ' + Math.round(perSnap) + ' 字符（当前 ' + h.length + ' 条）；' +
                    '按 5MB 配额估算还能再存约 ' + more.toLocaleString() + ' 条');
            }
        } catch (e) {
            console.warn('[WFSim] 无法比较导出大小', e);
        }
        return rows;
    }

    // 挂到 window，控制台可直接调用
    window.wfsimExportRatio = exportRatioCSV;
    window.wfsimExportHistory = exportHistoryJSON;
    window.wfsimHistory = function () { return loadHistory(); };
    window.wfsimStorage = storageInfo;

    // ★ dc: 一次性设置视图/榜单/名次范围/时间窗（截图与自动化用）
    //   opts = { view, scope, from, to, spanHours, useLeftMark }
    //   spanHours 不给 → 保持记录点（图表左界）那套默认窗口
    // dc: 服务端模式的重绘入口（shim 拉到新快照后调用，避免浏览器自己重复采样）
    window.__dcReload = function () {
        // ★ 服务端刚把新历史写进 localStorage；清掉脚本缓存，否则 render 还是旧数据
        memHistory = null;
        render(loadHistory());
    };

    console.log('%c[WFSim] 数据导出：wfsimExportRatio() 相对增速 CSV；wfsimExportHistory() 原始快照 JSON；wfsimHistory() 历史数组；wfsimStorage() 查看存储占用',
        'color:var(--accent,#4a9eff)');

    // dc: 引擎更新事件（服务端每 5 分钟检查一次；这里 10 分钟拉一次足够）
    setTimeout(loadEngineEvents, 1500);
    setInterval(loadEngineEvents, 10 * 60e3);

    // ================= dc: 引擎更新展示模式（每用户可配置） =================
    // band = 按当时引擎类型着色的浅色背景铺满到下一次更新；fade = 事件后一小段向右渐隐；line = 原来的竖虚线；off = 关闭
    var ENGINE_STYLE_KEY = 'wfsim-hist-engine-style-v1';
    var ENGINE_STYLE_OPTIONS = [
        { key: 'band', label: '类型背景' },
        { key: 'fade', label: '渐隐矩形' },
        { key: 'line', label: '竖线' },
        { key: 'off', label: '关闭' }
    ];
    var engineStyle = 'band';
    try {
        var es0 = localStorage.getItem(ENGINE_STYLE_KEY);
        for (var es1 = 0; es1 < ENGINE_STYLE_OPTIONS.length; es1++) {
            if (ENGINE_STYLE_OPTIONS[es1].key === es0) engineStyle = es0;
        }
    } catch (e) { /* ignore */ }
    var engineStyleMi = null;

    function engineStyleLabel(key) {
        for (var i = 0; i < ENGINE_STYLE_OPTIONS.length; i++) {
            if (ENGINE_STYLE_OPTIONS[i].key === key) return ENGINE_STYLE_OPTIONS[i].label;
        }
        return '类型背景';
    }
    function engineKindText(kind) {
        return kind === 'native' ? 'AVX2' : '官方';
    }
    function engineKindColor(kind, alpha) {
        return dcRgba(kind === 'native' ? 'engine-native' : 'engine-upstream', alpha);
    }
    function refreshEngineStyleMenu() {
        if (!engineStyleMi) return;
        engineStyleMi.textContent = '引擎标记:' + engineStyleLabel(engineStyle);
        engineStyleMi.style.color = engineStyle === 'off' ? 'var(--muted,#8b93a3)' : 'var(--text,#e8eaee)';
    }
    function setEngineStyle(key, persist) {
        var valid = false;
        for (var vi = 0; vi < ENGINE_STYLE_OPTIONS.length; vi++) {
            if (ENGINE_STYLE_OPTIONS[vi].key === key) { valid = true; break; }
        }
        engineStyle = valid ? key : 'band';
        if (persist) {
            try { localStorage.setItem(ENGINE_STYLE_KEY, engineStyle); } catch (e) {}
        }
        refreshEngineStyleMenu();
        if (lastRenderHistory && lastRenderHistory.length) render(lastRenderHistory);
    }

    function drawEngineLegend(ctx, padL, padT, plotW, style) {
        // 放在绘图区上方，和左侧增速最大值同一行；x 坐标保持不变
        var x = padL + 8, y = Math.max(8, padT - 12);
        ctx.save();
        ctx.font = '8.5px system-ui, sans-serif';
        ctx.textBaseline = 'middle';
        ctx.textAlign = 'left';
        function label(kind, lx, text) {
            ctx.fillStyle = engineKindColor(kind, 0.72);
            ctx.fillText(text, lx, y);
        }
        var desc = '';
        if (style === 'band' || style === 'fade') {
            ctx.fillStyle = engineKindColor('native', 0.55);
            ctx.fillRect(x, y - 4, 8, 8);
            label('native', x + 12, 'AVX2');
            ctx.fillStyle = engineKindColor('upstream', 0.55);
            ctx.fillRect(x + 48, y - 4, 8, 8);
            label('upstream', x + 60, '官方');
            desc = style === 'band'
                ? '背景颜色指示当时生效的引擎'
                : '色带颜色指示当时生效的引擎';
        } else if (style === 'line') {
            ctx.strokeStyle = engineKindColor('native', 0.8);
            ctx.setLineDash([2, 3]);
            ctx.beginPath(); ctx.moveTo(x, y - 4); ctx.lineTo(x, y + 4); ctx.stroke();
            ctx.setLineDash([]);
            label('native', x + 6, 'AVX2');
            ctx.strokeStyle = engineKindColor('upstream', 0.9);
            ctx.setLineDash([5, 3]);
            ctx.beginPath(); ctx.moveTo(x + 46, y - 4); ctx.lineTo(x + 46, y + 4); ctx.stroke();
            ctx.setLineDash([]);
            label('upstream', x + 52, '官方');
            desc = '虚线颜色指示当时生效的引擎';
        }
        if (desc) {
            ctx.font = '8px system-ui, sans-serif';
            ctx.fillStyle = dcCv('gray-80');
            ctx.fillText(desc, x + (style === 'line' ? 78 : 84), y);
        }
        ctx.restore();
    }

    function drawEngineStatus(ctx, padL, padT, plotW, style) {
        if (style === 'off' || !engineInfo) return;
        var kind = null;
        if (engineInfo.fallback) kind = 'upstream';
        else if (engineInfo.native && engineInfo.upstream && engineInfo.native.engine === engineInfo.upstream.engine) kind = 'native';
        else if (engineInfo.upstream && !engineInfo.native) kind = 'upstream';
        if (!kind) return;
        var text = kind === 'upstream' ? '当前引擎：官方' : '当前引擎：AVX2';
        ctx.save();
        ctx.font = '9px system-ui, sans-serif';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';
        var y = Math.max(8, padT - 12);
        ctx.fillStyle = engineKindColor(kind, 0.95);
        ctx.fillText(text, padL + plotW - 4, y);
        ctx.restore();
    }

    function drawEngineBandFill(ctx, x1, x2, padT, plotH, kind) {
        var w = Math.max(0, x2 - x1);
        if (!(w > 0.5)) return;
        // 蓝=AVX2，橙=官方；没有官方记录时整段就是蓝色
        ctx.fillStyle = engineKindColor(kind, 0.055);
        ctx.fillRect(x1, padT, w, plotH);
    }

    function drawEngineBands(ctx, padL, padT, plotW, plotH, xAt, t0, t1) {
        var evs = engineEvents.slice().sort(function (a, b) { return a.t - b.t; });
        if (!evs.length) return;
        ctx.save();
        ctx.beginPath();
        ctx.rect(padL, padT, plotW, plotH);
        ctx.clip();
        var cur = t0;
        // 颜色只由“当时生效的引擎类型”决定：蓝=AVX2，橙=官方
        var kind = evs.length ? (evs[0].kind || 'native') : 'native';
        for (var i = 0; i < evs.length; i++) {
            if (evs[i].t <= t0) kind = evs[i].kind || 'native';
            else break;
        }
        for (var j = 0; j < evs.length; j++) {
            var ev = evs[j];
            var at = Math.max(t0, ev.t);
            if (at > cur) drawEngineBandFill(ctx, xAt(cur), xAt(at), padT, plotH, kind);
            cur = Math.max(cur, at);
            kind = ev.kind || 'native';
        }
        if (cur < t1) drawEngineBandFill(ctx, xAt(cur), xAt(t1), padT, plotH, kind);
        ctx.restore();
    }

    function drawEngineFade(ctx, padL, padT, plotW, plotH, xAt, t0, t1) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(padL, padT, plotW, plotH);
        ctx.clip();
        for (var i = 0; i < engineEvents.length; i++) {
            var ev = engineEvents[i];
            var tt = Number(ev && ev.t);
            if (!isFinite(tt) || tt < t0 || tt > t1) continue;
            var x = xAt(tt);
            if (!isFinite(x) || x < padL - 1 || x > padL + plotW + 1) continue;
            var w = Math.min(64, padL + plotW - x);
            if (w <= 0) continue;
            // 铺满整个绘图高度，颜色比之前更淡，向右渐隐
            var g = ctx.createLinearGradient(x, 0, x + w, 0);
            g.addColorStop(0, engineKindColor(ev.kind, 0.045));
            g.addColorStop(1, engineKindColor(ev.kind, 0));
            ctx.fillStyle = g;
            ctx.fillRect(x, padT, w, plotH);
        }
        ctx.restore();
    }

    function drawEngineTypeLabels(ctx, padL, padT, plotW, xAt, t0, t1, style) {
        var evs = engineEvents.slice().sort(function (a, b) { return a.t - b.t; });
        if (!evs.length) return;
        ctx.save();
        ctx.font = '8px system-ui, sans-serif';
        ctx.textAlign = 'left';
        ctx.textBaseline = 'top';
        // 放在图例下方，避免和左上角图例重叠；AVX2 上移，夹在“近一小时放大”和“官方”之间
        var lastKind = null;
        var first = true;
        function drawAt(kind, x) {
            var lx = Math.max(padL + 2, Math.min(x + 2, padL + plotW - 20));
            var labelY = padT + (kind === 'native' ? 20 : 30);
            ctx.fillStyle = engineKindColor(kind, 0.82);
            if (style === 'line') {
                ctx.save();
                ctx.translate(lx + 4, labelY);
                ctx.rotate(Math.PI / 2);
                ctx.fillText(engineKindText(kind), 0, 0);
                ctx.restore();
            } else {
                ctx.fillText(engineKindText(kind), lx, labelY);
            }
        }
        // 三种模式一致：选区左端已经落在某个引擎区间内时，先标当前生效的引擎
        var kindStart = null;
        for (var s = 0; s < evs.length; s++) {
            if (Number(evs[s].t) <= t0) kindStart = evs[s].kind || 'native';
            else break;
        }
        // 选区左端已经在某个引擎区间里才在左端标；否则等第一个可见事件
        if (kindStart) {
            drawAt(kindStart, padL + 2);
            lastKind = kindStart;
            first = false;
        }
        for (var i = 0; i < evs.length; i++) {
            var ev = evs[i];
            var tt = Number(ev && ev.t);
            if (!isFinite(tt) || tt < t0 || tt > t1) continue;
            var x = xAt(tt);
            if (!isFinite(x) || x < padL - 1 || x > padL + plotW + 1) continue;
            var kind = ev.kind || 'native';
            // 和上一个引擎相同就不重复标；但选区里第一个可见范围一定标
            if (!first && kind === lastKind) continue;
            drawAt(kind, x);
            lastKind = kind;
            first = false;
        }
        ctx.restore();
    }

    function drawEngineMarksV2(ctx, padL, padT, plotW, plotH, xAt, t0, t1) {
        if (engineStyle === 'off' || !engineEvents || !engineEvents.length) return;
        if (engineStyle === 'band') {
            drawEngineBands(ctx, padL, padT, plotW, plotH, xAt, t0, t1);
            drawEngineTypeLabels(ctx, padL, padT, plotW, xAt, t0, t1, 'band');
        } else if (engineStyle === 'fade') {
            drawEngineFade(ctx, padL, padT, plotW, plotH, xAt, t0, t1);
            drawEngineTypeLabels(ctx, padL, padT, plotW, xAt, t0, t1, 'fade');
        } else {
            // line：保留原来的竖虚线，文字统一成 AVX2 / 官方
            for (var i = 0; i < engineEvents.length; i++) {
                var ev = engineEvents[i];
                var tt = Number(ev && ev.t);
                if (!isFinite(tt) || tt < t0 || tt > t1) continue;
                var x = xAt(tt);
                if (!isFinite(x) || x < padL - 1 || x > padL + plotW + 1) continue;
                var native = ev.kind === 'native';
                var color = native ? engineKindColor('native', 0.78) : engineKindColor('upstream', 0.88);
                ctx.save();
                ctx.strokeStyle = color;
                ctx.lineWidth = 1;
                ctx.setLineDash(native ? [2, 3] : [5, 3]);
                ctx.beginPath();
                ctx.moveTo(x, padT + 3);
                ctx.lineTo(x, padT + plotH - 2);
                ctx.stroke();
                ctx.setLineDash([]);
                ctx.fillStyle = color;
                ctx.beginPath();
                ctx.moveTo(x - 3, padT);
                ctx.lineTo(x + 3, padT);
                ctx.lineTo(x, padT + 5);
                ctx.fill();
                ctx.restore();
            }
            drawEngineTypeLabels(ctx, padL, padT, plotW, xAt, t0, t1, 'line');
        }
        drawEngineLegend(ctx, padL, padT, plotW, engineStyle);
        drawEngineStatus(ctx, padL, padT, plotW, engineStyle);
    }
    drawEngineMarks = drawEngineMarksV2;

    engineStatusText = function () {
        if (!engineInfo) return '';
        var up = engineInfo.upstream ? String(engineInfo.upstream.engine || '').slice(0, 4) : '';
        var nat = engineInfo.native ? String(engineInfo.native.engine || '').slice(0, 4) : '';
        if (engineInfo.fallback) return '引擎 ' + (up || '?') + ' · 官方回退';
        if (nat) return '引擎 ' + nat + ' · AVX2 就绪';
        return up ? '引擎 ' + up + ' · 官方' : '';
    };

    function installEngineStyleMenu() {
        var menu = document.getElementById(PANEL_ID + '-datamenu');
        if (!menu || menu.querySelector('[data-mi="enginestyle"]')) return;
        var item = document.createElement('div');
        item.className = PANEL_ID + '-mi';
        item.setAttribute('data-mi', 'enginestyle');
        item.style.cssText = 'padding:4px 8px;border-radius:4px;cursor:pointer;color:var(--text,#e8eaee);white-space:nowrap;user-select:none;';
        item.title = '点击切换：类型背景 / 渐隐矩形 / 竖线 / 关闭';
        item.addEventListener('mouseenter', function () { item.style.background = 'var(--hover,#262b35)'; });
        item.addEventListener('mouseleave', function () { item.style.background = 'transparent'; });
        item.addEventListener('click', function (ev) {
            ev.stopPropagation();
            var cur = 0;
            for (var i = 0; i < ENGINE_STYLE_OPTIONS.length; i++) {
                if (ENGINE_STYLE_OPTIONS[i].key === engineStyle) cur = i;
            }
            setEngineStyle(ENGINE_STYLE_OPTIONS[(cur + 1) % ENGINE_STYLE_OPTIONS.length].key, true);
        });
        menu.appendChild(item);
        engineStyleMi = item;
        refreshEngineStyleMenu();
    }
    setTimeout(installEngineStyleMenu, 0);
    setTimeout(installEngineStyleMenu, 800);
    setInterval(installEngineStyleMenu, 1500);
    if (lastRenderHistory && lastRenderHistory.length) render(lastRenderHistory);

    var rz;
    window.addEventListener('resize', function () {
        clearTimeout(rz);
        rz = setTimeout(function () {
            var cv = document.getElementById(PANEL_ID + '-canvas');
            if (cv) drawChart(cv, lastRenderHistory);
        }, 150);
    });
})();
