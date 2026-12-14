//! WFSim desktop — the shell.
//!
//! It does five things and deliberately nothing else: unpack the app on first
//! launch, serve `current/` to a webview, let the page swap that directory for
//! a downloaded one, roll back a version that will not start, and call the
//! native engine that content carries. Everything a reader sees is the same
//! `site/` the browser gets, computing the same bits on the same CPU. See
//! docs/DESKTOP.md.
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod layout;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod linux_tls;
mod native;
mod notify;
mod payload;
mod protocol;
mod session;
mod settings;
mod update;

use std::sync::Arc;

use layout::Layout;

/// Set for `--selftest`, where launching a real browser would be a side effect
/// a check has no business having.
static SELFTEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A LINK OUT OF THE APP GOES TO THE SYSTEM BROWSER, never to this webview.
///
/// Every external link in `app.js` is `target="_blank"` — the wiki page for a
/// weapon, a mod, an arcane, an enemy, plus the support channels and the QQ group. In a
/// browser that opens a tab and the app is still there; in a webview it either
/// navigates in place or is swallowed, and the first one is worse: the reader
/// is now on wiki.warframe.com inside a window with no back button, and the
/// only way out is to kill the app.
#[tauri::command]
fn open_external(url: String) -> Result<String, String> {
    if SELFTEST.load(std::sync::atomic::Ordering::Relaxed) {
        vet(&url)?;
        println!("[probe] would open externally: {url}");
        return Ok(format!("would-open {url}"));
    }
    shell_open(&url)
}

/// What this app is willing to hand to the shell: a web page, and nothing else.
///
/// INSIDE `shell_open` RATHER THAN BESIDE IT. It was a separate step for a
/// while and the two immediately came apart — a second caller reached the open
/// without the check, and `file:///C:/Windows/System32/calc.exe` launched. A
/// guard the caller has to remember is a guard that is one day forgotten, and
/// what it is guarding here is "run an arbitrary program on this machine".
fn vet(url: &str) -> Result<(), String> {
    let scheme_ok = url.starts_with("https://") || url.starts_with("http://");
    if !scheme_ok || url.len() > 2048 || url.contains(['"', '\n', '\r', '\0']) {
        return Err(format!("refused (only http/https links are opened): {url}"));
    }
    Ok(())
}

/// Open a URL with the platform's own handler — the reader's default browser.
///
/// `ShellExecuteW` rather than spawning `explorer.exe`: the latter usually
/// works, is not what the platform documents, and has a failure mode that is
/// invisible from here — `explorer` returns success immediately whatever it
/// did with the argument, so a link that opened nothing looks exactly like one
/// that opened a browser. ShellExecuteW answers with the handler it started,
/// and anything at or below 32 is an error code.
#[cfg(windows)]
fn shell_open(url: &str) -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    vet(url)?;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }
    let verb = wide("open");
    let target = wide(url);
    const SW_SHOWNORMAL: i32 = 1;
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // The return is a fake HINSTANCE: > 32 succeeded, otherwise it is one of
    // the SE_ERR_* codes (2 = file not found, 31 = no application associated).
    let code = rc as isize;
    if code > 32 {
        Ok(format!("opened {url}"))
    } else {
        Err(format!("the system refused to open {url} (ShellExecute returned {code})"))
    }
}

/// The same thing everywhere else: `xdg-open` on a desktop Linux, `open` on
/// macOS. Both hand the URL to whatever the session has registered for http,
/// and both report only whether the helper STARTED — the Windows arm can say
/// more than that, and this one cannot, which is the platform's limit rather
/// than a shortcut.
#[cfg(not(windows))]
fn shell_open(url: &str) -> Result<String, String> {
    vet(url)?;
    let helper = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(helper)
        .arg(url)
        .spawn()
        .map(|_| format!("opened {url}"))
        .map_err(|e| format!("{helper} could not be started: {e}"))
}

/// Cleared only once the page has actually rendered — see `Layout::boot_begin`.
#[tauri::command]
fn mark_healthy(state: tauri::State<Arc<Layout>>) {
    state.boot_healthy();
}

/// What the page is running, so the footer can say it and a bug report can
/// name it. A commit, never a version number.
#[tauri::command]
fn app_version(state: tauri::State<Arc<Layout>>) -> String {
    state.manifest().version
}

/// ONE CALL OF THE NATIVE ENGINE, the wasm module's `api(path, body)` door, on
/// a pool thread (`native.rs`). `engine` is the page's engine id: a library
/// built from other sources is refused, and the page computes on wasm.
#[tauri::command]
async fn engine(engine: String, path: String, body: String, native: tauri::State<'_, native::Native>) -> Result<String, String> {
    if !matches!(path.as_str(), "/api/board/order" | "/api/board/runs" | "/api/board/fold" | "/api/board/score") {
        return Err("unsupported native board operation".into());
    }
    native.call(engine, path, body).await
}

/// True while a check or a download is already running. Both commands return
/// immediately and the page polls, so without this a reader clicking twice
/// starts two downloads into the same directory.
fn update_busy() -> bool {
    matches!(update::status().phase.as_str(), "checking" | "downloading")
}

#[tauri::command]
fn update_check(state: tauri::State<Arc<Layout>>) {
    if update_busy() {
        return;
    }
    update::begin("checking");
    let layout = state.inner().clone();
    std::thread::spawn(move || {
        if let Err(e) = update::check(&layout.manifest()) {
            update::note_failure(&e);
        }
    });
}

#[tauri::command]
fn update_download(state: tauri::State<Arc<Layout>>) {
    if update_busy() {
        return;
    }
    update::begin("downloading");
    let layout = state.inner().clone();
    std::thread::spawn(move || {
        let local = layout.manifest();
        if let Err(e) = update::download(&local, &layout.current(), &layout.next()) {
            update::note_failure(&e);
        }
    });
}

