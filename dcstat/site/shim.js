/* ===========================================================================
 *  WFSim 贡献者积分统计 · 网页版适配层（服务端共享数据版）
 * ---------------------------------------------------------------------------
 *  这一层只做「补环境 + 搬数据」，图表的绘制逻辑全在 vendor/wfsim-userscript.js 里：
 *    1. 补 GM_xmlhttpRequest（把 cdn.wfsim.app 的请求改写成同源 api/contributors）
 *    2. 面板几何必须在脚本解析前写进 localStorage（脚本初始化时按 560×380 建面板）
 *    3. 首屏从 api/bootstrap 一次取回：服务端历史 + 当前榜单（只含公开字段），
 *       写进 localStorage 之后才动态加载脚本本体
 *    4. 服务端只读：网页没有写接口，记录点、纵轴分界只改本机 localStorage
 *    5. 导入、导出、清空、立即采样一律在服务端用 server/tools/dc.js
 * =========================================================================== */
(function () {
    'use strict';

    var HISTORY_KEY = 'wfsim-contrib-history-v2';
    var KEYS_KEY = 'wfsim-contrib-keys-v1';
    var NAMES_KEY = 'wfsim-contrib-names-v1';
    var PROFILES_KEY = 'wfsim-contrib-profiles-v1';
    var UI_KEY = 'wfsim-hist-ui-v2';        // v2：老存档里是早期 seed 的 left:10（偏左），换键让所有人重取居中几何
    var LEFT_MARK_KEY = 'wfsim-hist-leftmark-v1';   // 脚本的记录点存档 {v:2, marks:{slot:t}}
    var LOG_LINE_KEY = 'wfsim-hist-logline-v1';     // 增速纵轴「线性/对数」分界（分/分钟），0 = 不用对数段
    var PANEL_ID = 'wfsim-hist-panel';
    // 脚本本体换过一次（apply-patch 重新生成）时改这个号，让浏览器别用缓存里的旧 vendor 脚本
    var SCRIPT_VER = '20261227b';   // 主站主题（浅/深）+ 当前 UTC 日眼睛视图 + 真实名次具名下拉 + 0–20 档图像平滑与可拖动自定义面板 + 线性增速时间轴
    var VENDOR_SRC = 'vendor/wfsim-userscript.js?v=' + SCRIPT_VER;
    var TOP_BAR_H = 0;   // dc: 网页顶栏已隐藏，面板从窗口顶部开始
    // 首屏默认只载入服务端最近 30 天；图表「数据 ▾」里可以切到全部历史（记在本机）
    var ALL_HISTORY_KEY = 'wfsim-dc-allhistory-v1';
    var BOOTSTRAP_DAYS = 30;

    var readOnly = true;
    var lastMeta = null;
    var scriptLoaded = false;

    function $(id) { return document.getElementById(id); }

    function toast(msg, ms) {
        var el = $('toast');
        if (!el) return;
        el.textContent = msg;
        el.classList.add('show');
        clearTimeout(toast._t);
        toast._t = setTimeout(function () { el.classList.remove('show'); }, ms || 2600);
    }

    function esc(s) {
        return String(s == null ? '' : s).replace(/[&<>"]/g, function (c) {
            return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c];
        });
    }

    function fmtTime(t) {
        if (!t) return '—';
        var d = new Date(t);
        function p(n) { return (n < 10 ? '0' : '') + n; }
        return (d.getMonth() + 1) + '/' + d.getDate() + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
    }

    // ---------------------------------------------------------------- 本地存储

    function readHistory() {
        try {
            var a = JSON.parse(localStorage.getItem(HISTORY_KEY) || '[]');
            return Array.isArray(a) ? a : [];
        } catch (e) { return []; }
    }

    /** 整张榜全 0 的坏快照（站点抽风时上游会返回）——一律不认 */
    function isZeroEntry(e) {
        if (!e || !Array.isArray(e.p) || !e.p.length) return true;
        for (var i = 0; i < e.p.length; i++) { if (Number(e.p[i]) > 0) return false; }
        return true;
    }

    function writeHistory(list) {
        try {
            localStorage.setItem(HISTORY_KEY, JSON.stringify(list));
            return true;
        } catch (e) {
            toast('本地存储写入失败（空间不足？仍可从服务器读取）', 4000);
            return false;
        }
    }

    /**
     * 面板首次出现的几何：学 wfsim.app 的版心 —— 最大 1180px、居中、顶到顶栏下方、高度吃满视口。
     * 只在 localStorage 里没有 wfsim-hist-ui-v1 时用一次；之后位置大小全归用户。
     */
    function autoGeom() {
        var vw = window.innerWidth, vh = window.innerHeight;
        // 手机（含横屏）：直接铺满视口，自己拖大小那套在窄屏上没有意义
        // （原来存的竖屏高度 924 到了横屏会超出屏幕，下半截被裁掉）
        if (vw <= 900) {
            return {
                left: 4,
                top: 4,
                w: Math.max(240, vw - 8),
                h: Math.max(240, vh - 8)
            };
        }
        // 手机上不能再按 420 起步：390 宽的机型会直接撑出屏幕（原来 maxWidth 的 480 下限同理）
        var w = Math.min(1180, Math.max(280, vw - 16));
        var h = Math.max(240, vh - TOP_BAR_H - 16);
        return {
            left: Math.max(4, Math.round((vw - w) / 2)),
            top: TOP_BAR_H + 4,
            w: w,
            h: h
        };
    }

    /** 面板几何：脚本第一次 buildPanel 时读 UI_KEY，所以必须在脚本解析前写好 */
    function seedUi() {
        try {
            if (localStorage.getItem(UI_KEY)) return;   // 存过就完全用用户的
            localStorage.setItem(UI_KEY, JSON.stringify(autoGeom()));
        } catch (e) { /* 无痕模式等 */ }
    }
    seedUi();

    // ---------------------------------------------------------------- GM_xmlhttpRequest

    function installGM() {
        if (window.GM_xmlhttpRequest) return;
        window.GM_xmlhttpRequest = function (opt) {
            opt = opt || {};
            var url = String(opt.url || '');
            // 上游榜单走同源代理（/api/contributors 由服务端转发，带 20 秒缓存）
            if (/cdn\.wfsim\.app\/stats\/contributors\.json/.test(url)) {
                var qi = url.indexOf('?');
                url = 'api/contributors' + (qi >= 0 ? url.slice(qi) : '');
            }

            var ctrl = (typeof AbortController !== 'undefined') ? new AbortController() : null;
            var settled = false;
            var timer = null;
            function settle(fn, payload) {
                if (settled) return;
                settled = true;
                if (timer) clearTimeout(timer);
                if (fn) try { fn(payload); } catch (e) { console.error('[dc] 回调出错', e); }
            }

            if (opt.timeout && ctrl) {
                timer = setTimeout(function () {
                    try { ctrl.abort(); } catch (e) {}
                    settle(opt.ontimeout || opt.onerror, { status: 0, statusText: 'timeout', responseText: '', finalUrl: url });
                }, opt.timeout);
            }

            fetch(url, {
                method: opt.method || 'GET',
                headers: opt.headers || {},
                cache: 'no-store',
                credentials: 'same-origin',
                signal: ctrl ? ctrl.signal : undefined
            }).then(function (r) {
                return r.text().then(function (txt) { return { r: r, txt: txt }; });
            }).then(function (x) {
                var resp = {
                    status: x.r.status,
                    statusText: x.r.statusText,
                    responseText: x.txt,
                    response: x.txt,
                    finalUrl: url,
                    readyState: 4
                };
                if (x.r.status >= 200 && x.r.status < 300) settle(opt.onload, resp);
                else settle(opt.onerror, resp);
            }).catch(function (e) {
                settle(opt.onerror, { status: 0, statusText: String(e && e.message || e), responseText: '', finalUrl: url, error: e });
            });
        };
    }
    installGM();

    // ---------------------------------------------------------------- 隐藏榜单（脚本读名字的兜底）

    function paintBoard(top) {
        var list = $('dc-rank-list');
        if (!list || !top || !top.length) return;
        var html = '';
        for (var i = 0; i < top.length; i++) {
            var p = top[i];
            var name = p.name || '匿名';
            html += '<div class="rank-row"><span class="rank-name">' + esc(name) +
                '</span><span class="rank-pts">' + (p.pts == null ? 0 : p.pts) + '</span></div>';
        }
        list.innerHTML = html;
    }

    // ---------------------------------------------------------------- 状态栏

    function renderStatus(meta, count, err) {
        var el = $('status');
        if (!el) return;
        if (err) {
            el.innerHTML = '<b>服务器接口异常</b> · ' + esc(err) + '（仍显示本地缓存）';
            renderPanelMeta(null, count);
            return;
        }
        if (!meta) { el.textContent = '正在连接服务器…'; return; }
        lastMeta = meta;
        if (meta.sampleMs) window.__dcSampleMs = Number(meta.sampleMs);
        // 快照数量在面板底部已经有了，顶栏不再重复，只留本机标记
        var n = Number(count || meta.count || 0);
        el.innerHTML = '';
        renderPanelMeta(meta, n);
    }

    /** 面板底部靠右的那行小字：时间窗 + 采样间隔 + 榜单更新时间；快照条数不显示。 */
    function renderPanelMeta(meta, count) {
        var p = $(PANEL_ID);
        if (!p) return;
        var foot = p.querySelector('#' + PANEL_ID + '-count');
        if (!foot) return;
        var footer = foot.parentNode;                   // 页脚整行（flex）
        if (!footer) return;
        if (footer.classList) footer.classList.add('dc-foot');   // 窄屏换行用（见 PANEL_CSS）
        // 小字跟总滑块一起放在底栏中间的 readCenter 里；旧页面没有这个容器时仍插在右下工具左边。
        var center = document.getElementById(PANEL_ID + '-readcenter');
        var btns = null;
        for (var i = 0; i < footer.children.length; i++) {
            var c = footer.children[i];
            if (c !== foot && c !== center && c.querySelector && c.querySelector('button')) { btns = c; break; }
        }
        var el = document.getElementById('dc-panel-meta');
        if (!el) {
            el = document.createElement('span');
            el.id = 'dc-panel-meta';
        }
        if (center) {
            if (el.parentNode !== center) center.appendChild(el);
        } else if (el.parentNode !== footer) {
            if (btns) footer.insertBefore(el, btns); else footer.appendChild(el);
        }
        if (!meta) { el.textContent = ''; return; }
        var parts = [];
        var narrow = window.innerWidth <= 640;
        if (meta.windowDays && meta.count && meta.windowCount < meta.count) parts.push('当前 ' + meta.windowDays + ' 天窗口');
        parts.push((narrow ? '' : '每 ') + Math.round((meta.sampleMs || 600000) / 60000) + ' 分钟采样' + (narrow ? '' : '一次'));
        if (meta.upstreamAt) parts.push('更新于 ' + fmtTime(Date.parse(meta.upstreamAt)));
        if (meta.lastError) parts.push('⚠ ' + meta.lastError);
        var text = parts.join(' · ');
        el.textContent = text;
        el.title = text;
    }

    // ---------------------------------------------------------------- 服务端交互

    function fetchJson(url, opt) {
        opt = opt || {};
        var ctrl = (typeof AbortController !== 'undefined') ? new AbortController() : null;
        var timer = ctrl ? setTimeout(function () { try { ctrl.abort(); } catch (e) {} }, opt.timeout || 12000) : null;
        return fetch(url, {
            cache: 'no-store',
            method: opt.method || 'GET',
            headers: opt.headers,
            body: opt.body,
            signal: ctrl ? ctrl.signal : undefined
        }).then(function (r) {
            return r.text().then(function (t) {
                var data = null;
                try { data = JSON.parse(t); } catch (e) { data = null; }
                return { ok: r.ok, status: r.status, data: data, text: t };
            });
        }).then(function (out) {
            if (timer) clearTimeout(timer);
            return out;
        }, function (e) {
            if (timer) clearTimeout(timer);
            throw e;
        });
    }

    function readAllHistory() {
        try { return localStorage.getItem(ALL_HISTORY_KEY) === '1'; } catch (e) { return false; }
    }

    /** 把「条数 × 采样间隔」折算成大致记录时长，只用于提示；不显示原始快照条数。 */
    function recordDurationLabel(count, sampleMs) {
        var n = Number(count) || 0;
        var step = Number(sampleMs) || 0;
        if (!(n > 0) || !(step > 0)) return '';
        var totalMin = Math.round(n * step / 60000);
        if (totalMin < 1) return '不到 1 分钟';
        if (totalMin < 60) return totalMin + ' 分钟';
        var totalHours = Math.round(totalMin / 60);
        var days = Math.floor(totalHours / 24);
        var hours = totalHours % 24;
        if (days > 0) return days + ' 天' + (hours > 0 ? ' ' + hours + ' 小时' : '');
        return totalHours + ' 小时';
    }

    /** 「菜单」里补一条：载入全部历史 / 只看最近 30 天（切换后重载页面）。悬停文字说明折算后的记录时长，不列条数。 */
    function decorateDataMenu(meta) {
        var dm = $(PANEL_ID + '-datamenu');
        if (!dm || dm.querySelector('[data-dc-all]')) return;
        var all = readAllHistory();
        var total = meta && meta.count ? Number(meta.count) : 0;
        var win = meta && meta.windowCount ? Number(meta.windowCount) : 0;
        var stepMs = meta && meta.sampleMs ? Number(meta.sampleMs) : 600000;
        var totalDur = recordDurationLabel(total, stepMs);
        var winDur = recordDurationLabel(win, stepMs);
        var allNote = totalDur ? '；全部历史约记录 ' + totalDur : '';
        var winNote = winDur ? '（按当前采样间隔折算，约记录 ' + winDur + '）' : '';
        var totalNote = totalDur ? '（按当前采样间隔折算，约记录 ' + totalDur + '）' : '';
        var item = document.createElement('div');
        item.className = PANEL_ID + '-mi';
        item.setAttribute('data-dc-all', '1');
        item.style.cssText = 'padding:4px 8px;border-radius:4px;cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;';
        if (all) {
            item.textContent = '只看最近 ' + BOOTSTRAP_DAYS + ' 天数据';
            item.title = '当前已载入全部历史数据' + totalNote + '；点一下改回只载入最近 ' + BOOTSTRAP_DAYS + ' 天的数据';
        } else {
            item.textContent = '载入全部历史数据';
            item.title = '当前载入最近 ' + BOOTSTRAP_DAYS + ' 天的数据' + winNote + allNote + '；点一下载入全部历史数据';
        }
        item.addEventListener('click', function () {
            var on = !readAllHistory();
            try { localStorage.setItem(ALL_HISTORY_KEY, on ? '1' : '0'); } catch (e) {}
            toast(on ? '正在载入全部历史…' : '改回最近 ' + BOOTSTRAP_DAYS + ' 天…', 2000);
            setTimeout(function () { location.reload(); }, 350);
        });
        dm.appendChild(item);
    }

    /** 首屏：取服务端历史，合并本地还没上报的旧条目，写进 localStorage，再加载脚本 */
    function loadBootstrap() {
        var url = 'api/bootstrap' + (readAllHistory() ? '?days=0' : '');
        return fetchJson(url, { timeout: 15000 }).then(function (r) {
            if (!r.ok || !r.data || !r.data.ok) throw new Error('bootstrap 返回 ' + r.status);
            var d = r.data;
            var server = (Array.isArray(d.entries) ? d.entries : []).filter(function (e) { return !isZeroEntry(e); });
            var local = readHistory().filter(function (e) { return !isZeroEntry(e); });   // 顺手清掉本地残存的全 0 快照

            // 服务端是唯一真源；只保留本地比服务端更新的条目（本页会话里自己采到的）
            var serverLast = server.length ? server[server.length - 1].t : 0;
            var merged = server.slice();
            for (var i = 0; i < local.length; i++) {
                if (local[i] && typeof local[i].t === 'number' && local[i].t > serverLast) merged.push(local[i]);
            }
            merged.sort(function (a, b) { return a.t - b.t; });
            merged = merged.filter(function (e) { return !isZeroEntry(e); });

            if (merged.length) writeHistory(merged);

            // key→id 映射：让本页自己采的样本用服务端那套 id，历史与新点才能接上同一个人
            if (d.keys && d.keys.map) {
                try { localStorage.setItem(KEYS_KEY, JSON.stringify(d.keys)); } catch (e) {}
            }

            // id→用户名：脚本靠它跨天认人（服务端 bootstrap 提供）
            if (d.names && typeof d.names === 'object') {
                try { localStorage.setItem(NAMES_KEY, JSON.stringify(d.names)); } catch (e) {}
            }

            // profile→id：上游 profile 是稳定的用户 id，改名和 key 每日轮换都不变。
            // 合并写入（服务端优先），脚本侧靠它跨天认人，不会再把人当成新用户。
            if (d.profiles && typeof d.profiles === 'object') {
                var pmMerge = {};
                try {
                    var pmOld = JSON.parse(localStorage.getItem(PROFILES_KEY) || '{}');
                    if (pmOld && typeof pmOld === 'object') pmMerge = pmOld;
                } catch (e) {}
                for (var pk in d.profiles) pmMerge[pk] = d.profiles[pk];
                try { localStorage.setItem(PROFILES_KEY, JSON.stringify(pmMerge)); } catch (e) {}
            }

            paintBoard(d.members || []);
            applyServerLeftMarks(d.leftmarks);
            applyServerLogLine(d.logline);
            lastMeta = d.meta;
            if (d.meta && d.meta.sampleMs) window.__dcSampleMs = Number(d.meta.sampleMs);
            renderStatus(d.meta, merged.length);
            return merged.length;
        });
    }

    // ---------------------------------------------------------------- 记录点（左界）共享
    // 服务端下发的记录点只填「本地还没有的那几格」，不覆盖访客自己设过的；
    // 访客改记录点只改本机 localStorage，不再回传给服务端。

    function readLocalMarks() {
        try {
            var o = JSON.parse(localStorage.getItem(LEFT_MARK_KEY) || 'null');
            if (o && o.marks && typeof o.marks === 'object') return o.marks;
        } catch (e) {}
        return {};
    }

    function applyServerLeftMarks(marks) {
        if (!marks || typeof marks !== 'object') return;
        var local = readLocalMarks();
        var changed = false;
        for (var k in marks) {
            if (!(k in local) && typeof marks[k] === 'number' && marks[k] > 0) {
                local[k] = marks[k];
                changed = true;
            }
        }
        if (!changed) return;
        try { localStorage.setItem(LEFT_MARK_KEY, JSON.stringify({ v: 2, marks: local })); } catch (e) {}
    }

    // 纵轴分界：和记录点一样由服务端下发，本地没设过的访客直接跟随网站
    function applyServerLogLine(v) {
        if (typeof v !== 'number' || !isFinite(v) || v < 0) return;
        try {
            if (localStorage.getItem(LOG_LINE_KEY) != null) return;   // 自己设过就以自己的为准
            localStorage.setItem(LOG_LINE_KEY, String(v));
        } catch (e) {}
    }

    /** 脚本改完纵轴分界（只写本机 localStorage）后刷新页面生效 */
    window.__dcPushLogLine = function () {
        location.reload();
    };


    // 面板沿用 wfsim.app 的浮动窗口命名与配色变量（.jump / .jump-head / .jump-x /
    // .jump-body / .jump-grip / .seg / .on），类名跟主站一致，将来要并进主站时
    // 这套样式可以直接搬过去。
    var PANEL_CSS = [
        // 和主站 .jump-panel 同一个思路：尺寸由 CSS 兜住视口上限，脚本里那套自适应才不会互相打架
        // ⚠ 这一条必须自带结尾的 }：少写会把这些声明并进上一条规则里当嵌套（CSS Nesting），
        //   max-width/max-height 就整条失效（手机上会撑出屏幕）。
        '#wfsim-hist-panel.jump{background:var(--surface,#171a21)!important;',
        'max-width:calc(100vw - 16px)!important;max-height:calc(100vh - 16px)!important;',
        'border:1px solid var(--line,rgba(255,255,255,.09))!important;border-radius:14px!important;',
        'box-shadow:0 20px 56px rgba(0,0,0,.5)!important;color:var(--text,#f2f4f8)!important;',
        'overflow:hidden!important;font:13px/1.5 system-ui,"Segoe UI",sans-serif!important}',

        '#wfsim-hist-panel .jump-head{background:var(--panel3,#12151b)!important;',
        'border-bottom:1px solid var(--line,rgba(255,255,255,.09))!important;',
        'padding:7px 8px 7px 12px!important;gap:6px!important;cursor:grab!important}',
        '#wfsim-hist-panel .jump-head:active{cursor:grabbing!important}',
        '#wfsim-hist-panel .jump-x{background:none!important;border:0!important;',
        'color:var(--muted,#6b7280)!important;padding:4px 7px!important;border-radius:6px!important;',
        'font:inherit!important;font-size:12px!important;line-height:1!important;cursor:pointer!important}',
        '#wfsim-hist-panel .jump-x:hover{background:var(--panel2,#1e222b)!important;color:var(--text,#f2f4f8)!important}',

        '#wfsim-hist-panel .jump-body{max-height:none!important;overflow:visible!important;',
        'padding:10px 12px 8px!important}',
        '#wfsim-hist-panel .jump-grip{opacity:.5}',
        '#wfsim-hist-panel .jump-grip:hover{opacity:1}',

        '#wfsim-hist-panel-topnames,#wfsim-hist-panel-diff,#wfsim-hist-panel-legend,',
        '#wfsim-hist-panel-range,#wfsim-hist-panel-pickrow,#wfsim-hist-panel-statstext{',
        'color:var(--text-2,#a6adbb)!important}',
        '#wfsim-hist-panel-head{color:var(--text,#f2f4f8)!important}',
        '#wfsim-hist-panel b{color:var(--text,#f2f4f8)!important;font-weight:600}',

        // 「数据 ▾」菜单：主站浮动卡片的观感；只留通用项（匿名备注已停用）
        '#wfsim-hist-panel-remarkhead{background:var(--panel2,#1e222b)!important;',
        'border:1px solid var(--line,rgba(255,255,255,.09))!important;border-radius:8px!important;',
        'color:var(--text-2,#a6adbb)!important;padding:2px 8px!important}',
        '#wfsim-hist-panel-datamenu{background:var(--surface,#171a21)!important;',
        'border:1px solid var(--line,rgba(255,255,255,.09))!important;border-radius:10px!important;',
        'box-shadow:0 12px 32px rgba(0,0,0,.45)!important;padding:5px!important;min-width:168px!important;',
        'width:max-content!important;max-width:min(360px,86vw)!important}',
        '.wfsim-hist-panel-mi{color:var(--text-2,#a6adbb)!important;border-radius:7px!important;',
        'white-space:nowrap!important;padding:6px 10px!important}',
        '.wfsim-hist-panel-mi:hover{background:var(--panel2,#1e222b)!important;color:var(--text,#f2f4f8)!important}',
        '[data-mi="bust"],[data-mi="exempt"],[data-mi="tiers"],[id$="-exemptpanel"]{display:none!important}',
        // dc: 增速图纵轴分界（线性/对数）由服务端 CLI 设置，网页菜单不露出
        '[data-mi="logline"]{display:none!important}',

        // 页脚：快照计数不显示；菜单在左下、记录点/心电图视角在右下；图像平滑滑块靠左顶到菜单旁，状态小字靠右顶到右侧按钮旁。
        '#wfsim-hist-panel-count{display:none!important}',
        '#dc-panel-meta{color:var(--muted,#6b7280)!important;font-size:11px!important;',
        'font-variant-numeric:tabular-nums!important;white-space:nowrap!important;overflow:hidden!important;',
        'text-overflow:ellipsis!important;flex:0 1 auto!important;min-width:0!important;margin-left:auto!important;',
        'line-height:21px!important;text-align:right!important}',
        '#wfsim-hist-panel .dc-foot > span:last-child > button:nth-child(-n+3){display:none!important}',
        '#wfsim-hist-panel .dc-foot > span:last-child > button{background:var(--panel2,#1e222b)!important;',
        'border:1px solid var(--line,rgba(255,255,255,.09))!important;border-radius:8px!important;',
        'color:var(--text-2,#a6adbb)!important;padding:3px 9px!important}',
        '#wfsim-hist-panel .dc-foot > span:last-child > button:hover{background:var(--panel3,#12151b)!important;color:var(--text,#f2f4f8)!important}',
        '#wfsim-hist-panel input[type=range]{accent-color:var(--accent,#4a9eff)!important}',

        // 弹窗（匿名备注 / 加速豁免 / 采样间隔）跟浮动卡片同一套皮
        '#wfsim-hist-panel-rdlg,#wfsim-hist-panel-xdlg,#wfsim-hist-panel-tdlg,#wfsim-hist-panel-importdlg{',
        'border-radius:12px!important;box-shadow:0 20px 56px rgba(0,0,0,.5)!important;',
        'font:13px/1.5 system-ui,"Segoe UI",sans-serif!important}',
        '#wfsim-hist-panel-rdlg input,#wfsim-hist-panel-xdlg input,#wfsim-hist-panel-tdlg input{',
        'border-radius:8px!important}',

        // 触摸拖拽的元件要禁用浏览器默认手势，否则手指一动就被当成滚动页面
        // （配合 vendor 脚本里的「触屏 → 鼠标事件」桥接补丁）
        '#wfsim-hist-panel-track,#wfsim-hist-panel-sel,#wfsim-hist-panel-hL,#wfsim-hist-panel-hR,',
        '#wfsim-hist-panel-disttrack,#wfsim-hist-panel-distsel,#wfsim-hist-panel-disthL,',
        '#wfsim-hist-panel-disthR,#wfsim-hist-panel-grip{',
        'touch-action:none!important}',

        // 窄屏（手机）：标题栏的 tab 会换行成两三行、把图表挤没；这里整体收紧一档，
        // 并让内容区可以纵向滚动 —— 宁可滚，也别把下半截（时间轴、记录点、图像平滑）裁掉。
        '@media (max-width:900px), (max-height:520px){',
        '#wfsim-hist-panel .jump-head{padding:5px 6px!important;gap:4px!important;font-size:11px!important}',
        // 手机：模式（8 个视图）第一行、榜单（周/月/总）第二行，两行都横向可滑
        '#wfsim-hist-panel-bar{display:flex!important;flex-direction:column!important;align-items:stretch!important;',
        'flex-wrap:nowrap!important;overflow:visible!important;gap:3px!important;',
        'padding:6px 8px!important;touch-action:pan-x!important}',
        // 行内那个 flex:1 的撑开占位去掉，否则榜单那组会被推到看不见的地方
        '#wfsim-hist-panel-bar > span[style*="flex:1"]{display:none!important}',
        '#wfsim-hist-panel-bar .module-tabs{flex-wrap:nowrap!important;overflow-x:auto!important;',
        'overflow-y:hidden!important;flex:0 0 auto!important;max-width:100%!important;scrollbar-width:none!important;',
        'touch-action:pan-x!important;-webkit-overflow-scrolling:touch!important}',
        '#wfsim-hist-panel-bar .module-tabs::-webkit-scrollbar{display:none!important}',
        '#wfsim-hist-panel-bar .module-tabs > button{flex:0 0 auto!important;white-space:nowrap!important}',
        // 榜单那组独占第二行
        '#wfsim-hist-panel-scopebox{flex:0 0 100%!important;max-width:100%!important}',
        // 面板常驻，关闭键没用了；右下角拉大小在手机上也没意义
        '#wfsim-hist-panel-x{display:none!important}',
        '#wfsim-hist-panel-grip{display:none!important}',
        // 字号缩一档，8 个模式按钮正好排成一行
        '#wfsim-hist-panel .wfsim-tab,#wfsim-hist-panel .seg{padding:1px 5px!important;font-size:10px!important}',
        // 图例（用户颜色）压成一行横向滚动，别占两行把图挤小
        '#wfsim-hist-panel-legend{flex-wrap:nowrap!important;overflow-x:auto!important;overflow-y:hidden!important;',
        'max-height:none!important;white-space:nowrap!important;gap:10px!important;padding-bottom:1px!important;',
        'scrollbar-width:none!important}',
        '#wfsim-hist-panel-legend::-webkit-scrollbar{display:none!important}',
        '#wfsim-hist-panel-body{padding:6px 8px!important}',
        '#wfsim-hist-panel .jump-body{padding:6px 8px 6px!important;overflow-y:auto!important;',
        'overscroll-behavior:contain!important;-webkit-overflow-scrolling:touch!important}',
        '#wfsim-hist-panel-wrap{min-height:150px!important}',
        '#wfsim-hist-panel-from,#wfsim-hist-panel-to{width:72px!important}',
        '#wfsim-hist-panel-legend{font-size:11px!important}',
        '#dc-panel-meta{font-size:10px!important}',
        '#wfsim-hist-panel .jump-grip{width:22px!important;height:22px!important}',
        // 页脚一行在手机上放不下（滑块组 200 + 小字 + 记录点按钮），让小字单独占一行、按钮换到下一行
        // 名次快捷按钮是 3 行 × 5 个（手机上占 300 多像素高），改成一行横向滚动，把高度留给图
        // display 也要 !important：脚本切换视图时会内联写 display:block 把 flex 顶掉
        // 名次快捷按钮的祖先都是按内容收缩的，撑满宽度才能显示更多按钮
        '#wfsim-hist-panel-body div:has(#wfsim-hist-panel-tribox){width:100%!important;min-width:0!important}',
        '#wfsim-hist-panel-tribox{display:flex!important;flex-flow:row!important;flex-wrap:nowrap!important;',
        'align-items:center!important;justify-content:flex-start!important;overflow-x:auto!important;',
        'width:100%!important;max-width:100%!important;padding-bottom:2px!important;scrollbar-width:none!important}',
        '#wfsim-hist-panel-tribox::-webkit-scrollbar{display:none!important}',
        '#wfsim-hist-panel-tribox > div{display:contents!important}',
        '#wfsim-hist-panel-tribox button{flex:0 0 auto!important;width:auto!important;',
        'white-space:nowrap!important;padding:2px 8px!important}',
        '}',
        // 窄屏底栏分两排：第一排从左到右是菜单、图像平滑滑块、记录点/视角，滑块紧跟菜单；状态小字整行靠右排在第二排。
        '@media (max-width:700px){',
        '#wfsim-hist-panel .dc-foot{flex-wrap:wrap!important;justify-content:flex-start!important;column-gap:8px!important;row-gap:6px!important}',
        '#wfsim-hist-panel .dc-foot > span:last-child{margin-left:auto!important}',
        '#wfsim-hist-panel-readcenter{display:contents!important}',
        '#dc-panel-meta{flex:1 1 100%!important;white-space:normal!important;order:2!important;text-overflow:clip!important;line-height:1.5!important}',
        '#wfsim-hist-panel-slider-read-state{display:none!important}',
        '}',
        // 特别窄的手机（约 360px 及以下）：缩短滑块轨道，让菜单、图像平滑和右侧按钮仍能排在同一排。
        '@media (max-width:380px){',
        '#wfsim-hist-panel-slider-read-input{width:60px!important}',
        '}',
        // 手机横屏（高度只有 390 左右）：把「名次快捷按钮」「图例留白」这些省掉，把高度让给图
        '@media (max-height:470px){',
        '#wfsim-hist-panel-tribox{display:none!important}',
        '#wfsim-hist-panel .jump-body{padding:4px 8px!important}',
        '#wfsim-hist-panel-legend{max-height:18px!important}',
        '#wfsim-hist-panel .jump-head{padding:3px 6px!important}',
        '}'
    ].join('');

    // dc: 顶栏收进面板「菜单」后的覆盖样式
    var EXTRA_CSS = [
        '.topbar{display:none!important}',
        '#wfsim-hist-panel-datamenu{max-height:min(72vh,540px);overflow-y:auto;scrollbar-width:thin}',
        '#wfsim-hist-panel-datamenu::-webkit-scrollbar{width:8px}',
        '#wfsim-hist-panel-datamenu::-webkit-scrollbar-thumb{background:var(--line,rgba(128,128,128,.4));border-radius:4px}',
        '#hint.show{top:8px!important;max-height:calc(100vh - 16px)!important}',
        '#wfsim-hist-panel-head{display:none!important}',
        // 面板已经常驻在页面里，关闭键没有意义（关了整页就空了）
        '#wfsim-hist-panel-x{display:none!important}'
    ].join('\n');

    function menuItem(key, label, handler) {
        var it = document.createElement('div');
        it.className = PANEL_ID + '-mi';
        it.setAttribute('data-dc-' + key, '1');
        if (key === 'clear') it.setAttribute('data-mi', 'clear');
        it.style.cssText = 'padding:4px 8px;border-radius:4px;cursor:pointer;color:var(--text-2,#a6adbb);white-space:nowrap;user-select:none;';
        it.textContent = label;
        it.addEventListener('click', handler);
        return it;
    }

    /** 顶栏那些按钮收进面板左下角菜单：弹层标题改成「菜单」，项插在最前面 */
    function injectMenuExtras() {
        var dm = $(PANEL_ID + '-datamenu');
        if (!dm || dm.querySelector('[data-dc-hint]')) return;
        var head = $(PANEL_ID + '-remarkhead');
        if (head) {
            for (var i = 0; i < head.childNodes.length; i++) {
                var nd = head.childNodes[i];
                if (nd.nodeType === 3 && nd.nodeValue && nd.nodeValue.indexOf('数据') >= 0) {
                    nd.nodeValue = nd.nodeValue.replace('数据', '菜单');
                    break;
                }
            }
            head.title = '面板菜单：说明 / 重置 / 主题';
        }
        var items = [
            menuItem('hint', '说明…', function () {
                var h = $('hint');
                if (h) h.classList.toggle('show');
            }),
            menuItem('resetUI', '重置面板位置', function () {
                try { localStorage.removeItem(UI_KEY); } catch (e) {}
                location.reload();
            })
        ];
        for (var j = items.length - 1; j >= 0; j--) dm.insertBefore(items[j], dm.firstChild);
    }

    function injectPanelCss() {
        if (document.getElementById('dc-panel-css')) return;
        var st = document.createElement('style');
        st.id = 'dc-panel-css';
        st.textContent = PANEL_CSS + EXTRA_CSS;
        document.head.appendChild(st);
    }

    /** 给脚本生成的 DOM 挂上主站的类名（只加类，不改结构，脚本重绘也不会乱） */
    function decoratePanel() {
        var p = $(PANEL_ID);
        if (!p) return;
        p.classList.add('jump', 'open', 'jump-panel');

        var bar = $(PANEL_ID + '-bar');
        if (bar) {
            bar.classList.add('jump-head');
            var title = bar.firstElementChild;
            // 「积分变化图」这五个字顶栏已经有位置信息了，删掉重复标题
            if (title && title.tagName === 'SPAN' && /^\s*积分变化图\s*$/.test(title.textContent || '')) {
                title.parentNode.removeChild(title);
            }
            var box = $(PANEL_ID + '-scopebox');
            var tabsBox = bar.children.length ? Array.prototype.slice.call(bar.children).filter(function (n) {
                return n !== box && n.querySelector && n.querySelector('.wfsim-tab');
            }) : [];
            for (var i = 0; i < tabsBox.length; i++) tabsBox[i].classList.add('module-tabs');
            if (box) box.classList.add('module-tabs');
        }

        var body = $(PANEL_ID + '-body');
        if (body) body.classList.add('jump-body');
        var x = $(PANEL_ID + '-x');
        if (x) x.classList.add('jump-x');
        var grip = $(PANEL_ID + '-grip');
        if (grip) grip.classList.add('jump-grip');

        var tabs = p.querySelectorAll('.wfsim-tab');
        for (var j = 0; j < tabs.length; j++) tabs[j].classList.add('seg');

        // 菜单里的分隔线没有对应菜单项，直接藏掉，免得留下空行
        var dm = $(PANEL_ID + '-datamenu');
        if (dm) {
            for (var k = 0; k < dm.children.length; k++) {
                var c = dm.children[k];
                if (c.tagName === 'DIV' && !c.classList.contains('wfsim-hist-panel-mi')) c.style.display = 'none';
            }
        }
        decorateDataMenu(lastMeta);
        injectMenuExtras();
    }

    // ---------------------------------------------------------------- 面板尺寸
    // 尺寸策略照主站那个浮动窗口（.jump / .jump-panel）：**只在第一次打开时铺一次**，
    // 之后位置和大小完全属于用户——脚本自己会把拖动/缩放结果写进 wfsim-hist-ui-v1。
    // 浏览器窗口变化时只保证「别超出视口、标题栏别跑出去」，绝不动用户调好的尺寸。
    // （之前那套「auto 自适应」会在拖动过程中重算并回写，所以一拖就弹回默认尺寸。）

    function applyGeom(g, persist) {
        var p = $(PANEL_ID);
        if (!p) return;
        p.style.left = g.left + 'px';
        p.style.top = g.top + 'px';
        p.style.width = g.w + 'px';
        p.style.height = g.h + 'px';
        if (persist !== false) {
            try { localStorage.setItem(UI_KEY, JSON.stringify({ left: g.left, top: g.top, w: g.w, h: g.h })); } catch (e) {}
        }
    }

    /** 只在「超出视口」时才收：缩到刚好放得下，并把位置拽回可视区；不会放大、不写回存储 */
    function viewportFit(r) {
        var vw = window.innerWidth, vh = window.innerHeight;
        // 下限跟着视口走（原来写死 480/300，手机上反而比屏幕还宽）
        // 窄屏（手机竖屏/横屏）：始终铺满视口，旋转屏幕后也重新铺一次
        // （不然竖屏存的 924 高度带到横屏，图表下半截会被屏幕裁掉）
        if (vw <= 900) {
            return { left: 4, top: 4, w: Math.max(240, vw - 8), h: Math.max(240, vh - 8) };
        }
        var minTop = TOP_BAR_H + 4;
        var maxW = Math.max(240, vw - 12), maxH = Math.max(200, vh - minTop - 4);
        var w = Math.min(r.w, maxW), h = Math.min(r.h, maxH);
        var top = Math.min(Math.max(minTop, r.top), Math.max(minTop, vh - h - 2));
        if (top + h > vh - 2) h = Math.max(200, vh - 2 - top);
        return {
            w: w,
            h: h,
            left: Math.min(Math.max(2, r.left), Math.max(2, vw - w - 2)),
            top: top
        };
    }

    // 窄屏/矮屏：模式一行、榜单独占第二行（CSS 里的 flex-basis 在部分环境被脚本内联样式压过，
    // 这里直接写内联样式兜底，横竖屏切换时也能立刻生效）
    function applyMobileBar() {
        var sc = $(PANEL_ID + '-scopebox');
        var bar = $(PANEL_ID + '-bar');
        if (!sc || !bar) return;
        var narrow = (window.innerWidth <= 900) || (window.innerHeight <= 520);
        var basis = narrow ? '100%' : '';
        if (sc.style.flexBasis !== basis) {
            sc.style.flexBasis = basis;
            sc.style.flexGrow = '0';
            sc.style.flexShrink = '0';
        }
        if (bar.style.flexDirection !== (narrow ? 'column' : '')) bar.style.flexDirection = narrow ? 'column' : '';
    }

    function clampPanelIntoView() {
        var p = $(PANEL_ID);
        if (!p) return;
        applyMobileBar();
        var r = p.getBoundingClientRect();
        var g = viewportFit({ left: r.left, top: r.top, w: r.width, h: r.height });
        if (Math.abs(g.w - r.width) > 1 || Math.abs(g.h - r.height) > 1 ||
            Math.abs(g.left - r.left) > 1 || Math.abs(g.top - r.top) > 1) {
            applyGeom(g, false);
            try { window.dispatchEvent(new Event('resize')); } catch (e) {}
        }
    }

    function watchPanelGeometry() {
        // 真实视口变化才收一下；脚本自己派发的 resize 事件（画布重绘）也走这里，但没有尺寸变化就是空转
        var timer = null;
        window.addEventListener('resize', function () {
            clearTimeout(timer);
            timer = setTimeout(clampPanelIntoView, 160);
        });
    }

    function loadUserscript() {
        if (scriptLoaded) return;
        scriptLoaded = true;
        var s = document.createElement('script');
        s.src = VENDOR_SRC;
        s.async = false;
        s.onerror = function () { toast('脚本加载失败，请强制刷新（Ctrl+F5）', 5000); };
        s.onload = function () {
            decoratePanel();
            // 首次进入时如果存下来的几何放不进当前视口，收一下（不写回存储，换大屏还能还原）
            clampPanelIntoView();
            renderPanelMeta(lastMeta, readHistory().length);
            // 脚本偶尔会把弹窗/菜单节点推迟建，隔一拍再补一次类名（幂等）
            setTimeout(decoratePanel, 600);
            // 视口尺寸可能晚一拍才定下来，补一次「只收不放」的检查
            setTimeout(clampPanelIntoView, 800);
        };
        document.body.appendChild(s);
    }

    function refreshMeta() {
        return fetchJson('api/meta', { timeout: 8000 }).then(function (r) {
            if (!r.ok || !r.data || !r.data.ok) return;
            var prev = lastMeta;
            lastMeta = r.data;
            var n = readHistory().length;
            renderStatus(r.data, r.data.count != null ? r.data.count : n);
            // dc: 服务端有了新快照就拉下来重画（网页版不再让脚本自己采样，省 CPU）
            if (prev && (prev.count !== r.data.count || prev.last !== r.data.last)) syncHistoryFromServer();
        }).catch(function () {});
    }

    // ★ dc: 页面失焦/切到后台期间，浏览器会节流定时器；回来时先对 meta，变了就立刻拉历史重画。
    //   同时监听 visibilitychange（切标签/最小化）和 window blur/focus（切到别的窗口），
    //   两者不完全等价，合起来才覆盖“人离开页面”的所有常见情况。
    var awayMetaStamp = null;
    function metaStamp(meta) {
        return meta ? String(meta.count != null ? meta.count : '') + '|' + String(meta.last != null ? meta.last : '') : '';
    }
    function notePageAway() {
        if (awayMetaStamp == null) awayMetaStamp = metaStamp(lastMeta);
    }
    function refreshAfterAway() {
        if (awayMetaStamp == null) return;
        var before = awayMetaStamp;
        awayMetaStamp = null;
        fetchJson('api/meta', { timeout: 8000 }).then(function (r) {
            if (!r.ok || !r.data || !r.data.ok) return;
            var prev = metaStamp(lastMeta);
            lastMeta = r.data;
            renderStatus(r.data, r.data.count != null ? r.data.count : readHistory().length);
            var now = metaStamp(r.data);
            if (now !== before || now !== prev) {
                // 有更新：拉历史并让 vendor 脚本重绘；顺手刷新当前榜单名字
                syncHistoryFromServer();
                refreshBoard();
            }
        }).catch(function () {});
    }

    /** 服务端采样模式：拉到最新历史写入本地，再让面板重绘 */
    function syncHistoryFromServer() {
        // 窗口要和首屏 /api/bootstrap 一致，否则「新增 N 条」会把窗口差算进去
        var histUrl = 'api/history' + (readAllHistory() ? '?days=0' : '?days=' + BOOTSTRAP_DAYS);
        return fetchJson(histUrl, { timeout: 30000 }).then(function (r) {
            if (!r.ok || !r.data || !r.data.ok || !r.data.entries) return;
            var before = readHistory().length;
            var after = r.data.entries.length;
            writeHistory(r.data.entries);
            if (typeof window.__dcReload === 'function') window.__dcReload();
            if (lastMeta) renderStatus(lastMeta, after);
            // 只在新快照真的进来时提示一下，不再常驻显示「更新于 …」之外的状态文字
            if (after > before) {
                var n = after - before;
                toast('数据已更新 · 新增 ' + n + ' 条快照', 2400);
            }
        }).catch(function () {});
    }

    function refreshBoard() {
        return fetchJson('api/contributors', { timeout: 15000 }).then(function (r) {
            if (!r.ok || !r.data || !r.data.rankings) return;
            var all = r.data.rankings.all || [];
            var top = [];
            for (var i = 0; i < all.length && i < 60; i++) {
                var c = all[i];
                if (!c || c.key == null) continue;
                top.push({
                    key: String(c.key),
                    name: (typeof c.name === 'string' && c.name.trim()) ? c.name : '',
                    pts: Number(c.points) || 0
                });
            }
            paintBoard(top);
        }).catch(function () {});
    }

    // ---------------------------------------------------------------- 按钮

    function doRefresh() {
        toast('正在取最新数据…', 1200);
        fetchJson('api/meta', { timeout: 8000 }).then(function (r) {
            if (r.ok && r.data && r.data.ok) {
                lastMeta = r.data;
                renderStatus(r.data, r.data.count != null ? r.data.count : readHistory().length);
            }
        }).catch(function () {}).then(function () {
            setTimeout(function () { location.reload(); }, 400);
        });
    }

    function wireButtons() {
        var hint = $('hint');
        var hintBtn = $('btn-hint');
        if (hintBtn) hintBtn.addEventListener('click', function () {
            hint.classList.toggle('show');
        });

        var refreshBtn = $('btn-refresh');
        if (refreshBtn) refreshBtn.addEventListener('click', doRefresh);

        var resetBtn = $('btn-reset-ui');
        if (resetBtn) resetBtn.addEventListener('click', function () {
            try {
                localStorage.removeItem(UI_KEY);
            } catch (e) {}
            location.reload();
        });

        document.addEventListener('keydown', function (e) {
            if (e.key === 'Escape' && hint && hint.classList.contains('show')) hint.classList.remove('show');
        });
        // 点卡片外面也收起（点「说明」按钮本身交给它自己的 click 处理）
        document.addEventListener('click', function (e) {
            if (!hint || !hint.classList.contains('show')) return;
            if (hint.contains(e.target)) return;
            if (e.target && e.target.closest && e.target.closest('#btn-hint')) return;
            hint.classList.remove('show');
        }, true);
    }

    // ---------------------------------------------------------------- 启动

    function start() {
        injectPanelCss();
        watchPanelGeometry();
        wireButtons();
        // 先取数据再加载脚本：脚本同步初始化，迟于数据写入才画得出曲线
        var boot = loadBootstrap().catch(function (e) {
            console.warn('[dc] 服务端接口不可用：', e);
            renderStatus(null, readHistory().length, e.message || String(e));
        });
        // dc: 网页版数据以服务端为准 —— 脚本不再自己抓上游、自己写历史（省 CPU，也不会再和张冠李戴的历史打架）
        window.__dcServerMode = true;
        boot.then(function () {
            loadUserscript();
        });
    }

    start();

    // 状态栏 60 秒一刷；榜单名字 10 分钟一刷（跟脚本自己的采样节奏一致）
    setInterval(refreshMeta, 60 * 1000);
    setInterval(refreshBoard, 10 * 60 * 1000);
    setTimeout(function () { refreshBoard(); }, 3000);

    // ★ dc: 切标签用 visibilitychange，切窗口用 blur/focus；回来时只比对 meta，真有更新才重画。
    document.addEventListener('visibilitychange', function () {
        if (document.visibilityState === 'hidden') notePageAway();
        else refreshAfterAway();
    });
    window.addEventListener('blur', notePageAway);
    window.addEventListener('focus', refreshAfterAway);
    window.addEventListener('pagehide', notePageAway);
    window.addEventListener('pageshow', function (e) {
        if (e.persisted) refreshAfterAway();   // 从 BFCache 回来
    });

})();
