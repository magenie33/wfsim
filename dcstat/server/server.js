'use strict';
/**
 * WFSim 贡献者积分统计 —— 只读 HTTP 服务
 *
 * 只提供 GET 接口和静态页面；任何会改数据的动作都在本机用 tools/dc.js 完成
 * （导入 / 清空 / 记录点 / 纵轴分界 / 强制采样），所以对外端口不需要写权限。
 *
 * 运行：node server.js [--config path/to/config.json]
 * 上游 demo：config.json 里 "demo": true 或 DC_DEMO=1 —— 只发随仓库附带的样本，不碰上游、不写盘。
 * 配置字段见 config.js 的 DEFAULTS 与 config.example.json。
 */

const http = require('http');
const fs = require('fs');
const path = require('path');
const { loadConfig } = require('./config');
const core = require('./core');

const argv = process.argv.slice(2);
const configArg = (() => {
    for (let i = 0; i < argv.length; i++) if (argv[i] === '--config' && argv[i + 1]) return path.resolve(argv[i + 1]);
    return null;
})();

const cfg = loadConfig(Object.assign({}, process.env, configArg ? { DC_CONFIG: configArg } : {}), argv);
core.configure(cfg);
core.loadState();

const JSON_TYPE = 'application/json; charset=utf-8';
const LOCK_FILE = cfg.dataFile + '.lock';

function originAllowed(req) {
    const origin = req.headers.origin;
    if (!origin) return null;
    return cfg.allowOrigins.indexOf(origin) >= 0 ? origin : null;
}

function sendJson(req, res, code, obj, headers = {}) {
    const body = Buffer.from(JSON.stringify(obj), 'utf8');
    const h = Object.assign({
        'Content-Type': JSON_TYPE,
        'Content-Length': body.length,
        'Cache-Control': 'no-store',
        'Vary': 'Origin',
        'Access-Control-Allow-Methods': 'GET, HEAD, OPTIONS'
    }, headers);
    const origin = originAllowed(req);
    if (origin) h['Access-Control-Allow-Origin'] = origin;
    res.writeHead(code, h);
    res.end(body);
}

function sendMethodNotAllowed(req, res) {
    sendJson(req, res, 405, {
        ok: false,
        error: 'read-only service: writes run locally through server/tools/dc.js'
    }, { 'Allow': 'GET, HEAD, OPTIONS' });
}

/** 上游多久没成功刷新就按「数据源失联」处理：至少 2 小时，或两个采样间隔 */
function feedStale() {
    if (cfg.demo) return false;
    return core.feedStale();
}

function metaPayload(req) {
    const state = core.state;
    const es = state.entries;
    return {
        ok: true,
        readOnly: true,
        demo: !!cfg.demo,
        count: es.length,
        first: es.length ? es[0].t : null,
        last: es.length ? es[es.length - 1].t : null,
        sampleMs: cfg.sampleMs,
        retentionDays: core.keepDays(),
        lastSampleAt: state.lastSampleAt || null,
        lastAttemptAt: core.lastAttempt(),
        upstreamAt: state.upstreamAt,
        upstreamDay: state.upstreamDay,
        lastError: state.lastError,
        stale: feedStale(),
        nextSampleAt: state.lastSampleAt ? state.lastSampleAt + cfg.sampleMs : null,
        serverTime: Date.now()
    };
}

const MIME = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'application/javascript; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.json': 'application/json; charset=utf-8',
    '.png': 'image/png',
    '.svg': 'image/svg+xml',
    '.ico': 'image/x-icon'
};