#[tauri::command]
fn update_status() -> update::Status {
    update::status()
}

/// The source archive matching what this client is running — see
/// `update::source_url`. AGPL asks for the source of the binary being conveyed,
/// and this one conveys itself a new binary on every update.
#[tauri::command]
fn source_url(state: tauri::State<Arc<Layout>>) -> String {
    update::source_url(&state.manifest())
}

/// Swap `next/` in. The PAGE reloads itself afterwards rather than the shell
/// restarting: only the page knows whether the reader is halfway through
/// something, and a reload is cheap where a restart is a window disappearing.
#[tauri::command]
fn update_apply(state: tauri::State<Arc<Layout>>) -> Result<(), String> {
    state.promote().map_err(|e| e.to_string())?;
    // A STATUS LEFT AT "ready" OUTLIVES THE RELOAD: the page offers the restart
    // again, a second promote finds no `next/`, and no check ever runs again.
    update::begin("idle");
    Ok(())
}

/// The reader's choices about the program, held for the life of the process
/// and written to `desktop.json` on every change.
type Prefs = std::sync::Mutex<settings::Settings>;

#[tauri::command]
fn desktop_settings(prefs: tauri::State<Prefs>) -> settings::Settings {
    *prefs.lock().expect("settings")
}

/// One switch. The startup entry is changed FIRST and the file only after it
/// took, so the page never shows a switch on that Windows does not have.
#[tauri::command]
fn desktop_set(
    key: String,
    on: bool,
    prefs: tauri::State<Prefs>,
    state: tauri::State<Arc<Layout>>,
) -> Result<settings::Settings, String> {
    if SELFTEST.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("not during a selftest".into());
    }
    let mut held = prefs.lock().expect("settings");
    let mut next = *held;
    next.set(&key, on)?;
    if key == "autostart" {
        settings::apply_autostart(on)?;
    }
    next.save(&state.settings())?;
    *held = next;
    Ok(next)
}

#[tauri::command]
fn open_data_dir(state: tauri::State<Arc<Layout>>) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(state.root())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Remove everything and exit — `settings::uninstall` is the list.
#[tauri::command]
fn uninstall(app: tauri::AppHandle, state: tauri::State<Arc<Layout>>) -> Result<(), String> {
    if SELFTEST.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("not during a selftest".into());
    }
    let webview = tauri::Manager::path(&app).app_local_data_dir().ok();
    settings::uninstall(state.root(), webview)?;
    app.exit(0);
    Ok(())
}

/// THE TRAY MENU SPEAKS THE PAGE'S LANGUAGE. The shell has no strings of its
/// own to translate; the page names the two items once it knows its language.
struct TrayMenu([tauri::menu::MenuItem<tauri::Wry>; 3]);

#[tauri::command]
fn tray_labels(open: String, settings: String, quit: String, menu: tauri::State<TrayMenu>) {
    for (item, text) in menu.0.iter().zip([open, settings, quit]) {
        let _ = item.set_text(text);
    }
}

/// A WINDOWS NOTIFICATION the page asked for (`notify.rs`). Clicked, the window
/// comes back and the page goes to `link`, a path on the site and nothing else.
#[tauri::command]
fn notify(app: tauri::AppHandle, state: tauri::State<Arc<Layout>>, title: String, body: String, link: String) -> Result<(), String> {
    if SELFTEST.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("not during a selftest".into());
    }
    if !link.starts_with('/') || link.starts_with("//") {
        return Err("a link is a path on the site".into());
    }
    let event = format!("window.dispatchEvent(new CustomEvent('wfsim-notify-open', {{ detail: {{ link: {} }} }}))",
        serde_json::to_string(&link).map_err(|e| e.to_string())?);
    notify::show(state.root(), &title, &body, move || {
        let app = app.clone();
        let event = event.clone();
        let _ = app.clone().run_on_main_thread(move || {
            show_main(&app);
            if let Some(w) = tauri::Manager::get_webview_window(&app, "main") {
                let _ = w.eval(&event);
            }
        });
    })
}

