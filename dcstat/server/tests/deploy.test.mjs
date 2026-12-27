// SPDX-License-Identifier: AGPL-3.0-or-later
// Pre-deployment checks: engine polling can be switched off with no outbound
// request to release.json / GitHub Releases, the CORS default admits the
// official https://stats.wfsim.app origin, /api/engine-events answers empty
// while polling is off, and a malformed percent-encoded static URL returns 400.
//
//   node --test server/tests/deploy.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn } from "node:child_process";
import http from "node:http";
import https from "node:https";

const require = createRequire(import.meta.url);
const core = require("../core.js");
const { loadConfig } = require("../config.js");
const serverDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoDir = resolve(serverDir, "..");
const sample = resolve(serverDir, "data", "sample.json");

test("config exposes the deployment defaults and environment overrides", () => {
    const c0 = loadConfig({ DC_CONFIG: join(tmpdir(), "no-such-dc-config.json") }, []);
    assert.equal(c0.basePath, "");
    assert.equal(c0.engineEnabled, false, "engine polling is off by default");
    assert.deepEqual(c0.allowOrigins, [
        "https://wfsim.app",
        "https://www.wfsim.app",
        "https://stats.wfsim.app"
    ]);

    const off = loadConfig({ DC_CONFIG: join(tmpdir(), "no-such-dc-config.json"), DC_ENGINE_ENABLED: "0" }, []);
    assert.equal(off.engineEnabled, false);

    const on = loadConfig({
        DC_CONFIG: join(tmpdir(), "no-such-dc-config.json"),
        DC_ENGINE_ENABLED: "1",
        DC_ENGINE_POLL_MS: "60000"
    }, []);
    assert.equal(on.engineEnabled, true);
    assert.equal(on.enginePollMs, 60000);

    const zero = loadConfig({
        DC_CONFIG: join(tmpdir(), "no-such-dc-config.json"),
        DC_ENGINE_ENABLED: "1",
        DC_ENGINE_POLL_MS: "0"
    }, []);
    assert.equal(zero.enginePollMs, 0);
    assert.equal(zero.engineEnabled, false, "enginePollMs 0 disables polling");

    const origins = loadConfig({
        DC_CONFIG: join(tmpdir(), "no-such-dc-config.json"),
        DC_ALLOW_ORIGINS: "https://a.example, https://b.example"
    }, []);
    assert.deepEqual(origins.allowOrigins, ["https://a.example", "https://b.example"]);
});

test("disabled engine makes no request to release.json or GitHub while sampling starts", async () => {
    const calls = [];
    const originalGet = https.get;
    https.get = (url, options, cb) => {
        calls.push(String(url));
        const res = { statusCode: 500, resume() {} };
        const req = { on() {}, destroy() {} };
        setImmediate(() => { if (typeof cb === "function") cb(res); });
        return req;
    };
    const tmp = mkdtempSync(join(tmpdir(), "dc-eng-"));
    try {
        const cfg = loadConfig({
            DC_CONFIG: join(tmpdir(), "no-such-dc-config.json"),
            DC_DATA: join(tmp, "state.json"),
            DC_LOG: join(tmp, "server.log")
        }, []);
        assert.equal(cfg.engineEnabled, false);
        core.configure(Object.assign({}, cfg, { demo: false, sampleMs: 3600e3 }));
        assert.equal(core.engineDisabled(), true);
        core.start();
        await core.pollEngine();
        await new Promise(r => setTimeout(r, 100));
    } finally {
        https.get = originalGet;
    }
    assert.equal(calls.some(u => /release\.json|api\.github\.com/.test(u)), false,
        "no release/GitHub request may leave the process: " + calls.join(", "));
});

function freePort() {
    return new Promise((resolvePort, reject) => {
        const s = http.createServer();
        s.on("error", reject);
        s.listen(0, "127.0.0.1", () => {
            const port = s.address().port;
            s.close(() => resolvePort(port));
        });
    });
}

function request(port, path, opts = {}) {
    return new Promise((resolveReq, reject) => {
        const req = http.request({
            host: "127.0.0.1",
            port,
            path,
            method: opts.method || "GET",
            headers: opts.headers || {}
        }, res => {
            let body = "";
            res.on("data", c => { body += c; });
            res.on("end", () => resolveReq({ status: res.statusCode, headers: res.headers, body }));
        });
        req.on("error", reject);
        req.end();
    });
}

async function waitHealthy(port, child) {
    const deadline = Date.now() + 8000;
    while (Date.now() < deadline) {
        if (child.exitCode != null) throw new Error("server exited early with " + child.exitCode);
        try {
            const r = await request(port, "/api/health");
            if (r.status === 200) return;
        } catch (e) { /* not listening yet */ }
        await new Promise(r => setTimeout(r, 80));
    }
    throw new Error("server did not become healthy");
}

test("root mount serves the page, engine-events answers empty, malformed URL is 400", async () => {
    const port = await freePort();
    const child = spawn(process.execPath, ["server.js"], {
        cwd: serverDir,
        env: Object.assign({}, process.env, {
            DC_DEMO: "1",
            DC_DATA: sample,
            DC_SITE: resolve(repoDir, "site"),
            DC_PORT: String(port),
            DC_HOST: "127.0.0.1",
            DC_ENGINE_ENABLED: "0"
        }),
        stdio: ["ignore", "ignore", "pipe"]
    });
    let stderr = "";
    child.stderr.on("data", c => { stderr += c; });
    try {
        await waitHealthy(port, child);

        const root = await request(port, "/");
        assert.equal(root.status, 200);
        assert.ok(root.body.includes('src="shim.js'), "page loads shim.js by relative path");

        const events = await request(port, "/api/engine-events");
        assert.equal(events.status, 200);
        assert.deepEqual(JSON.parse(events.body), { ok: true, events: [], info: null, updatedAt: null });

        const bad = await request(port, "/%E0%A4%A");
        assert.equal(bad.status, 400, "malformed percent-encoding must not 500");

        const meta = await request(port, "/api/meta");
        assert.equal(meta.status, 200);
        assert.equal(JSON.parse(meta.body).demo, true);

        const cors = await request(port, "/api/meta", {
            method: "OPTIONS",
            headers: { Origin: "https://stats.wfsim.app" }
        });
        assert.equal(cors.status, 204);
        assert.equal(cors.headers["access-control-allow-origin"], "https://stats.wfsim.app");

        const rejected = await request(port, "/api/meta", {
            method: "OPTIONS",
            headers: { Origin: "https://evil.example" }
        });
        assert.equal(rejected.status, 403);
        assert.equal(rejected.headers["access-control-allow-origin"], undefined);
    } finally {
        child.kill();
        await new Promise(r => setTimeout(r, 150));
        if (stderr && child.exitCode == null) child.kill("SIGKILL");
    }
});
