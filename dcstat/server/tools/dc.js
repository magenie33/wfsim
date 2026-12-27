'use strict';
/**
 * 本机命令行：所有会改数据文件的操作都在这里。
 *
 * 服务端只读，所以清空 / 记录点 / 纵轴分界 / 强制采样必须先把服务停掉
 * （服务运行时会在数据文件旁写一个 .lock，CLI 见到活锁会拒绝执行；--force 仅用于
 * 确认数据文件没有别的写入者时）。用法：
 *
 *   node server/tools/dc.js status
 *   node server/tools/dc.js sample [--force-new]
 *   node server/tools/dc.js marks get | marks set rate|total=2026-12-01T00:00:00Z … | marks clear
 *   node server/tools/dc.js logline get | logline set 5000 | logline clear
 *   node server/tools/dc.js reset
 *
 * 公共参数：--config <file>（同服务端）、--data <file>（临时换一份数据）。
 */

const fs = require('fs');
const path = require('path');
const { loadConfig } = require('../config');
const core = require('../core');

function parseArgs(argv) {
    const opts = { positional: [], config: null, data: null, forceNew: false, force: false };
    for (let i = 0; i < argv.length; i++) {
        const a = argv[i];
        if (a === '--config') opts.config = path.resolve(argv[++i] || '');
        else if (a === '--data') opts.data = path.resolve(argv[++i] || '');
        else if (a === '--force-new') opts.forceNew = true;
        else if (a === '--force') opts.force = true;
        else opts.positional.push(a);
    }
    return opts;
}

function fail(message, code = 1) {
    console.error(message);
    process.exit(code);
}

/** 服务端运行时持锁；CLI 写盘会让服务端内存里的旧状态覆盖新数据，所以必须先停服务 */
function assertServerStopped(dataFile, force) {
    const lock = dataFile + '.lock';
    if (!fs.existsSync(lock)) return;
    let pid = 0;
    try { pid = Number(fs.readFileSync(lock, 'utf8').trim()) || 0; } catch (e) { pid = 0; }
    let alive = false;
    if (pid > 0) {
        try { process.kill(pid, 0); alive = true; } catch (e) { alive = e.code === 'EPERM'; }
    }
    if (!alive) {
        try { fs.unlinkSync(lock); } catch (e) { /* ignore */ }
        return;
    }
    if (force) {
        console.error('警告：服务端进程 ' + pid + ' 正在运行，--force 会与它争抢 ' + dataFile);
        return;
    }
    fail('服务端（pid ' + pid + '）正在运行：先停掉它再执行写操作（或用 --force 明确覆盖）', 2);
}

function parseTimestamp(value) {
    if (/^\d+$/.test(value)) return Number(value);
    const t = Date.parse(value);
    if (!isFinite(t)) throw new Error('无法识别的时间：' + value);
    return t;
}

const opts = parseArgs(process.argv.slice(2));
const env = Object.assign({}, process.env);
if (opts.config) env.DC_CONFIG = opts.config;
const cfg = loadConfig(env, process.argv.slice(2));
if (opts.data) cfg.dataFile = opts.data;
// CLI 永远写入，不受 demo 的只读保护影响；要演示就显式 --data 指向样本副本
cfg.demo = false;
core.configure(cfg);

const cmd = opts.positional[0];

function loadOr(fn) {
    core.loadState();
    return fn();
}

async function main() {
    if (!cmd || cmd === 'help' || cmd === '--help') {
        console.log(fs.readFileSync(__filename, 'utf8').split('*/')[0].split('/**')[1].trim());
        return;
    }
    if (cmd === 'status') {
        core.loadState();
        console.log(JSON.stringify({
            dataFile: cfg.dataFile,
            entries: core.state.entries.length,
            first: core.state.entries.length ? core.state.entries[0].t : null,
            last: core.state.entries.length ? core.state.entries[core.state.entries.length - 1].t : null,
            lastSampleAt: core.state.lastSampleAt || null,
            leftmarks: core.state.leftmarks,
            logline: core.state.logline
        }, null, 2));
        return;
    }

    assertServerStopped(cfg.dataFile, opts.force);
    core.loadState();

    if (cmd === 'reset') {
        console.log(JSON.stringify(Object.assign({ ok: true }, core.resetHistory())));
        return;
    }

    if (cmd === 'sample') {
        try {
            const out = await core.sampleOnce({ forceNew: opts.forceNew });
            console.log(JSON.stringify(Object.assign({ ok: true }, out, { count: core.state.entries.length })));
        } catch (e) {
            core.state.lastError = e.message;
            core.save();
            fail('采样失败：' + e.message);
        }
        return;
    }

    if (cmd === 'marks') {
        const sub = opts.positional[1] || 'get';
        if (sub === 'get') { console.log(JSON.stringify({ marks: core.state.leftmarks, updatedAt: core.state.leftmarksAt || null }, null, 2)); return; }
        if (sub === 'clear') { console.log(JSON.stringify(core.setLeftmarks({}))); return; }
        if (sub === 'set') {
            const marks = {};
            for (const pair of opts.positional.slice(2)) {
                const at = pair.indexOf('=');
                if (at <= 0) fail('记录点格式是 slot=时间，例如 rate|total=2026-12-01T00:00:00Z');
                const slot = pair.slice(0, at);
                const value = pair.slice(at + 1);
                if (!/^[a-z]+\|[a-z]+$/.test(slot)) fail('记录点 slot 必须是 a|b：' + slot);
                marks[slot] = parseTimestamp(value);
            }
            console.log(JSON.stringify(Object.assign({ ok: true }, core.setLeftmarks(marks))));
            return;
        }
        fail('marks 子命令：get | set slot=time … | clear');
    }

    if (cmd === 'logline') {
        const sub = opts.positional[1] || 'get';
        if (sub === 'get') { console.log(JSON.stringify({ value: core.state.logline, updatedAt: core.state.loglineAt || null }, null, 2)); return; }
        if (sub === 'clear') { console.log(JSON.stringify(core.setLogline(null))); return; }
        if (sub === 'set') {
            const value = Number(opts.positional[2]);
            if (!isFinite(value) || value < 0) fail('logline set 的值必须是非负数（0 = 整段线性）');
            console.log(JSON.stringify(core.setLogline(Math.round(value))));
            return;
        }
        fail('logline 子命令：get | set <n> | clear');
    }

    fail('未知命令：' + cmd + '（可用的：status / sample / reset / marks / logline）');
}

main().catch(e => fail('执行失败：' + (e && e.message || e)));