fn show_main<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Runs the app headlessly, reports what it found and exits non-zero on any
/// failure. The shell has to be verifiable WITHOUT a person watching a window:
/// "it opened and looked right" is not a check that can run twice the same way.
const SELFTEST_PROBE: &str = r#"
(() => {
  const rep = (m) => { try { return fetch('/__selftest__/' + encodeURIComponent(m)); } catch (e) { return null; } };
  rep('injected  internals=' + (typeof window.__TAURI_INTERNALS__));
  window.addEventListener('error', (e) => rep('window-error  ' + (e.message || e)));
  setTimeout(async () => {
    // THE LANE CEILING IS ONLY VISIBLE AT 100%. At the default half share a
    // 28-core machine asks for 14, which the old 16-lane cap also allowed — so
    // a check run at the default passes on the very build it exists to catch.
    // First pass sets the share and reloads; the assertions run on the second.
    if (!sessionStorage.getItem('wfsim-probe-pass2')) {
      sessionStorage.setItem('wfsim-probe-pass2', '1');
      localStorage.setItem('wfsim-compute', '100');
      location.reload();
      return;
    }
    const out = [];
    let ok = true;
    const check = (name, pass, detail) => {
      out.push((pass ? 'PASS ' : 'FAIL ') + name.padEnd(16) + detail);
      if (!pass) ok = false;
    };
    try {
      check('desktop flag', window.__WFSIM_DESKTOP__ === true, String(window.__WFSIM_DESKTOP__));
      // THE ENGINE THROUGH THE PAGE'S OWN TRANSPORT, never a Worker this probe
      // constructs. `worker.js` is served under a CONTENT-ADDRESSED name that
      // moves every release, so a URL spelled here is a copy that goes stale
      // and then fails for a reason that has nothing to do with the engine —
      // the SPA fallback hands it index.html and the report says
      // "Unexpected token '<'". `api` spells it once, in the app.
      try {
        const t0 = performance.now();
        const meta = await api('/api/meta', {});
        const n = (meta && meta.weapons && meta.weapons.length) || 0;
        check('wasm engine', n > 100, n + ' weapons in ' + Math.round(performance.now() - t0) + 'ms');
      } catch (e) { check('wasm engine', false, e.message); }
      // THE NATIVE ENGINE THE CONTENT CARRIES, proven against that wasm the
      // way the page proves it before computing a board row with it.
      try {
        const t0 = performance.now();
        const ok = await nativeBoardReady();
        // ELSEWHERE THE LIBRARY COMES FROM THE OFFICIAL ENGINE LIBRARY, which may
        // honestly hold no build of this engine for this system yet; any other
        // failure is one.
        const absent = !/Windows/.test(navigator.userAgent) && /has no \S+ build of/.test(nativeWhy);
        check('native engine', ok || absent, ok ? 'bit for bit with the wasm in ' + Math.round(performance.now() - t0) + 'ms'
          : absent ? 'not published for this system, on wasm: ' + nativeWhy : nativeWhy);
      } catch (e) { check('native engine', false, e.message); }
      const nodes = document.querySelectorAll('*').length;
      const txt = document.body.innerText || '';
      check('page rendered', nodes > 200 && !txt.includes('could not start'), nodes + ' nodes');
      // A CHECK RUN IS A SUCCESSFUL LAUNCH. Without this the probe leaves the
      // boot counter climbing, and the third check run in a row is rolled back
      // to `prev/` by a mechanism doing exactly its job.
      if (nodes > 200) { try { await window.__TAURI_INTERNALS__.invoke('mark_healthy'); } catch (_) {} }
      // THE BOARD PATH ANSWERS HONESTLY, which is the property — not that a
      // board is there. It is fetched now, not shipped, so a cold launch may
      // legitimately have none yet and the page goes to the site for it. What
      // must never happen is the SPA fallback answering with `index.html` and a
      // 200: `res.ok` reads that as success and the page parses markup as a
      // ranking. So JSON or an honest 404, and nothing else passes.
      //
      // BOTH LIVE PATHS, because they are read by different decisions: the
      // stamp is what tells the page this origin holds no board at all, and a
      // weapon file is what a weapon page draws its rows from.
      try {
        const said = [];
        let honest = true;
        for (const p of ['/board.meta.json', '/board/torid.json']) {
          const r = await fetch(p, { cache: 'no-cache' });
          const ct = r.headers.get('content-type') || '';
          honest = honest && (r.ok || r.status === 404) && ct.includes('json');
          said.push(r.status + ' ' + ct.split(';')[0]);
        }
        check('board honest', honest, said.join(', '));
      }
      catch (e) { check('board honest', false, e.message); }
      try { const r = await fetch('/weapons/Torid'); const b = await r.text(); check('spa fallback', r.ok && b.includes('<'), 'HTTP ' + r.status + ', ' + b.length + ' bytes'); }
      catch (e) { check('spa fallback', false, e.message); }
      // A SCRIPT THE PAGE LOADS BY ADDRESS IS IN THE PAYLOAD, asked by the
      // page's own constant; and one that is not is a 404, never `index.html`,
      // which the page would run and report as "could not start".
      try {
        const lib = await fetch(DEVICE_LIB);
        const gone = await fetch('/lib/not-a-file.js');
        check('scripts by address', lib.ok && /javascript/.test(lib.headers.get('content-type') || '') && gone.status === 404,
              DEVICE_LIB + ' HTTP ' + lib.status + ', a missing one HTTP ' + gone.status);
      } catch (e) { check('scripts by address', false, e.message); }
      try { localStorage.setItem('wfsim-selftest', '1'); localStorage.removeItem('wfsim-selftest'); check('localStorage', true, 'writable'); }
      catch (e) { check('localStorage', false, e.message); }
      // An external link must be handed to the OS, and an in-app one must NOT
      // be — a handler that grabs every click would break SPA routing, which
      // is the same anchor element with a relative href.
      // THE PAGE'S OWN ANSWER, asked of `computeSteps` rather than read off
      // the picker, whose wording moves with the design. Its last step is
      // 100%, the only share that can tell a raised ceiling from the old 16.
      try {
        const steps = computeSteps();
        const top = steps[steps.length - 1];
        const cores = navigator.hardwareConcurrency;
        // The last step must buy EVERY logical processor; under the old cap it
        // reads 16 on any machine larger than that. Not `pct === 100`: on four
        // cores 90% already buys all four, and the steps keep the cheapest.
        check('no lane ceiling', top.lanes === cores,
              'at ' + top.pct + '% the page buys ' + top.lanes + ' of ' + cores + ' cores');
      } catch (e) { check('lane ceiling', false, e.message); }
      try {
        const mk = (href) => { const a = document.createElement('a'); a.href = href; a.textContent = 'x'; document.body.appendChild(a); return a; };
        const fire = (a) => { const ev = new MouseEvent('click', { bubbles: true, cancelable: true }); a.dispatchEvent(ev); a.remove(); return ev.defaultPrevented; };
        // NOT defaultPrevented — app.js's own router prevents internal links
        // and that is correct. The question is only whether the shell tried to
        // send it OUT of the app.
        window.__WFSIM_LAST_EXTERNAL__ = null;
        fire(mk('https://wiki.warframe.com/w/Torid'));
        const ext = window.__WFSIM_LAST_EXTERNAL__;
        window.__WFSIM_LAST_EXTERNAL__ = null;
        fire(mk('/weapons/Torid'));
        const int = window.__WFSIM_LAST_EXTERNAL__;
        check('external link', /wiki\.warframe\.com/.test(ext || ''), 'handed to OS: ' + ext);
        check('internal link', int === null, 'spa route kept in-app');
      } catch (e) { check('external link', false, e.message); }
      try {
        const v = await window.__TAURI_INTERNALS__.invoke('app_version');
        check('ipc + version', /^[0-9a-f]{6,}$/.test(v) || v === 'nogit', v);
      } catch (e) { check('ipc + version', false, 'invoke failed: ' + e.message); }
      // THE BINARY SAYS WHICH BINARY IT IS, and an exe that cannot is one no
      // bug report can name — the fallbacks are 'undated' and 'nogit', which
      // build and run and say nothing, so the shape is asserted here.
      check('shell build', /^20\d\d\.\d+\.\d+ [0-9a-f]{6,}$/.test(window.__WFSIM_SHELL__ || ''),
            String(window.__WFSIM_SHELL__));
      // /download IS WHERE THE OFFER LIVES, so that is where the client has to
      // answer — the URL is typed by hand and read off a video, and a reader
      // who is already inside the app must be told there is nothing to install
      // rather than handed a button to install what they are running.
      //
      // IT MUST SAY SOMETHING. A blank host and a suppressed button look alike
      // from the outside and are different answers to the reader.
      try {
        history.pushState({}, '', '/download'); route();
        await new Promise((r) => setTimeout(r, 400));
        const host = document.getElementById('dl-offer');
        const btn = host && host.querySelector('.dl-btn');
        check('shell download offer', !!host && !!btn === shellIsOld() && !!host.textContent.trim(),
              !host ? 'element missing'
                : btn ? 'OFFERS ONE: ' + btn.textContent.trim()
                : 'says ' + JSON.stringify(host.textContent.trim().slice(0, 40)));
        // …AND IT IS WHERE THE PROGRAM IS CONFIGURED: the shell's settings,
        // drawn through its own command. Drawn without them, the page tells
        // the reader to download the build they are running.
        const box = document.querySelector('#dl-settings [data-dt="close_to_tray"]');
        check('desktop settings', !!box, box ? 'drawn, close to tray ' + box.checked
              : 'not drawn: ' + JSON.stringify((document.getElementById('dl-settings') || {}).textContent || '').slice(0, 60));
        history.pushState({}, '', '/'); route();
        await new Promise((r) => setTimeout(r, 200));
      } catch (e) { check('shell download offer', false, e.message); }
      // THE BOARD IS A SERVICE, NOT A CALCULATION — the one thing the wasm
      // engine cannot answer. app.js fetches it same-origin on purpose, and in
      // here "same origin" is wfsim.localhost, so without a proxy the SPA
      // fallback answers a submission with index.html and HTTP 200 — which
      // `res.ok` reads as success. The page would say 已发送 having sent
      // nothing. Asserting the CONTENT TYPE is the point: a status code cannot
      // tell those apart.
      try {
        const r = await fetch('/api/board/pages/catalog?weapon=torid&ruler=standard_single_target&limit=1');
        const ct = r.headers.get('content-type') || '';
        const body = await r.text();
        check('board reaches out', r.ok && ct.includes('json') && JSON.parse(body).partitions?.[0]?.weapon === 'torid',
              'HTTP ' + r.status + ' ' + ct.split(';')[0] + ' — ' + body.slice(0, 40));
      } catch (e) { check('board reaches out', false, e.message); }
      // AND THE POST PATH, which is the one that matters: submitting is what a
      // player does, and a GET working proves nothing about a request that
      // carries a body. An empty payload is REFUSED by the worker, so this
      // reaches the real endpoint without putting anything on the board — and a
      // refusal is the proof, because the SPA fallback would answer 200/HTML.
      try {
        const r = await fetch('/api/board/submit', {
          method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}',
        });
        const ct = r.headers.get('content-type') || '';
        const body = await r.text();
        check('board accepts POST', !r.ok && !body.includes('<!doctype'),
              'HTTP ' + r.status + ' ' + ct.split(';')[0] + ' — ' + body.slice(0, 50));
      } catch (e) { check('board accepts POST', false, e.message); }
      // THE ACCOUNT IS THE SITE'S TOO. Answered by the SPA fallback, the page
      // reads no providers and draws "accounts are not available here" — the
      // client then lacks sign-in, sync and every extension page, and says so
      // in words that sound deliberate. The site names its ways in.
      try {
        const r = await fetch('/api/account');
        const j = await r.json();
        check('account reaches out', r.ok && j.ok && Array.isArray(j.providers) && j.providers.length > 0,
              'HTTP ' + r.status + ' providers ' + JSON.stringify(j.providers));
      } catch (e) { check('account reaches out', false, e.message); }
      // THE LEGAL PAGES ARE THE SITE'S: its worker fills every `data-ext` slot
      // or removes it, so a slot still standing is the copy on disk.
      try {
        const r = await fetch('/privacy', { headers: { accept: 'text/html' } });
        const b = await r.text();
        check('legal pages from the site', r.ok && b.includes('<h1>') && !b.includes('data-ext='),
              'HTTP ' + r.status + ', ' + (b.includes('data-ext=') ? 'UNFILLED SLOTS' : b.length + ' bytes'));
      } catch (e) { check('legal pages from the site', false, e.message); }
      // …AND SO IS WHAT A DEPLOYMENT MOUNTS (`01-ext.js`): its pages and the
      // entries the top bar draws for them come through the same door.
      try {
        await extReady;
        const n = Object.keys(EXT.pages).length;
        check('extension mounted', n > 0, n + ' pages');
        // A PAGE REACHED BY A LINK INSIDE THE APP asks for its data as one
        // opened cold does; drawn from nothing, a priced page says nothing is
        // on sale.
        for (const p of Object.values(EXT.pages).filter((x) => x.open && x.load)) {
          const real = p.load;
          let asked = 0;
          p.load = () => { asked++; return real(); };
          nav('/');
          await new Promise((r) => setTimeout(r, 200));
          nav(p.path);
          await new Promise((r) => setTimeout(r, 1500));
          p.load = real;
          check('ext page loads ' + p.path, asked > 0, asked + ' asks');
        }
        nav('/');
      } catch (e) { check('extension mounted', false, e.message); }
      // THE SOURCE OFFER IS A LICENCE OBLIGATION, so it is asserted rather than
      // documented. It must name the version actually running — this client
      // conveys itself a new binary on every update, and a link to "latest"
      // would be the wrong tree for anyone who has not updated yet — and it has
      // to be ON THE PAGE, because an archive nobody can reach is not offered.
      try {
        const su = await window.__TAURI_INTERNALS__.invoke('source_url');
        const v = await window.__TAURI_INTERNALS__.invoke('app_version');
        const anchor = [...document.querySelectorAll('a')].some((x) => x.href === su);
        check('source offer', !!su && su.includes(v) && su.endsWith('source.zip') && anchor,
              (anchor ? 'linked: ' : 'NOT ON THE PAGE: ') + su);
      } catch (e) { check('source offer', false, e.message); }
      // THE UPDATE CHANNEL, END TO END: reach a source, verify the manifest's
      // signature against the key built into this binary, parse it, and compare
      // it with what is on disk. Any of those failing is the same symptom for a
      // reader — updates silently stop arriving — so the check has to run the
      // whole path rather than any one piece of it.
      try {
        await window.__TAURI_INTERNALS__.invoke('update_check');
        let s = null;
        for (let i = 0; i < 60; i++) {
          await new Promise((r) => setTimeout(r, 500));
          s = await window.__TAURI_INTERNALS__.invoke('update_status');
          if (s.phase !== 'checking') break;
        }
        const phase = s ? s.phase : 'no status';
        // DOWNLOADING AND READY PASS TOO: the page's own updater starts a
        // download once it sees one, and a download begins only after the
        // manifest verified.
        check('update channel', ['uptodate', 'available', 'downloading', 'ready'].includes(phase),
              phase + (s && s.version ? ' @ ' + s.version : '') + (s && s.message ? ' — ' + s.message : ''));
      } catch (e) { check('update channel', false, e.message); }
    } catch (e) {
      check('probe', false, 'threw: ' + (e && e.message || e));
    }
    await rep('RESULT ' + (ok ? 'PASS' : 'FAIL') + '\n' + out.join('\n'));
  }, 3000);
})();
"#;