function sendStatic(req, res, url) {
    let rel;
    try {
        rel = decodeURIComponent(url || '/');
    } catch (e) {
        res.writeHead(400, { 'Content-Type': 'text/plain; charset=utf-8' });
        return res.end('bad request');
    }
    if (rel === '/' || rel === '') rel = '/index.html';
    const file = path.resolve(cfg.siteDir, '.' + rel);
    const relPath = path.relative(cfg.siteDir, file);
    if (!relPath || relPath.startsWith('..') || path.isAbsolute(relPath)) {
        res.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
        return res.end('forbidden');
    }
    fs.readFile(file, (err, buf) => {
        if (err) { res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' }); return res.end('404'); }
        res.writeHead(200, { 'Content-Type': MIME[path.extname(file).toLowerCase()] || 'application/octet-stream', 'Cache-Control': 'no-store' });
        res.end(buf);
    });
}

const server = http.createServer(async (req, res) => {
    const rawUrl = req.url || '/';
    let url = rawUrl.split('?')[0];
    const query = new URLSearchParams(rawUrl.split('?')[1] || '');
    const method = (req.method || 'GET').toUpperCase();

    try {
        const basePath = (cfg.basePath || '').replace(/\/+$/, '');
        if (basePath) {
            if (url === basePath) {
                res.writeHead(302, { Location: basePath + '/' + (rawUrl.includes('?') ? '?' + rawUrl.split('?')[1] : '') });
                return res.end();
            }
            if (!url.startsWith(basePath + '/')) {
                res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
                return res.end('not found');
            }
            url = url.slice(basePath.length) || '/';
        }
        if (method === 'OPTIONS') {
            if (!originAllowed(req)) {
                res.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
                return res.end('origin not allowed');
            }
            return sendJson(req, res, 204, {});
        }
        if (url.startsWith('/api/') && method !== 'GET' && method !== 'HEAD') return sendMethodNotAllowed(req, res);

        if (url === '/api/health') {
            return sendJson(req, res, 200, { ok: true, pid: process.pid, uptime: Math.round(process.uptime()), count: core.state.entries.length });
        }

        if (url === '/api/meta') return sendJson(req, res, 200, metaPayload(req));

        // 一次拿全：历史 + 当前全员榜单（首屏只发一个请求）
        if (url === '/api/bootstrap') {
            let members = [];
            try {
                if (cfg.demo) {
                    // demo 只用样本文件里的最后一条快照，不碰上游，也就不会把真实榜单名字带进评审副本
                    const last = core.state.entries[core.state.entries.length - 1];
                    if (last && Array.isArray(last.i)) {
                        members = last.i.map((id, k) => ({
                            key: String(id),
                            name: core.state.names[id] || '',
                            profile: null,
                            pts: last.p[k],
                            week: last.w ? last.w[k] : 0,
                            recent: last.r ? last.r[k] : 0
                        }));
                    }
                } else {
                    const snap = core.buildSnapshot(await core.getUpstream(false));
                    members = snap.members.map(p => ({
                        key: p.key,
                        name: p.name,
                        profile: p.profile,
                        pts: p.pts,
                        week: p.week,
                        recent: p.recent
                    }));
                }
            } catch (e) {
                core.state.lastError = e.message;
            }
            const days = core.queryDays(query, 30);
            const entries = core.entriesWithin(days);
            const state = core.state;
            // keys / profiles 是前端的认人表：跨天 key 会换，靠 profile 才能把同一个
            // 人接上；两条都只描述仍然公开署名的 id。
            return sendJson(req, res, 200, {
                ok: true,
                meta: Object.assign(metaPayload(req), { windowDays: days, windowCount: entries.length }),
                entries,
                names: state.names,
                keys: state.idMap,
                profiles: state.profiles,
                leftmarks: state.leftmarks,
                logline: state.logline,
                members
            });
        }

        if (url === '/api/history') {
            const days = core.queryDays(query, 0);
            let entries = core.entriesWithin(days);
            if (query.get('thin') === '1') entries = core.thinByInterval(entries, cfg.sampleMs);
            return sendJson(req, res, 200, { ok: true, meta: metaPayload(req), entries });
        }

        // 记录点（左界）：只读；写入用 tools/dc.js marks
        if (url === '/api/leftmarks') {
            const state = core.state;
            return sendJson(req, res, 200, { ok: true, marks: state.leftmarks, updatedAt: state.leftmarksAt || null });
        }

        // 纵轴分界：只读；写入用 tools/dc.js logline
        if (url === '/api/logline') {
            const state = core.state;
            return sendJson(req, res, 200, { ok: true, value: state.logline, updatedAt: state.loglineAt || null });
        }

        if (url === '/api/engine-events') {
            if (!cfg.engineEnabled || !(cfg.enginePollMs > 0)) {
                return sendJson(req, res, 200, { ok: true, events: [], info: null, updatedAt: null });
            }
            // 机器睡眠/定时器停摆后，页面一打开就把引擎检查踢活；client 会在几秒后重取
            if (!core.config.demo && core.engineOlderThan(10 * 60e3)) {
                try { core.pollEngine(); } catch (e) { /* 让下面的响应先返回旧状态 */ }
            }
            const state = core.state;
            return sendJson(req, res, 200, {
                ok: true,
                events: state.engineEvents,
                info: state.engineInfo,
                updatedAt: state.engineUpdatedAt || null
            });
        }

        if (url === '/api/contributors') {
            try {
                return sendJson(req, res, 200, await core.getUpstream(false));
            } catch (e) {
                return sendJson(req, res, 502, { ok: false, error: e.message });
            }
        }

        if (url.startsWith('/api/')) return sendJson(req, res, 404, { ok: false, error: '未知接口 ' + url });

        return sendStatic(req, res, url);
    } catch (e) {
        core.log('[http] ' + method + ' ' + url + ' 出错：' + (e && e.message));
        if (!res.headersSent) sendJson(req, res, e.status || 500, { ok: false, error: e.message || String(e) });
        else res.end();
    }
});

server.requestTimeout = 120e3;
server.headersTimeout = 60e3;

function writeLock() {
    if (cfg.demo) return;
    try {
        fs.mkdirSync(path.dirname(LOCK_FILE), { recursive: true });
        fs.writeFileSync(LOCK_FILE, String(process.pid), 'utf8');
    } catch (e) { core.log('[lock] 写锁失败：' + e.message); }
}

function removeLock() {
    try { fs.unlinkSync(LOCK_FILE); } catch (e) { /* 已经没了 */ }
}

server.listen(cfg.port, cfg.host, () => {
    writeLock();
    core.log('[start] dc-wfsim-stats 监听 http://' + cfg.host + ':' + cfg.port +
        '，历史 ' + core.state.entries.length + ' 条，采样间隔 ' +
        Math.round(cfg.sampleMs / 1000) + ' 秒' + (cfg.demo ? '（demo：只读样本，不碰上游）' : ''));
    core.start();
});

process.on('uncaughtException', e => core.log('[uncaught] ' + (e && e.stack || e)));
process.on('unhandledRejection', e => core.log('[unhandled] ' + (e && e.stack || e)));

function shutdown(sig) {
    core.log('[exit] 收到 ' + sig + '，保存数据后退出');
    core.save(true);
    removeLock();
    setTimeout(() => process.exit(0), 200);
}
process.on('SIGINT', () => shutdown('SIGINT'));
process.on('SIGTERM', () => shutdown('SIGTERM'));
process.on('SIGBREAK', () => shutdown('SIGBREAK'));