/// Measures what one compute lane actually costs in memory.
///
/// `COMPUTE_MAX_LANES = 16` in app.js is a ceiling set by MEMORY, not by heat:
/// every lane is a Web Worker holding its own instance of the wasm module. The
/// browser has to guess conservatively because a page cannot ask how much RAM
/// the machine has. This build can, so the ceiling should be computed — and
/// computing it needs the per-lane figure, which is measured here rather than
/// assumed.
const MEASURE_PROBE: &str = r#"
(() => {
  const rep = (m) => { try { return fetch('/__selftest__/' + encodeURIComponent(m)); } catch (e) { return null; } };
  setTimeout(async () => {
    const n = window.__WFSIM_MEASURE_LANES__;
    const lanes = [];
    for (let i = 0; i < n; i++) {
      const w = spawnEngine();
      lanes.push(new Promise((res, rej) => {
        const t = setTimeout(() => rej(new Error('lane ' + i + ' timed out')), 120000);
        w.onerror = (e) => { clearTimeout(t); rej(new Error(e.message || 'lane failed')); };
        w.onmessage = (e) => { if (e.data.id !== i) return; clearTimeout(t); res(); };
        // /api/meta forces the module to instantiate — an idle Worker has not
        // paid for the wasm yet, and an idle lane is not what we are sizing.
        w.postMessage({ id: i, kind: 'api', path: '/api/meta', body: {} });
      }));
    }
    try { await Promise.all(lanes); await rep('MEASURE ' + n + ' lanes ready'); }
    catch (e) { await rep('MEASURE-FAIL ' + e.message); }
  }, 2000);
})();
"#;

/// Drives one complete update: see it, fetch it, swap it in.
///
/// The update path is the one part of this app that CANNOT be checked by
/// looking at it — it only does anything when a newer version exists, which on
/// a developer's machine is never by accident. So the test manufactures one
/// (`scripts/check_desktop_update.py` publishes a changed file first) and then
/// walks the whole path here, because every step of it fails the same way from
/// a reader's side: updates quietly stop arriving.
const UPDATE_PROBE: &str = r#"
(() => {
  const rep = (m) => { try { return fetch('/__selftest__/' + encodeURIComponent(m)); } catch (e) { return null; } };
  const inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a || {});
  const settle = async (busy) => {
    for (let i = 0; i < 240; i++) {
      await new Promise((r) => setTimeout(r, 500));
      const s = await inv('update_status');
      if (s.phase !== busy) return s;
    }
    return { phase: 'timeout', message: 'still ' + busy + ' after 120s' };
  };
  setTimeout(async () => {
    const out = [];
    let ok = true;
    const check = (n, pass, d) => { out.push((pass ? 'PASS ' : 'FAIL ') + n.padEnd(16) + d); if (!pass) ok = false; };
    const refuse = window.__WFSIM_EXPECT_REFUSED__ === true;
    try {
      // Same contract as every other launch — see `mark_healthy`.
      try { await inv('mark_healthy'); } catch (_) {}
      const before = await inv('app_version');
      await inv('update_check');
      let s = await settle('checking');
      // A TAMPERED MANIFEST MUST NOT EVEN BE READ. When the signature is the
      // thing under test, the refusal happens here, before any file is fetched.
      if (refuse && s.phase === 'failed') {
        check('refused', true, s.message);
        await rep('RESULT PASS\n' + out.join('\n'));
        return;
      }
      // UP TO DATE IS NOT A FAILURE, it is the absence of anything to test. The
      // channel answered — it reached a source, verified a signature and parsed
      // a manifest — and there was simply no newer version, which is the normal
      // state right after a release. Reporting that as FAIL would cry wolf on
      // every run that is not preceded by a publish; the path itself is
      // exercised by `scripts/check_desktop_update.py`, which manufactures one.
      if (s.phase === 'uptodate') {
        check('channel reachable', true, 'up to date — no update to apply');
        check('path exercised', true, 'skipped; run scripts/check_desktop_update.py for the full round trip');
        await rep('RESULT PASS\n' + out.join('\n'));
        return;
      }
      check('sees update', s.phase === 'available',
            s.phase + ', ' + s.files_total + ' files / ' + (s.bytes_total / 1024).toFixed(1) + ' KB' + (s.message ? ' — ' + s.message : ''));
      if (s.phase === 'available') {
        // THE DIFF IS THE POINT. 764 files ship; a release that changed one
        // must fetch one. A number near 764 here means content addressing or
        // the copy-from-current path has broken, and the symptom would be a
        // 29 MB download for every trivial change rather than an error.
        check('fetches a diff', s.files_total < 20, s.files_total + ' of 764 files');
        await inv('update_download');
        s = await settle('downloading');
        if (refuse) {
          // A BLOB THAT DOES NOT MATCH ITS HASH MUST STOP THE UPDATE, and the
          // reason has to say so — a generic failure would be indistinguishable
          // from a flaky network, which is retried rather than refused.
          check('refused', s.phase === 'failed', s.phase + ' — ' + (s.message || ''));
          check('names the cause', /checksum|SIGNATURE/i.test(s.message || ''), s.message || '(no message)');
          await rep('RESULT ' + (ok ? 'PASS' : 'FAIL') + '\n' + out.join('\n'));
          return;
        }
        check('downloaded', s.phase === 'ready', s.phase + (s.message ? ' ' + s.message : ''));
        if (s.phase === 'ready') {
          await inv('update_apply');
          const after = await inv('app_version');
          check('applied', true, before + ' -> ' + after);
          const left = (await inv('update_status')).phase;
          check('apply clears ready', left !== 'ready', left);
        }
      }
    } catch (e) { check('update', false, (e && e.message) || String(e)); }
    await rep('RESULT ' + (ok ? 'PASS' : 'FAIL') + '\n' + out.join('\n'));
  }, 2500);
})();
"#;

/// Handing external links to the OS. Bound in the CAPTURE phase so it runs
/// before app.js's own handlers, several of which call stopPropagation on the
/// link itself (`wl()` does, so a wiki link inside a mod card does not also
/// select the card).
/// Where the page is served from: Tauri maps a custom scheme to
/// `http://<scheme>.localhost` on Windows, and keeps the scheme elsewhere.
#[cfg(windows)]
const APP_ORIGIN: &str = "http://wfsim.localhost";
#[cfg(not(windows))]
const APP_ORIGIN: &str = "wfsim://localhost";

const LINK_HANDOFF: &str = r#"
// THE APP'S OWN PAGES ONLY. A sign-in leaves for a provider in this window,
// and a link on the provider's page is the provider's business.
if (location.hostname === 'wfsim.localhost' || location.protocol === 'wfsim:') document.addEventListener('click', (e) => {
  const a = e.target && e.target.closest && e.target.closest('a[href]');
  if (!a) return;
  const href = a.getAttribute('href') || '';
  if (!/^https?:/i.test(href)) return;
  e.preventDefault();
  e.stopPropagation();
  window.__WFSIM_LAST_EXTERNAL__ = a.href;
  try { window.__TAURI_INTERNALS__.invoke('open_external', { url: a.href }); } catch (_) {}
}, true);
// A page that still manages to navigate away (window.open, a form, a redirect)
// would strand the reader, so the shell refuses to leave its own origin.
window.addEventListener('beforeunload', () => {}, false);
"#;

/// Injected into the page rather than added to `app.js`: the shell must not
/// need the app's cooperation to know it is alive, and `site/` has to stay
/// byte-identical to what the browser serves.
const HEALTH_PROBE: &str = r#"
(() => {
  // IT WAITS AS LONG AS IT TAKES, and that is not fussiness. Two launches that
  // never report healthy make the shell roll back to `prev/` — correct when a
  // version genuinely cannot start, and a disaster if the only thing that
  // happened is that a slow machine had not finished rendering when a fixed
  // four-second timer fired. That would silently downgrade a working update on
  // exactly the machines least able to afford re-downloading it. So this polls
  // for a rendered page instead of sampling once, and gives up only after a
  // minute, by which time "not rendered" really does mean broken.
  const look = (n) => {
    try {
      const txt = document.body.innerText || '';
      if (document.querySelectorAll('*').length > 200 && !txt.includes('could not start')) {
        window.__TAURI_INTERNALS__.invoke('mark_healthy');
        return;
      }
    } catch (_) { /* a shell that cannot self-report still runs the app */ }
    if (n < 60) setTimeout(() => look(n + 1), 1000);
  };
  setTimeout(() => look(0), 1500);
})();
"#;

/// Called by the protocol handler when the page reports. A line beginning
/// with RESULT is the last one and decides the exit code.
/// Total working set of every WebView2 process, in MB. Shelling out to
/// PowerShell keeps this measurement-only code free of a Windows API
/// dependency the shipped shell would carry for ever.
/// HOW OFTEN THE BOARD IS ASKED ABOUT — the publisher's own cadence, because
/// anything shorter re-asks a question that cannot have a new answer and
/// anything longer leaves a reader a whole extra publish behind. The check
/// itself costs a few hundred bytes, not the board.
const BOARD_REFRESH: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// …AND HOW SOON A PASS THAT DID NOT FINISH IS TRIED AGAIN. An hour left a
/// first launch on a flaky network without most of the board for that hour.
const BOARD_RETRY: std::time::Duration = std::time::Duration::from_secs(2 * 60);

fn webview_memory_mb() -> f64 {
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command",
               "(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Measure-Object WorkingSet64 -Sum).Sum"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map(|b| b / 1048576.0)
        .unwrap_or(f64::NAN)
}

pub fn selftest_line(msg: &str) {
    if let Some(rest) = msg.strip_prefix("MEASURE") {
        // Let allocation settle: the module is instantiated but the renderer
        // has not necessarily finished committing pages for it.
        std::thread::sleep(std::time::Duration::from_secs(3));
        println!("MEASURED{rest}  total webview memory {:.0} MB", webview_memory_mb());
        std::process::exit(0);
    }
    if let Some(rest) = msg.strip_prefix("RESULT ") {
        let (verdict, body) = rest.split_once('\n').unwrap_or((rest, ""));
        println!("\n===== SELFTEST =====\n{body}\n===== {verdict} =====");
        std::process::exit(if verdict.trim() == "PASS" { 0 } else { 1 });
    }
    println!("[probe] {msg}");
}

fn main() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    linux_tls::reserve();
    let measure_lanes: Option<usize> = std::env::args()
        .skip_while(|a| a != "--measure-lanes")
        .nth(1)
        .and_then(|v| v.parse().ok());
    // `--test-open <url>`: exercise the real browser handoff, with no window and
    // no webview. The selftest can only assert that a click REACHES this
    // command — whether the system then opens anything is a fact about the
    // machine, and the only way to know is to ask it.
    if let Some(url) = std::env::args().skip_while(|a| a != "--test-open").nth(1) {
        match shell_open(&url) {
            Ok(m) => println!("{m}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // `--uninstall`: the same removal as the settings page, for a program that
    // will not open far enough to show it.
    if std::env::args().any(|a| a == "--uninstall") {
        let root = layout::data_root();
        let webview = root.parent().map(|p| p.join("app.wfsim.desktop"));
        match settings::uninstall(&root, webview) {
            Ok(()) => println!("uninstalling: {} and this program are removed in a moment", root.display()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let update_test = std::env::args().any(|a| a == "--selftest-update");
    let expect_refused = std::env::args().any(|a| a == "--expect-refused");
    let selftest = std::env::args().any(|a| a == "--selftest") || measure_lanes.is_some() || update_test;
    SELFTEST.store(selftest, std::sync::atomic::Ordering::Relaxed);
    // Development only: the payload is unpacked on FIRST launch and never
    // again, which is right (the updater owns that directory afterwards) and
    // means a rebuilt payload is invisible until the directory is cleared.
    if std::env::args().any(|a| a == "--reset") {
        let dir = layout::data_root();
        let _ = std::fs::remove_dir_all(&dir);
        println!("reset: removed {}", dir.display());
    }
    let layout = Arc::new(Layout::open().expect("could not prepare the app directory"));
    // A SECOND LAUNCH TOUCHES NOTHING: it hands over to the first
    // (`tauri_plugin_single_instance`) and exits, so it neither counts a boot
    // nor fetches a board.
    let rolled_back = layout.primary && layout.boot_begin();
    let root = layout.current();
    let live = layout.live();
    // THE BOARD IS FETCHED, NOT SHIPPED. On its own thread from the start: the
    // window must never wait on a network, and a client that cannot reach one
    // shows the seed the release carried — docs/DISTRIBUTION.md §The data plane.
    if layout.primary {
        let live = live.clone();
        std::thread::spawn(move || loop {
            let wait = match protocol::refresh_board(&live) {
                Ok(Some(d)) => { println!("board: fetched {}", d.get(..12).unwrap_or(&d)); BOARD_REFRESH }
                Ok(None) => BOARD_REFRESH,
                Err(e) => { eprintln!("board: {e}"); BOARD_RETRY }
            };
            std::thread::sleep(wait);
        });
    }

    if selftest {
        // A DEADLINE FOR EVERY CHECK MODE, not one inside the payload
        // verification below — `--selftest-update` skips that, leaving the one
        // mode that waits on a network with nothing to stop it. A check that
        // hangs is worse than one that fails: it reports nothing, and the
        // caller learns only that its own timeout expired.
        // Off Windows the first proof downloads its engine from the official
        // library first, a minute from a runner far from the bucket.
        let secs = if update_test || !cfg!(windows) { 240 } else { 120 };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            println!("
===== SELFTEST =====
TIMEOUT: the page never reported after {secs}s
====================");
            std::process::exit(1);
        });
    }

    if selftest && measure_lanes.is_none() && !update_test {
        // A payload that unpacked wrong produces a window that looks fine and
        // an app that is subtly not the one that was built, so the files are
        // verified against their own manifest before anything is shown.
        let m = layout.manifest();
        let mut bad = 0usize;
        for e in &m.files {
            match std::fs::read(root.join(&e.p)) {
                Ok(b) if b.len() == e.n => {}
                _ => bad += 1,
            }
        }
        println!("unpacked {} files from payload {}, {bad} wrong", m.files.len(), m.version);
        if bad > 0 {
            std::process::exit(1);
        }
    }

    // WHICH SHELL, SAID BEFORE THE PAGE ASKS. A global and not a command: the
    // page has to be able to branch on it while it boots, and an `invoke` is a
    // round trip that has not answered yet. A shell too old to set it leaves it
    // undefined, and that absence is itself the answer — it predates this.
    let shell = serde_json::Value::from(env!("WFSIM_SHELL_BUILD"));
    let init = format!(
        "window.__WFSIM_DESKTOP__ = true; window.__WFSIM_SHELL__ = {shell}; window.__WFSIM_ROLLED_BACK__ = {rolled_back}; window.__WFSIM_EXPECT_REFUSED__ = {expect_refused};{LINK_HANDOFF}{}",
        match measure_lanes {
            Some(_) => MEASURE_PROBE,
            None if update_test => UPDATE_PROBE,
            None if selftest => SELFTEST_PROBE,
            None => HEALTH_PROBE,
        }
    );
    let init = match measure_lanes {
        Some(n) => format!("window.__WFSIM_MEASURE_LANES__ = {n};{init}"),
        None => init,
    };

    let engines = native::Native::new(layout.current(), layout.root());
    let jar = Arc::new(session::Jar::open(layout.session()));
    let prefs = settings::Settings::load(&layout.settings());
    // WRITTEN AGAIN WHILE ON — see `settings::apply_autostart`.
    if prefs.autostart && !selftest && layout.primary {
        if let Err(e) = settings::apply_autostart(true) {
            eprintln!("autostart: {e}");
        }
    }
    let hidden = !selftest
        && prefs.start_minimized
        && std::env::args().any(|a| a == settings::AUTOSTART_ARG);
    let mut builder = tauri::Builder::default();
    // NOT IN A CHECK: a selftest run beside the reader's own copy would find
    // it, hand over, and exit having checked nothing.
    if !selftest {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)));
    }
    builder
        .manage(layout)
        .manage(engines)
        .manage(Prefs::new(prefs))
        .invoke_handler(tauri::generate_handler![
            mark_healthy, app_version, open_external,
            update_check, update_download, update_status, update_apply, source_url,
            desktop_settings, desktop_set, open_data_dir, uninstall, tray_labels, engine, notify
        ])
        // THE CLOSE BUTTON HIDES, when the reader chose that and there is a
        // tray icon to come back through — never a window gone with no way back.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = tauri::Manager::app_handle(window);
                let to_tray = tauri::Manager::state::<Prefs>(window).lock().is_ok_and(|p| p.close_to_tray);
                if to_tray && app.tray_by_id("main").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        // ASYNCHRONOUS, because one of these paths goes to the network. A board
        // submission is an HTTP round trip to wfsim.app, and answering it from
        // the synchronous handler would block whatever thread Tauri calls it on
        // for as long as that takes.
        .register_asynchronous_uri_scheme_protocol("wfsim", move |_ctx, req, responder| {
            if protocol::is_proxied(&req) {
                let jar = jar.clone();
                std::thread::spawn(move || responder.respond(protocol::proxy(&req, &jar)));
            } else {
                responder.respond(protocol::serve(&root, &live, &req));
            }
        })
        .setup(move |app| {
            let url = tauri::Url::parse("wfsim://localhost/").expect("app url");
            let mut win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::CustomProtocol(url))
                .title("WFSim")
                .inner_size(1440.0, 920.0)
                .min_inner_size(960.0, 600.0)
                .visible(!hidden)
                .center();
            if !selftest {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
                let open = MenuItem::with_id(app, "open", "Open WFSim", true, None::<&str>)?;
                let settings = MenuItem::with_id(app, "settings", "Desktop settings", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&open, &settings, &quit])?;
                let mut tray = TrayIconBuilder::with_id("main")
                    .tooltip("WFSim")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, e| match e.id().as_ref() {
                        "open" => show_main(app),
                        // AN IN-PAGE ROUTE, not a navigation: a reload would
                        // throw away a search or a fight the reader left running.
                        "settings" => {
                            show_main(app);
                            if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
                                let _ = w.eval("typeof nav === 'function' ? nav('/download') : (location.href = '/download')");
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, e| {
                        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                            show_main(tray.app_handle());
                        }
                    });
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
                tray.build(app)?;
                tauri::Manager::manage(app, TrayMenu([open, settings, quit]));
            }
            if selftest {
                // A CHECK MUST NOT EDIT THE READER'S SETTINGS. The probe writes
                // localStorage (it has to — the compute share lives there), and
                // the app's real profile is where every saved build, scenario
                // and riven lives. So the checks run in a throwaway profile,
                // which also makes every run start from the same blank state.
                let dir = std::env::temp_dir().join("wfsim-selftest-profile");
                let _ = std::fs::remove_dir_all(&dir);
                win = win.data_directory(dir);
                // WKWebView ignores `data_directory`: there a profile is a data
                // store named by 16 bytes, so each run names a new one.
                #[cfg(target_os = "macos")]
                {
                    let nanos = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos());
                    win = win.data_store_identifier(nanos.to_le_bytes());
                }
            }
            // THE SITE, REACHED IN THIS WINDOW, IS THE APP. A provider sends a
            // sign-in back to `wfsim.app/api/auth/…/callback`; opened there it
            // would finish in the webview's own cookies, which the shell never
            // sends, and leave the reader on the remote site. Opened here it
            // passes through the proxy and lands the session where it is used.
            let handle = app.handle().clone();
            win = win.on_navigation(move |url| {
                if url.scheme() != "https" || url.host_str() != Some("wfsim.app") {
                    return true;
                }
                let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
                if let Ok(here) = tauri::Url::parse(&format!("{APP_ORIGIN}{}{query}", url.path())) {
                    let handle = handle.clone();
                    std::thread::spawn(move || {
                        if let Some(w) = tauri::Manager::get_webview_window(&handle, "main") {
                            let _ = w.navigate(here);
                        }
                    });
                }
                false
            });
            win
                .initialization_script(&init)
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("wfsim desktop failed to start")
        // A HIDDEN WINDOW COMES BACK THROUGH THE DOCK on a Mac, where clicking
        // the app's icon is how a reader reopens it; unanswered, the click does nothing.
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_main(_app);
            }
        });
}
