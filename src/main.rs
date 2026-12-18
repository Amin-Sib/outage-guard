#![windows_subsystem = "windows"]

use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::PathBuf, process::Command, sync::mpsc, thread};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use std::{ffi::c_void, os::windows::process::CommandExt, time::Instant, sync::atomic::{AtomicU64, Ordering::SeqCst}};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebView, WebViewBuilder};

const SITE: &str = "https://bargheman.com/profile/blackout";
const API: &str = "https://api.bargheman.com/api/ebills/PlannedBlackoutsReport";

// Picks up the login, bill ID and schedule from the site's own request, so nothing is asked twice.
const HOOK: &str = r#"(() => {
  const p = XMLHttpRequest.prototype, open = p.open, set = p.setRequestHeader, send = p.send;
  const wanted = url => String(url).includes('PlannedBlackoutsReport');
  const report = (auth, body, response) => {
    if (!auth) return;
    try { window.ipc.postMessage(JSON.stringify({ auth, bill_id: JSON.parse(body).bill_id, response })); } catch (e) {}
  };
  p.open = function (m, u) { this._u = u; this._a = null; return open.apply(this, arguments); };
  p.setRequestHeader = function (k, v) { if (k.toLowerCase() === 'authorization') this._a = v; return set.apply(this, arguments); };
  p.send = function (b) {
    if (wanted(this._u)) this.addEventListener('load', () => {
      if (this.status === 200) report(this._a, b, typeof this.response === 'string' ? this.response : JSON.stringify(this.response));
    }, { once: true });
    return send.apply(this, arguments);
  };
  const f = window.fetch;
  window.fetch = function (u, o) {
    const result = f.apply(this, arguments);
    if (o && wanted(u)) result.then(r => r.ok && r.clone().text().then(t => report(new Headers(o.headers).get('authorization'), o.body, t)));
    return result;
  };
})();"#;
const FONT: &str = include_str!("../font.css");
const POPUP: &str = r##"<!doctype html><meta charset="utf-8"><style>__FONT__
:root{color-scheme:light;--bg:#eef0f5;--fg:#16161a;--dim:#6f7380;--b:#0000000d;--glass:#ffffff8c;--edge:#ffffffd9}
@media(prefers-color-scheme:dark){:root:not([data-theme=light]){--bg:#0c0c10;--fg:#f1f1f4;--dim:#8d909c;--b:#ffffff14;--glass:#ffffff12;--edge:#ffffff1f;color-scheme:dark}}
:root[data-theme=dark]{--bg:#0c0c10;--fg:#f1f1f4;--dim:#8d909c;--b:#ffffff14;--glass:#ffffff12;--edge:#ffffff1f;color-scheme:dark}
html,body{margin:0;height:100%;overflow:hidden}
body{box-sizing:border-box;background:var(--bg);color:var(--fg);font:14px "Segoe UI",sans-serif;text-align:center;user-select:none}
body::before{content:"";position:fixed;inset:-20%;z-index:-1;opacity:.45;filter:blur(40px);background:radial-gradient(45% 40% at 20% 15%,color-mix(in srgb,var(--a) 55%,transparent),transparent),radial-gradient(45% 40% at 85% 85%,color-mix(in srgb,var(--a) 30%,transparent),transparent)}
:root[dir=rtl] body{font-family:Vazirmatn}body,button{line-height:18px}
.card{height:100%;box-sizing:border-box;padding:16px;display:flex;flex-direction:column;justify-content:center;align-items:center}
#e{font-size:38px;line-height:44px;animation:wiggle 1.2s infinite}@keyframes wiggle{25%{transform:rotate(-10deg)}75%{transform:rotate(10deg)}}
h2{margin:4px 0 0;font-size:17px;font-weight:600}
#c{font-size:58px;line-height:66px;font-weight:300;letter-spacing:-1px;color:var(--a);direction:ltr}:root:not([dir=rtl]) #c{font-style:italic}
p{color:var(--dim);margin:2px 0 14px;line-height:22px;font-size:13px}
button{font:inherit;border:0;border-radius:99px;padding:9px 18px;margin:0 4px;background:var(--b);color:inherit;cursor:pointer;transition:transform .15s,box-shadow .25s}button:hover{box-shadow:0 0 0 3px color-mix(in srgb,var(--a) 28%,transparent)}button:active{transform:scale(.95)}
.go{background:var(--a);color:var(--on);font-weight:600}</style>
<div class="card"><div id="e">💡</div><h2 id="t"></h2><div id="c"></div><p id="n"></p>
<div><button id="k" onclick="send('popup_skip')"></button><button id="o" class="go" onclick="send('popup_ok')"></button></div></div>
<script>const d=__DATA__,fa=d.lang==='fa',$=id=>document.getElementById(id),send=cmd=>window.ipc.postMessage(JSON.stringify({cmd,start:d.start}));
if(fa)document.documentElement.dir='rtl';
const time=new Date(d.start*1000).toLocaleTimeString(fa?'fa-IR':'en-GB',{hour:'2-digit',minute:'2-digit'}),acts=d.last&&d.action!=='alarm',off=d.action==='shutdown';
$('t').textContent=fa?(d.last?'بدو، کارات رو ذخیره کن!':'برق داره می‌ره!'):(d.last?'Last call, save your work!':'Lights out soon!');
let note=fa?'برق ساعت '+time+' می‌ره. ':'Outage at '+time+'. ';
if(d.action==='alarm')note+=fa?'سیستمت روشن می‌مونه.':'Your PC will stay on.';
else if(acts)note+=fa?(off?'تا خاموش شدن سیستمت این‌قدر مونده.':'تا هایبرنیت شدن سیستمت این‌قدر مونده.'):'Time left until your PC '+(off?'shuts down.':'hibernates.');
else note+=fa?(off?'قبلش سیستمت رو خاموش می‌کنم.':'قبلش سیستمت رو هایبرنیت می‌کنم.'):'Your PC will '+(off?'shut down':'hibernate')+' before then.';
if(d.preview)note+=fa?' (پیش‌نمایش)':' (Preview)';
$('n').textContent=note;$('k').textContent=fa?'این دفعه بی‌خیال':'Skip this time';$('o').textContent=fa?'باشه، فهمیدم':'Got it';
function tick(){const s=Math.max(0,Math.ceil(d.target-Date.now()/1000)),m=Math.floor(s/60),p=n=>String(n).padStart(2,'0');
const t=(m>=60?Math.floor(m/60)+':'+p(m%60):m)+':'+p(s%60);$('c').textContent=fa?t.replace(/\d/g,x=>'۰۱۲۳۴۵۶۷۸۹'[x]):t}
tick();setInterval(tick,500)</script>"##;

const WAIT: &str = "The website could not reach the power company. Retrying soon.";
const BUSY: &str = "The website is busy (429). Retrying later.";

#[derive(Serialize, Deserialize, Clone)]
struct Login { #[serde(default)] captured: i64, auth: String, bill_id: Value, #[serde(default, skip_serializing)] response: Option<String> }

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings { warn_minutes: i64, action_minutes: i64, action: String, alarm: bool, sound: String, theme: String, accent: String, final_sound: String, guided: bool, lang: String }
impl Default for Settings {
    fn default() -> Self { Self { warn_minutes: 15, action_minutes: 5, action: "hibernate".into(), alarm: true, sound: String::new(), theme: "system".into(), accent: "#ffb300".into(), final_sound: String::new(), guided: false, lang: "en".into() } }
}

#[derive(Serialize, Deserialize, Default)]
struct Cache { updated: i64, starts: Vec<i64> }

enum Msg { Login(Login), Refresh, Wake, Logout, Skip(i64), Unskip(i64) }
enum UserEvent { Menu(MenuEvent), Tray(TrayIconEvent), State(Value), Ui(String) }

#[repr(C)] struct Blob { len: u32, data: *mut u8 }
#[repr(C)] #[derive(Default)] struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(name: *const u16, module: *const c_void, flags: u32) -> i32;
    #[cfg(has_chime)]
    fn mciSendStringW(command: *const u16, reply: *mut u16, length: u32, callback: *mut c_void) -> u32;
}
#[link(name = "user32")]
extern "system" { fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, flags: u32) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetAncestor(window: *mut c_void, flags: u32) -> *mut c_void;
    fn SetForegroundWindow(window: *mut c_void) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
    fn LocalFree(p: *mut c_void) -> *mut c_void;
}
#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(i: *const Blob, d: *const u16, e: *const Blob, r: *const c_void, p: *const c_void, f: u32, o: *mut Blob) -> i32;
    fn CryptUnprotectData(i: *const Blob, d: *mut *mut u16, e: *const Blob, r: *const c_void, p: *const c_void, f: u32, o: *mut Blob) -> i32;
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

// Windows encryption tied to the current user account.
fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = Blob { len: data.len() as u32, data: data.as_ptr() as *mut u8 };
    let mut out = Blob { len: 0, data: std::ptr::null_mut() };
    let n = std::ptr::null();
    unsafe {
        let ok = if protect { CryptProtectData(&input, std::ptr::null(), std::ptr::null(), n, n, 1, &mut out) }
                 else { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), n, n, 1, &mut out) };
        if ok == 0 { return None; }
        let result = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
        LocalFree(out.data as *mut c_void);
        Some(result)
    }
}
fn save_login(l: &Login) {
    if let Some(d) = serde_json::to_vec(l).ok().and_then(|j| crypt(&j, true)) { let _ = fs::write(path("login.dat"), d); }
}
fn load_login() -> Option<Login> {
    if let Some(old) = load::<Login>("login.json") { save_login(&old); let _ = fs::remove_file(path("login.json")); }
    serde_json::from_slice(&crypt(&fs::read(path("login.dat")).ok()?, false)?).ok()
}
fn run(program: &str, args: &[&str]) -> bool {
    Command::new(program).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}
static RING: AtomicU64 = AtomicU64::new(0);
fn sound(on: bool) { if !on { unsafe { PlaySoundW(std::ptr::null(), std::ptr::null(), 0) }; } }
// Connection chime. With chime.mp3 next to Cargo.toml it is built into the exe and used (see README);
// without it, a short tone made for this project (chime.wav) is used instead.
#[cfg(has_chime)]
fn chime() {
    let file = path("chime.mp3");
    let _ = fs::write(&file, include_bytes!("../chime.mp3"));
    let open = format!("open \"{}\" type mpegvideo alias chime", file.display());
    for command in ["close chime", open.as_str(), "play chime"] {
        unsafe { mciSendStringW(wide(command).as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut()) };
    }
}
#[cfg(not(has_chime))]
static CHIME: &[u8] = include_bytes!("../chime.wav");
#[cfg(not(has_chime))]
fn chime() {
    // 0x4 = play from memory, 0x1 = in the background
    unsafe { PlaySoundW(CHIME.as_ptr() as *const u16, std::ptr::null(), 0x4 | 0x1) };
}
// `last` selects the final alarm, which has its own sound.
fn ring(seconds: u64, last: bool) {
    let s = settings();
    let (custom, fallback) = if last { (s.final_sound, r"C:\Windows\Media\Alarm05.wav") } else { (s.sound, r"C:\Windows\Media\Alarm01.wav") };
    let file = wide(if std::path::Path::new(&custom).is_file() { &custom } else { fallback });
    unsafe { PlaySoundW(file.as_ptr(), std::ptr::null(), 0x0002_0000 | 0x1 | 0x8) };
    let id = RING.fetch_add(1, SeqCst) + 1;
    thread::spawn(move || { thread::sleep(std::time::Duration::from_secs(seconds)); if RING.load(SeqCst) == id { sound(false); } });
}

const UI: &str = r##"<!doctype html><meta charset="utf-8"><style>__FONT__
@property --a{syntax:"<color>";inherits:true;initial-value:#ffb300}@property --on{syntax:"<color>";inherits:true;initial-value:#16161a}
@property --bg{syntax:"<color>";inherits:true;initial-value:#eef0f5}@property --fg{syntax:"<color>";inherits:true;initial-value:#16161a}
@property --dim{syntax:"<color>";inherits:true;initial-value:#6f7380}@property --b{syntax:"<color>";inherits:true;initial-value:#0000000d}
@property --glass{syntax:"<color>";inherits:true;initial-value:#ffffff8c}@property --edge{syntax:"<color>";inherits:true;initial-value:#ffffffd9}
:root{transition:--a .5s,--on .5s,--bg .4s,--fg .4s,--dim .4s,--b .4s,--glass .4s,--edge .4s;color-scheme:light;--bg:#eef0f5;--fg:#16161a;--dim:#6f7380;--b:#0000000d;--card:#fff;--glass:#ffffff8c;--edge:#ffffffd9;--a:#ffb300;--on:#16161a}
@media(prefers-color-scheme:dark){:root:not([data-theme=light]){--bg:#0c0c10;--fg:#f1f1f4;--dim:#8d909c;--b:#ffffff14;--card:#1b1b21;--glass:#ffffff12;--edge:#ffffff1f;color-scheme:dark}}
:root[data-theme=dark]{--bg:#0c0c10;--fg:#f1f1f4;--dim:#8d909c;--b:#ffffff14;--card:#1b1b21;--glass:#ffffff12;--edge:#ffffff1f;color-scheme:dark}
html,body{height:100%}
body{margin:0;box-sizing:border-box;padding:14px;display:flex;flex-direction:column;gap:12px;background:var(--bg);color:var(--fg);font:13px "Segoe UI",sans-serif;user-select:none;overflow:hidden}
body::before{content:"";position:fixed;inset:-20%;z-index:-1;opacity:.45;filter:blur(40px);background:radial-gradient(45% 32% at 18% 10%,color-mix(in srgb,var(--a) 55%,transparent),transparent),radial-gradient(40% 30% at 90% 62%,color-mix(in srgb,var(--a) 30%,transparent),transparent)}
:root[dir=rtl] body{font-family:Vazirmatn}::-webkit-scrollbar{width:0}
body,button,input,select{line-height:18px}small{color:var(--dim);line-height:16px}
.glass{background:var(--glass);border:1px solid var(--edge);border-radius:28px;backdrop-filter:blur(24px) saturate(1.5)}
header,label,.row,.top{display:flex;align-items:center;justify-content:space-between;gap:8px}
header{padding:2px 4px}header b{flex:1;font-size:14px;font-weight:600}#led{width:9px;height:9px;border-radius:50%;background:#e5484d}#led.ok{background:#30a46c}
.hero{padding:22px 22px 18px}#in{display:inline-block;padding:4px 12px;border-radius:99px;background:color-mix(in srgb,var(--a) 30%,transparent);font-weight:600}
h1{font-size:54px;line-height:60px;font-weight:300;margin:12px 0 2px;letter-spacing:-1px}:root:not([dir=rtl]) h1{font-style:italic}#dl{font-size:15px;color:var(--fg)}#list{display:block;margin-top:14px}
.spacer{flex:1}.info{text-align:center}
button,input,select{font:inherit;color:inherit;background:var(--b);border:0;border-radius:99px;padding:6px 12px}
button{cursor:pointer;transition:transform .15s,background .2s,box-shadow .25s}button:hover{background:var(--edge);box-shadow:0 0 0 3px color-mix(in srgb,var(--a) 24%,transparent)}button:active{transform:scale(.95)}
.dock{display:flex;gap:6px;padding:6px;border-radius:99px}
.dock button{box-sizing:border-box;display:flex;align-items:center;justify-content:center;flex:0 0 46px;height:46px;padding:0;overflow:hidden;background:transparent;transition:flex-grow .45s cubic-bezier(.3,.8,.3,1),background-color .35s,color .35s,box-shadow .25s}
.dock span{display:inline-block;max-width:0;margin:0;opacity:0;overflow:hidden;white-space:nowrap;transition:max-width .45s cubic-bezier(.3,.8,.3,1),margin .45s,opacity .3s}
.dock .on{flex-grow:1;background:var(--a);color:var(--on);font-weight:600}.dock .on span{max-width:140px;margin-inline-start:8px;opacity:1}
.tools{display:flex;justify-content:space-around;padding:6px;border-radius:99px}.tools button{width:42px;height:42px;padding:0;display:grid;place-items:center;background:transparent}
svg{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
#sheet{position:fixed;inset:10px;z-index:5;padding:16px 18px;overflow-y:auto;background:color-mix(in srgb,var(--bg) 82%,transparent);animation:up .25s}#sheet[hidden]{display:none}
.top{margin-bottom:6px}.top b{font-size:15px}label,.row{margin:9px 0}hr{border:0;border-top:1px solid var(--edge);margin:12px 0}
input[type=number]{width:52px;text-align:center}
input[type=checkbox]{appearance:none;width:38px;height:22px;padding:0;position:relative;cursor:pointer;transition:background .2s}
input[type=checkbox]::after{content:"";position:absolute;top:3px;inset-inline-start:3px;width:16px;height:16px;border-radius:50%;background:#fff;box-shadow:0 1px 3px #0005;transition:inset-inline-start .2s}
input[type=checkbox]:checked{background:var(--a)}input[type=checkbox]:checked::after{inset-inline-start:19px}
.dot{width:20px;height:20px;padding:0;border-radius:50%;margin-inline-start:7px;outline:2px solid transparent;outline-offset:2px;transition:transform .2s,outline-color .25s}.dot:hover{transform:scale(1.15)}.dot.on{outline-color:var(--fg)}.danger{color:#e5484d}.gap{display:flex;gap:8px;margin-top:14px}
.dd{position:relative}.ddb{display:flex;align-items:center;justify-content:space-between;gap:8px;width:128px}.ddb svg{width:14px;height:14px}
.ddl{position:absolute;top:calc(100% + 6px);inset-inline-end:0;min-width:100%;z-index:20;padding:5px;border-radius:18px;background:color-mix(in srgb,var(--bg) 94%,transparent);border:1px solid var(--edge);backdrop-filter:blur(24px);box-shadow:0 12px 30px #0004;transform-origin:top;animation:drop .2s cubic-bezier(.3,.8,.3,1)}
.ddl[hidden]{display:none}.ddl button{display:block;width:100%;margin:0;text-align:start;background:transparent;border-radius:12px;white-space:nowrap}.ddl .on{background:color-mix(in srgb,var(--a) 28%,transparent)}
.minis{display:flex;gap:10px}.minis:empty{display:none}.mini{flex:1;min-width:0;padding:10px 14px;border-radius:20px}.mini small{display:block}.mini b{font-size:17px;font-weight:600}
.pend{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:8px 8px 8px 20px;border-radius:99px}.pend[hidden]{display:none}:root[dir=rtl] .pend{padding:8px 20px 8px 8px}.pend button{background:var(--a);color:var(--on)}.pend.skipped button{background:var(--b);color:inherit}
.tools .need{background:var(--a);color:var(--on)}
@keyframes drop{from{opacity:0;transform:translateY(-8px) scale(.97)}}@keyframes up{from{opacity:0;transform:translateY(14px)}}</style>
<header><svg viewBox="0 0 64 64" style="width:26px;height:26px;stroke:none"><rect x="2" y="2" width="60" height="60" rx="15" style="fill:var(--a)"/><path d="M36 8 16 36h14l-4 20 22-30H34z" fill="#171717"/></svg><b>Outage Guard</b><i id="led"></i><button onclick="send('hide')">✕</button></header>
<main class="hero glass"><small id="in">Next outage</small><h1 id="next">…</h1><div id="dl"></div></main>
<div class="minis" id="minis"></div>
<div class="pend glass" id="pend" hidden><span id="pt"></span><button id="pb"></button></div>
<div class="spacer"></div><small id="info" class="info"></small>
<nav class="dock glass" id="seg"><button data-v="hibernate"><svg viewBox="0 0 24 24"><path d="M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"/></svg><span>Hibernate</span></button><button data-v="shutdown"><svg viewBox="0 0 24 24"><path d="M12 3v8M7 6.5a7 7 0 1 0 10 0"/></svg><span>Shut down</span></button><button data-v="alarm"><svg viewBox="0 0 24 24"><path d="M6 16v-5a6 6 0 1 1 12 0v5l1.5 2h-15zM10 21h4"/></svg><span>Alarm only</span></button></nav>
<nav class="tools glass"><button data-t="Refresh" onclick="send('refresh')"><svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5"/></svg></button><button id="bLogin" data-t="Log in" onclick="send('login')"><svg viewBox="0 0 24 24"><path d="M10 4h8v16h-8M4 12h10m-3-3 3 3-3 3"/></svg></button><button data-t="Guide" onclick="guide(0)"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.4-1 .9-1 1.7M12 17h.01"/></svg></button><button id="bSet" data-t="Settings" onclick="sheet(true)"><svg viewBox="0 0 24 24"><path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/></svg></button></nav>
<section id="sheet" class="glass" hidden><div class="top"><b>Settings</b><button onclick="sheet(false)">✕</button></div>
<label>Warn, minutes before<input id="w" type="number" min="1"></label>
<label>Act, minutes before<input id="a" type="number" min="1"></label>
<select id="x" hidden><option value="hibernate"></option><option value="shutdown"></option><option value="alarm"></option></select>
<label>Sounds<input id="s" type="checkbox"></label>
<div class="row"><span>Warning sound<br><small id="snd"></small></span><span><button onclick="send('pick',{last:false})">Choose</button> <button onclick="send('default',{last:false})">Default</button> <button id="p1" onclick="test(this,false)">▶</button></span></div>
<div class="row"><span>Final sound<br><small id="snd2"></small></span><span><button onclick="send('pick',{last:true})">Choose</button> <button onclick="send('default',{last:true})">Default</button> <button id="p2" onclick="test(this,true)">▶</button></span></div>
<label>Start with Windows<input id="auto" type="checkbox"></label><hr>
<div class="row">Theme<div class="dd" data-for="t"></div><select hidden id="t"><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></div>
<div class="row">Language<div class="dd" data-for="l"></div><select hidden id="l"><option value="en">English</option><option value="fa">فارسی</option></select></div>
<div class="row">Accent<span id="dots"></span></div>
<div class="gap"><button onclick="send('logout')">Forget login</button><button class="danger" onclick="send('quit')">Quit</button></div></section>
<div id="g" hidden><div id="spot"></div>
<svg id="arr" width="100%" height="100%"><defs><marker id="ah" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path id="ahp" d="M1 1 9 5 1 9" style="opacity:0;transition:opacity .2s;fill:none;stroke:var(--a);stroke-width:2;stroke-linecap:round;stroke-linejoin:round"/></marker></defs><path id="ap" marker-end="url(#ah)" style="fill:none;stroke:var(--a);stroke-width:2.5;stroke-linecap:round"/></svg>
<div class="pop glass" id="pop"><div id="ge"></div><h2 id="gt"></h2><p id="gp"></p><div id="gd"></div>
<div class="nav"><button onclick="guide(pages.length)">Skip</button><button onclick="guide(Math.max(0,step-1))">Back</button><button class="go" onclick="guide(step+1)">Next</button></div></div></div>
<style>#g{position:fixed;inset:0;z-index:9}#g[hidden]{display:none}
#spot{position:fixed;left:50%;top:50%;width:0;height:0;box-shadow:0 0 0 100vmax #05050a99;transition:all .4s cubic-bezier(.3,.8,.3,1);pointer-events:none}
#arr{position:fixed;inset:0;width:100%;height:100%;pointer-events:none}
.pop{position:absolute;box-sizing:border-box;width:260px;padding:18px;text-align:center;background:color-mix(in srgb,var(--card) 90%,transparent);transition:left .4s cubic-bezier(.3,.8,.3,1),top .4s cubic-bezier(.3,.8,.3,1);animation:pop .25s}
#ge{width:60px;height:60px;margin:0 auto 6px;border-radius:50%;display:grid;place-items:center;font-size:30px;line-height:1;background:color-mix(in srgb,var(--a) 24%,transparent);animation:hop 1.4s infinite}
.pop h2{font-size:18px;margin:4px 0}.pop p{margin:4px 0 8px;line-height:22px}#gd{color:var(--a);letter-spacing:4px;margin-bottom:10px}
.go{background:var(--a)!important;color:var(--on)}.nav button{margin:0 4px;padding:7px 14px}
@keyframes pop{from{transform:scale(.9);opacity:0}}@keyframes hop{50%{transform:translateY(-5px)}}</style>
<script>
const $=id=>document.getElementById(id);let sound='',accent='#ffb300',final_sound='',guided=false,shown=false,step=0;
const pages=[['👋','Hi there!','I watch for planned power outages and warn you before the lights go out.',''],
['🔑','1. Log in','Tap this button and sign in with your phone number and the code you receive.','#bLogin'],
['⚡','2. Open the plan','On the website, select the <b>power shortage plan</b>.',''],
['🧾','3. Pick your bill','Add your bill ID and select it. Already there? Just select it.',''],
['✅','4. All done','You hear a chime and this dot turns <b>green</b>. Using a VPN? Let bargheman.com bypass it.','#led'],
['🌙','Your move','Choose what happens before the lights go out: hibernate, shut down, or just an alarm.','#seg'],
['🎛','Make it yours','Sounds, timings, language and colors live here.','#bSet']];
const pagesFa=[['👋','سلام!','حواسم به برنامهٔ خاموشی هست و قبل از رفتن برق خبرت می‌کنم.',''],
['🔑','۱. ورود','این دکمه رو بزن و با شماره موبایلت و کدی که برات میاد وارد شو.','#bLogin'],
['⚡','۲. برنامهٔ خاموشی','توی سایت، برو سراغ <b>برنامهٔ خاموشی</b>.',''],
['🧾','۳. انتخاب قبض','شناسهٔ قبضت رو اضافه و انتخاب کن. از قبل اونجاست؟ فقط انتخابش کن.',''],
['✅','۴. تمام شد','یه صدای کوچیک می‌شنوی و این نقطه <b>سبز</b> می‌شه. فیلترشکن داری؟ bargheman.com رو ازش رد نکن.','#led'],
['🌙','انتخاب با تو','قبل از رفتن برق چی بشه؟ هایبرنیت، خاموشی یا فقط زنگ.','#seg'],
['🎛','شخصی‌سازی','صداها، زمان‌بندی، زبان و رنگ‌ها اینجاست.','#bSet']];
let timer;
function test(b,last){const stop=b.textContent==='■';clearTimeout(timer);$('p1').textContent=$('p2').textContent='▶';
if(stop){send('stop');return}send('test',{last});b.textContent='■';timer=setTimeout(()=>b.textContent='▶',15000)}
let fa=false;
const FA={'Guide':'راهنما','Settings':'تنظیمات','Next outage':'قطعی بعدی','Warn, minutes before':'هشدار (دقیقه قبل)','Act, minutes before':'اقدام (دقیقه قبل)','Hibernate':'هایبرنیت','Shut down':'خاموش کردن','Alarm only':'فقط هشدار','Sounds':'صداها','Warning sound':'صدای هشدار','Final sound':'صدای پایانی','Choose':'انتخاب','Default':'پیش‌فرض','Start with Windows':'اجرا همراه ویندوز','Theme':'زمینه','System':'سیستم','Light':'روشن','Dark':'تیره','Language':'زبان','Accent':'رنگ','Refresh':'به‌روزرسانی','Log in':'ورود','Forget login':'فراموشی ورود','Quit':'خروج','Skip':'رد کردن','Back':'قبلی','Next':'بعدی','Connected':'متصل','Not logged in':'هنوز وارد نشدی','Not connected':'قطع','None listed':'قطعی ثبت نشده'};
const tr=k=>fa&&FA[k]||k;
function localize(){document.documentElement.dir=fa?'rtl':'ltr';const w=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);let n;
while(n=w.nextNode()){n.en??=n.nodeValue;const k=n.en.trim();if(FA[k])n.nodeValue=fa?n.en.replace(k,FA[k]):n.en}}
function guide(i){const p=(fa?pagesFa:pages)[i];$('g').hidden=!p;if(!p){guided=true;save();return}step=i;
$('ge').textContent=p[0];$('gt').textContent=p[1];$('gp').innerHTML=p[2];$('gd').textContent=pages.map((_,n)=>n===i?'●':'○').join('');
place(p[3])}
// Moves the card next to the element it explains and draws a curved arrow to it.
function place(sel){const pop=$('pop'),W=innerWidth,H=innerHeight,cw=260,t=sel&&document.querySelector(sel),spot=$('spot'),path=$('ap'),ph=pop.offsetHeight;
const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
if(!t){Object.assign(spot.style,{left:'50%',top:'50%',width:'0',height:'0'});path.style.display='none';clearTimeout(window.at);
pop.style.left=(W-cw)/2+'px';pop.style.top=(H-ph)/2+'px';return}
const r=t.getBoundingClientRect(),cx=r.left+r.width/2,below=r.top<H/2;
Object.assign(spot.style,{left:r.left-7+'px',top:r.top-7+'px',width:r.width+14+'px',height:r.height+14+'px',borderRadius:'999px'});
const left=clamp(cx-cw/2,14,W-cw-14),top=clamp(below?r.bottom+60:r.top-60-ph,12,H-ph-12);
pop.style.left=left+'px';pop.style.top=top+'px';
const x0=clamp(cx,left+40,left+cw-40),y0=below?top:top+ph,x1=cx,y1=below?r.bottom+12:r.top-12,bend=(x1>=x0?1:-1)*14;
path.setAttribute('d',`M${x0} ${y0} Q${(x0+x1)/2+bend} ${(y0+y1)/2} ${x1} ${y1}`);
clearTimeout(window.at);$('ahp').style.opacity=0;const len=path.getTotalLength();path.style.display='';path.style.transition='none';path.style.strokeDasharray=len;path.style.strokeDashoffset=len;
requestAnimationFrame(()=>requestAnimationFrame(()=>{path.style.transition='stroke-dashoffset .5s .25s ease';path.style.strokeDashoffset=0;window.at=setTimeout(()=>$('ahp').style.opacity=1,720)}))}
const send=(cmd,extra)=>window.ipc.postMessage(JSON.stringify({cmd,...extra}));
function save(){const a=Math.max(1,parseInt($('a').value)||5),w=Math.max(1,parseInt($('w').value)||15);
send('save',{settings:{warn_minutes:w,action_minutes:a,action:$('x').value,alarm:$('s').checked,sound,theme:$('t').value,accent,final_sound,guided,lang:$('l').value}})}
for(const id of ['w','a','x','s','t','l'])$(id).onchange=save;
for(const b of $('seg').children)b.onclick=()=>{for(const x of $('seg').children)x.classList.toggle('on',x===b);$('x').value=b.dataset.v;save()};
$('t').addEventListener('change',()=>document.documentElement.dataset.theme=$('t').value);
for(const c of ['#c6f432','#ffb020','#3b6ff5','#8b5cf6','#f43f6e','#34d399']){const b=document.createElement('button');
b.className='dot';b.style.background=b.dataset.c=c;b.onclick=e=>{e.preventDefault();paint(c);for(const x of $('dots').children)x.classList.toggle('on',x.dataset.c===c);save()};$('dots').append(b)}
$('auto').onchange=()=>send('auto',{on:$('auto').checked});
addEventListener('keydown',e=>e.key==='Escape'&&($('sheet').hidden?send('hide'):sheet(false)));
const onColor=h=>{const n=parseInt(h.slice(1),16),c=[n>>16,(n>>8)&255,n&255].map(v=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4});return .2126*c[0]+.7152*c[1]+.0722*c[2]>.35?'#16161a':'#fff'};
function paint(c){accent=c;const st=document.documentElement.style;st.setProperty('--a',c);st.setProperty('--on',onColor(c))}
for(const dd of document.querySelectorAll('.dd')){const sel=$(dd.dataset.for);
dd.innerHTML='<button class="ddb"><span></span><svg viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg></button><div class="ddl" hidden></div>';
const list=dd.lastChild;for(const o of sel.options){const b=document.createElement('button');b.onclick=()=>{sel.value=o.value;list.hidden=true;sel.dispatchEvent(new Event('change'));sync()};list.append(b)}
dd.firstChild.onclick=e=>{e.stopPropagation();for(const l of document.querySelectorAll('.ddl'))if(l!==list)l.hidden=true;list.hidden=!list.hidden}}
addEventListener('click',()=>document.querySelectorAll('.ddl').forEach(l=>l.hidden=true));
function sync(){for(const dd of document.querySelectorAll('.dd')){const sel=$(dd.dataset.for);dd.firstChild.firstChild.textContent=sel.selectedOptions[0]?sel.selectedOptions[0].textContent:'';
[...dd.lastChild.children].forEach((b,i)=>{b.textContent=sel.options[i].textContent;b.classList.toggle('on',sel.options[i].value===sel.value)})}}
const sheet=on=>$('sheet').hidden=!on;
function update(d,auto){const s=d.settings,m=d.next_in;fa=s.lang==='fa';sound=s.sound;final_sound=s.final_sound;guided=s.guided;accent=s.accent;const root=document.documentElement;
root.dataset.theme=s.theme;for(const b of $('seg').children)b.classList.toggle('on',b.dataset.v===s.action);paint(accent);$('t').value=s.theme;
for(const b of $('dots').children)b.classList.toggle('on',b.dataset.c===accent);
for(const [id,v] of [['w',s.warn_minutes],['a',s.action_minutes],['x',s.action]])if(document.activeElement!==$(id))$(id).value=v;
$('s').checked=s.alarm;$('auto').checked=auto;for(const [id,f] of [['snd',sound],['snd2',final_sound]])$(id).textContent=f.split('\\').pop()||tr('Default');
fa=s.lang==='fa';$('l').value=s.lang;$('l').closest('.row').style.display=d.single?'none':'';localize();
const date=t=>new Date(t*1000).toLocaleString(fa?'fa-IR':'en-GB',{weekday:'short',day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'});
const num=n=>n.toLocaleString(fa?'fa-IR':'en-GB'),h=Math.floor(m/60);
const loc=fa?'fa-IR':'en-GB';
$('next').textContent=d.starts.length?new Date(d.starts[0]*1000).toLocaleTimeString(loc,{hour:'2-digit',minute:'2-digit'}):'–';
$('dl').textContent=d.starts.length?new Date(d.starts[0]*1000).toLocaleDateString(loc,{weekday:'long',day:'numeric',month:'long'}):tr('None listed');
for(const b of document.querySelectorAll('[data-t]'))b.title=tr(b.dataset.t);
$('in').textContent=m==null?tr('Next outage'):fa?'قطعی بعدی تا '+(h?num(h)+' ساعت و ':'')+num(m%60)+' دقیقهٔ دیگه':'Next outage in '+(h?h+'h ':'')+m%60+'m';
if(!guided&&!shown){shown=true;guide(0)}
$('led').className=d.ok?'ok':'';$('led').title=tr(d.ok?'Connected':'Not connected');
$('minis').replaceChildren(...d.starts.slice(1,3).map(t=>{const m=document.createElement('div'),a=document.createElement('small'),b=document.createElement('b');m.className='mini glass';
a.textContent=new Date(t*1000).toLocaleDateString(loc,{weekday:'short',day:'numeric',month:'short'});b.textContent=new Date(t*1000).toLocaleTimeString(loc,{hour:'2-digit',minute:'2-digit'});m.append(a,b);return m}));
const pd=d.pending;$('pend').hidden=!pd;
if(pd){const at=new Date(pd.at*1000).toLocaleTimeString(loc,{hour:'2-digit',minute:'2-digit'}),
verb=({hibernate:fa?'هایبرنیت':'Hibernating',shutdown:fa?'خاموش شدن':'Shutting down',alarm:fa?'هشدار':'Alarm'})[pd.action];
$('pt').textContent=pd.skipped?(fa?'لغو شد':'Cancelled'):fa?verb+' ساعت '+at:verb+' at '+at;$('pb').textContent=pd.skipped?(fa?'برگردون':'Undo'):(fa?'لغو':'Cancel');
$('pend').classList.toggle('skipped',pd.skipped);$('pb').onclick=()=>send(pd.skipped?'resume':'cancel',{start:pd.start})}
$('bLogin').classList.toggle('need',d.message==='Not logged in'||d.message.startsWith('Login expired'));sync();$('info').textContent=tr(d.message)+' · '+(fa?'آخرین به‌روزرسانی: ':'Updated ')+(d.updated_at?date(d.updated_at):fa?'هرگز':'never')}
send('ready')
</script>"##;

// The installer's language choice (lang.txt beside the exe) wins over the saved setting.
fn only_lang() -> Option<String> {
    let text = fs::read_to_string(std::env::current_exe().ok()?.with_file_name("lang.txt")).ok()?;
    Some(text.trim().to_string()).filter(|l| l == "en" || l == "fa")
}
fn settings() -> Settings {
    let mut s: Settings = load("settings.json").unwrap_or_default();
    if let Some(lang) = only_lang() { s.lang = lang; }
    s
}

// Plain-text diagnostics (never the login itself), kept small.
fn log(line: &str) {
    let file = path("log.txt");
    if fs::metadata(&file).is_ok_and(|m| m.len() > 200_000) { let _ = fs::rename(&file, path("log.old.txt")); }
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{}  {line}", Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}
fn why(e: &reqwest::Error) -> String {
    let mut text = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(x) = source { text += &format!(": {x}"); source = x.source(); }
    text
}

fn path(name: &str) -> PathBuf {
    let dir = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("OutageGuard");
    let _ = fs::create_dir_all(&dir);
    dir.join(name)
}
fn load<T: for<'a> Deserialize<'a>>(name: &str) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(path(name)).ok()?).ok()
}
fn save<T: Serialize>(name: &str, v: &T) {
    let _ = fs::write(path(name), serde_json::to_string_pretty(v).unwrap_or_default());
}

// Persian calendar, anchored at 1405/01/01 = 2026-03-21 (valid from then onward).
fn year_len(y: i64) -> i64 { if [1, 5, 9, 13, 17, 22, 26, 30].contains(&(y % 33)) { 366 } else { 365 } }
fn anchor() -> NaiveDate { NaiveDate::from_ymd_opt(2026, 3, 21).unwrap() }
fn to_persian(date: NaiveDate) -> String {
    let (mut y, mut d) = (1405, (date - anchor()).num_days());
    while d >= year_len(y) { d -= year_len(y); y += 1; }
    let (m, day) = if d < 186 { (d / 31 + 1, d % 31 + 1) } else { ((d - 186) / 30 + 7, (d - 186) % 30 + 1) };
    format!("{y}/{m:02}/{day:02}")
}
fn from_persian(s: &str) -> Option<NaiveDate> {
    let p: Vec<i64> = s.split('/').filter_map(|x| x.parse().ok()).collect();
    let [y, m, d] = p[..] else { return None };
    let before: i64 = (1405..y).map(year_len).sum();
    let in_year = if m <= 7 { (m - 1) * 31 } else { 186 + (m - 7) * 30 };
    Some(anchor() + Duration::days(before + in_year + d - 1))
}
fn tehran() -> FixedOffset { FixedOffset::east_opt(12_600).unwrap() }

fn fetch(login: &Login) -> Result<Vec<i64>, String> {
    let today = Utc::now().with_timezone(&tehran()).date_naive();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build().map_err(|e| why(&e))?;
    let res = client.post(API)
        .header("authorization", &login.auth)
        .header("origin", "https://bargheman.com")
        .header("referer", "https://bargheman.com/")
        .json(&json!({ "bill_id": login.bill_id, "from_date": to_persian(today),
                       "to_date": to_persian(today + Duration::days(5)) }))
        .send().map_err(|e| why(&e))?;
    if res.status().as_u16() == 429 { return Err(BUSY.into()); }
    if matches!(res.status().as_u16(), 401 | 403) { return Err("Login expired. Press the log-in button.".into()); }
    let status = res.status();
    if !status.is_success() {
        // The site's own explanation, which helps tell an expired login from a rejected request.
        let text = res.text().unwrap_or_default();
        log(&format!("server said: {}", text.chars().take(300).collect::<String>()));
        // "Try again in a few minutes": the site's own request to the power company failed.
        if text.contains("دقایقی دیگر") { return Err(WAIT.into()); }
        return Err(format!("HTTP status {status}"));
    }
    let body: Value = res.json().map_err(|e| why(&e))?;
    if body["status"] != 200 { log(&format!("site answered status {} ({})", body["status"], body["message"])); }
    parse(&body)
}

fn parse(body: &Value) -> Result<Vec<i64>, String> {
    if body["status"] != 200 { return Err(format!("The site returned status {}", body["status"])); }
    let mut starts = Vec::new();
    for item in body["data"].as_array().into_iter().flatten() {
        let date = item["outage_date"].as_str().and_then(|d| from_persian(d.trim()));
        // Accept times with or without seconds, from either start field.
        let time = ["outage_time", "outage_start_time"].iter()
            .filter_map(|k| item[*k].as_str())
            .find_map(|t| NaiveTime::parse_from_str(t.trim(), "%H:%M:%S")
                .or_else(|_| NaiveTime::parse_from_str(t.trim(), "%H:%M")).ok());
        let (Some(date), Some(time)) = (date, time) else {
            return Err(format!("Unexpected format: date {}, time {}, start {}",
                item["outage_date"], item["outage_time"], item["outage_start_time"]));
        };
        if let Some(t) = tehran().from_local_datetime(&date.and_time(time)).single() { starts.push(t.timestamp()); }
    }
    starts.sort();
    Ok(starts)
}

fn alert(text: String) {
    thread::spawn(move || { rfd::MessageDialog::new().set_title("Outage Guard").set_description(text).show(); sound(false); });
}
fn local(t: i64) -> String {
    DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&Local).format("%a %d %b %H:%M").to_string()).unwrap_or_default()
}

fn worker(rx: mpsc::Receiver<Msg>, status: impl Fn(Value)) {
    let mut login: Option<Login> = load_login();
    let mut cache: Cache = load("cache.json").unwrap_or_default();
    let (mut next_fetch, mut warned, mut skipped, mut done) = (0, HashMap::new(), Vec::new(), Vec::new());
    let mut finals = HashMap::new();
    let mut last_timing = (0, 0);
    let (mut last_try, mut busy, mut fails) = (0, 0, 0u32);
    // Set by a login or bill selection on the website, never by startup or routine refreshes.
    let mut announce = false;
    let (mut stale_since, mut told) = (Utc::now().timestamp(), false);
    let mut error = String::new();
    loop {
        let now = Utc::now().timestamp();
        if now >= next_fetch {
            if login.is_some() { last_try = now; }
            let age = login.as_ref().map(|l| if l.captured == 0 { "unknown".to_string() } else { format!("{} min", (now - l.captured) / 60) });
            let result = login.as_ref().map(fetch);
            match &result {
                Some(Ok(v)) => log(&format!("update ok: {} upcoming outages (login age {})", v.len(), age.unwrap_or_default())),
                Some(Err(e)) => log(&format!("update failed: {e} (login age {})", age.unwrap_or_default())),
                None => {}
            }
            match result {
                Some(Ok(starts)) => {
                    cache = Cache { updated: now, starts };
                    save("cache.json", &cache);
                    error.clear();
                    busy = 0;
                    fails = 0;
                    (next_fetch, stale_since, told) = (now + 3 * 3600, now, false);
                }
                // Rate limited: wait longer each time, and stay green while the data is recent.
                Some(Err(e)) if e == BUSY => {
                    busy = (busy * 2).clamp(900, 7200);
                    next_fetch = now + busy;
                    if now - cache.updated > 6 * 3600 { error = e; }
                }
                // The website's own source is down: retry every few minutes and stay green while the data is fresh.
                Some(Err(e)) if e == WAIT => {
                    fails += 1;
                    next_fetch = now + (120i64 << (fails - 1).min(3)).min(900);
                    if now - cache.updated > 6 * 3600 { error = e; }
                }
                Some(Err(e)) => {
                    // Retry quickly at first (Windows often starts before the network is up), then back off.
                    fails += 1;
                    next_fetch = now + (20i64 << (fails - 1).min(5)).min(600);
                    error = e.clone();
                    if !told && (e.starts_with("Login") || now - stale_since.max(cache.updated) > 86_400) {
                        alert(format!("Schedule not updating: {e}"));
                        told = true;
                    }
                }
                None => next_fetch = now + 600,
            }
        }
        let s = settings();
        // New timings: forget what was already handled, so each outage is checked again.
        let timing = (s.warn_minutes, s.action_minutes);
        if timing != last_timing {
            warned.clear();
            finals.clear();
            done.clear();
            skipped.clear();
            last_timing = timing;
        }
        for &start in cache.starts.iter().filter(|&&t| t > now) {
            if now < start - s.warn_minutes.max(s.action_minutes + 1) * 60 || done.contains(&start) { continue; }
            let quiet = s.action == "alarm";
            let popup = |last: bool| {
                let target = if last && !quiet { (start - s.action_minutes * 60).max(now + 60) } else { start };
                status(json!({ "popup": { "last": last, "start": start, "target": target, "action": s.action } }));
            };
            let since = *warned.entry(start).or_insert_with(|| {
                if s.alarm { ring(30, false); }
                popup(false);
                now
            });
            // Final alarm one minute before the action, or at the set time in alarm-only mode.
            if now < start - (s.action_minutes + i64::from(!quiet)) * 60 || skipped.contains(&start) { continue; }
            let last = *finals.entry(start).or_insert_with(|| {
                if s.alarm { ring(if quiet { 60 } else { 20 }, true); }
                popup(true);
                now
            });
            if !quiet && now - last >= 60 && now - since >= 60 {
                done.push(start);
                status(json!({ "popup": "close" }));
                sound(false); // otherwise it resumes ringing after hibernation
                let args: &[&str] = if s.action == "shutdown" { &["/s", "/t", "0"] } else { &["/h"] };
                if !run("shutdown", args) { alert("The action failed. For hibernation, run as administrator: powercfg /hibernate on".into()); }
            }
        }
        let updated = if cache.updated == 0 { "never".into() } else { local(cache.updated) };
        let message = if login.is_none() { "Not logged in" } else if !error.is_empty() { error.as_str() } else { "Connected" };
        let outages: Vec<String> = cache.starts.iter().filter(|&&t| t > now).map(|&t| local(t)).collect();
        let ok = login.is_some() && error.is_empty() && cache.updated != 0;
        if ok && announce {
            if s.alarm { chime(); }
            announce = false;
        }
        // The outage whose warning has appeared and whose action has not run yet, if any.
        let lead = s.warn_minutes.max(s.action_minutes + 1) * 60;
        let pending = cache.starts.iter().find(|&&t| t > now && now >= t - lead && !done.contains(&t))
            .map(|&t| json!({ "start": t, "at": t - s.action_minutes * 60, "action": s.action, "skipped": skipped.contains(&t) }));
        status(json!({ "ok": ok, "pending": pending, "message": message, "updated": updated, "outages": outages, "starts": cache.starts.iter().filter(|&&t| t > now).collect::<Vec<_>>(), "updated_at": cache.updated, "single": only_lang().is_some(), "settings": s,
            "next_in": cache.starts.iter().find(|&&t| t > now).map(|&t| (t - now) / 60) }));
        match rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(Msg::Login(l)) => {
                let t = Utc::now().timestamp();
                let mut l = l;
                l.captured = t;
                save_login(&l);
                log("login captured from the website window");
                match l.response.as_deref().and_then(|x| serde_json::from_str::<Value>(x).ok()).map(|v| parse(&v)) {
                    Some(Ok(starts)) => {
                        cache = Cache { updated: t, starts };
                        save("cache.json", &cache);
                        error.clear();
                        (next_fetch, stale_since, busy, fails) = (t + 3 * 3600, t, 0, 0);
                    }
                    _ => next_fetch = last_try + 60,
                }
                (announce, told, login) = (true, false, Some(l));
            }
            // At most one request a minute, however often Refresh is pressed.
            Ok(Msg::Refresh) => next_fetch = last_try + 60,
            Ok(Msg::Skip(t)) => skipped.push(t),
            Ok(Msg::Unskip(t)) => skipped.retain(|&x| x != t),
            Ok(Msg::Logout) => {
                let _ = fs::remove_file(path("login.dat"));
                let _ = fs::remove_file(path("cache.json"));
                (login, cache) = (None, Cache::default());
                error.clear();
            }
            Ok(Msg::Wake) | Err(_) => {}
        }
    }
}

#[link(name = "dwmapi")]
extern "system" { fn DwmSetWindowAttribute(window: *mut c_void, attribute: u32, value: *const c_void, size: u32) -> i32; }

// Recolors the amber background of the logo, keeping the dark bolt.
fn logo(accent: &str, ok: bool) -> Icon {
    let color = u32::from_str_radix(accent.trim_start_matches('#'), 16).unwrap_or(0xffb300);
    let mut pixels = include_bytes!("../icon.rgba").to_vec();
    for p in pixels.chunks_mut(4) {
        let t = (p[0].saturating_sub(23) as f32 / 232.0).min(1.0);
        for (i, shift) in [16, 8, 0].iter().enumerate() {
            p[i] = (23.0 + (((color >> shift) & 255) as f32 - 23.0) * t) as u8;
        }
    }
    let dot = if ok { [48, 200, 100, 255] } else { [235, 60, 65, 255] };
    for (i, p) in pixels.chunks_mut(4).enumerate() {
        let (x, y) = ((i % 32) as i32 - 23, (i / 32) as i32 - 23);
        let d = x * x + y * y;
        if d <= 81 { p.copy_from_slice(if d <= 49 { &dot } else { &[255, 255, 255, 255] }); }
    }
    Icon::from_rgba(pixels, 32, 32).unwrap()
}

// Windows 11: rounded corners and no border line. Older versions ignore this.
fn round(window: &Window) {
    for (attribute, value) in [(33u32, 2u32), (34, 0xFFFF_FFFE)] {
        unsafe { DwmSetWindowAttribute(window.hwnd() as isize as *mut c_void, attribute, &value as *const u32 as *const c_void, 4) };
    }
}

// Dark or white text, whichever reads better on the accent color.
fn on_color(hex: &str) -> &'static str {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffb300);
    let lin = |v: u32| { let v = (v & 255) as f32 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    if 0.2126 * lin(n >> 16) + 0.7152 * lin(n >> 8) + 0.0722 * lin(n) > 0.35 { "#16161a" } else { "#fff" }
}

fn show(window: &Window, view: &WebView) {
    let mut area = Rect::default();
    unsafe { SystemParametersInfoW(0x30, 0, &mut area as *mut Rect as *mut c_void, 0) };
    // Full height where it fits; shorter (and scrollable) on small screens.
    let height = ((area.bottom - area.top - 24) as f64 / window.scale_factor()).min(600.0);
    window.set_inner_size(LogicalSize::new(350.0, height));
    let size = window.outer_size();
    window.set_outer_position(PhysicalPosition::new(area.right - size.width as i32 - 12, area.bottom - size.height as i32 - 12));
    window.set_visible(true);
    window.set_focus();
    unsafe { SetForegroundWindow(window.hwnd() as isize as *mut c_void) };
    let _ = view.focus();
}

fn main() {
    let name = wide("OutageGuardSingleInstance");
    unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if std::io::Error::last_os_error().raw_os_error() == Some(183) { return; }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |e| { let _ = proxy.send_event(UserEvent::Menu(e)); }));
    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| { let _ = proxy.send_event(UserEvent::Tray(e)); }));
    let (tx, rx) = mpsc::channel();
    let proxy = event_loop.create_proxy();
    thread::spawn(move || worker(rx, move |s| { let _ = proxy.send_event(UserEvent::State(s)); }));

    let mut web = WebContext::new(Some(path("webview")));
    let panel = WindowBuilder::new().with_title("Outage Guard").with_decorations(false).with_resizable(false)
        .with_always_on_top(true).with_visible(false).with_skip_taskbar(true).with_undecorated_shadow(false)
        .with_inner_size(LogicalSize::new(350.0, 600.0)).build(&event_loop).expect("window");
    round(&panel);
    let proxy = event_loop.create_proxy();
    let view = WebViewBuilder::new_with_web_context(&mut web).with_html(UI.replace("__FONT__", FONT))
        .with_ipc_handler(move |req| { let _ = proxy.send_event(UserEvent::Ui(req.body().clone())); })
        .build(&panel);
    let Ok(view) = view else {
        rfd::MessageDialog::new().set_description("Outage Guard needs the Microsoft Edge WebView2 Runtime.").show();
        return;
    };
    let ui_proxy = event_loop.create_proxy();
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut auto = run("reg", &["query", RUN_KEY, "/v", "OutageGuard"]);
    if load_login().is_none() { show(&panel, &view); }

    let status = MenuItem::new("Starting...", false, None);
    let quit = MenuItem::new("Quit", true, None);
    let log_item = MenuItem::new("Open log", true, None);
    let pend = MenuItem::new("", true, None);
    let mut pend_shown = false;
    log("app started");
    let mut tray = None;
    let mut login_window: Option<(WebView, Window)> = None;
    let mut state = Value::Null;
    let mut hidden_at = Instant::now();
    let mut was_active = false;
    let mut popup: Option<(WebView, Window)> = None;
    let preview = MenuItem::new("Preview warning", true, None);
    let menu = Menu::new();
    for item in [&status, &preview, &log_item, &quit] { let _ = menu.append(item); }

    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        let mut command = Value::Null;
        match event {
            Event::NewEvents(StartCause::Init) => {
                let icon = logo(&settings().accent, state["ok"] == true);
                tray = TrayIconBuilder::new().with_menu(Box::new(menu.clone())).with_menu_on_left_click(false)
                    .with_icon(icon).with_tooltip("Outage Guard").build().ok();
            }
            Event::UserEvent(UserEvent::State(s)) if !s["popup"].is_null() => command = json!({ "cmd": "popup", "data": s["popup"] }),
            Event::UserEvent(UserEvent::State(s)) => {
                let fa = s["settings"]["lang"] == "fa";
                let next = s["starts"][0].as_i64().map(local);
                status.set_text(match (fa, next) {
                    (true, Some(t)) => format!("بعدی: {}", &t[t.len() - 5..]),
                    (true, None) => "قطعی ثبت نشده".to_string(),
                    (false, t) => format!("Next: {}", t.unwrap_or("none".into())),
                });
                preview.set_text(if fa { "پیش‌نمایش هشدار" } else { "Preview warning" });
                quit.set_text(if fa { "خروج" } else { "Quit" });
                log_item.set_text(if fa { "باز کردن گزارش" } else { "Open log" });
                if let Some(t) = &tray {
                    if s["settings"]["accent"] != state["settings"]["accent"] || s["ok"] != state["ok"] {
                        let ok = s["ok"] == true;
                        let _ = t.set_icon(Some(logo(s["settings"]["accent"].as_str().unwrap_or(""), ok)));
                        let _ = t.set_tooltip(Some(if ok { "Outage Guard: connected" } else { "Outage Guard: not connected" }));
                    }
                }
                // Tray entry to cancel (or undo cancelling) the pending action, only while there is one.
                let p = &s["pending"];
                if p.is_null() {
                    if pend_shown { let _ = menu.remove(&pend); pend_shown = false; }
                } else {
                    let at = local(p["at"].as_i64().unwrap_or(0));
                    let hm = &at[at.len().saturating_sub(5)..];
                    let what = match p["action"].as_str() { Some("shutdown") => "shutdown", Some("alarm") => "alarm", _ => "hibernation" };
                    pend.set_text(match (fa, p["skipped"] == true) {
                        (false, false) => format!("Cancel {what} at {hm}"),
                        (false, true) => format!("Undo cancel ({hm})"),
                        (true, false) => format!("لغو اقدام ساعت {hm}"),
                        (true, true) => format!("برگرداندن لغو ({hm})"),
                    });
                    if !pend_shown { let _ = menu.insert(&pend, 1); pend_shown = true; }
                }
                state = s;
                command = json!({ "cmd": "ready" });
            }
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left, button_state: MouseButtonState::Up, ..
            })) => {
                if panel.is_visible() { panel.set_visible(false); }
                else if hidden_at.elapsed().as_millis() > 300 { show(&panel, &view); }
            }
            Event::UserEvent(UserEvent::Menu(e)) => {
                if e.id == *quit.id() { command = json!({ "cmd": "quit" }); }
                else if e.id == *pend.id() {
                    let p = &state["pending"];
                    if !p.is_null() { command = json!({ "cmd": if p["skipped"] == true { "resume" } else { "cancel" }, "start": p["start"] }); }
                }
                else if e.id == *log_item.id() { let _ = Command::new("notepad").arg(path("log.txt")).spawn(); }
                else if e.id == *preview.id() {
                    ring(5, false);
                    let now = Utc::now().timestamp();
                    let action = settings().action;
                    command = json!({ "cmd": "popup", "data": { "last": true, "start": now + 360, "target": now + 60, "action": action, "preview": true } });
                }
            }
            Event::UserEvent(UserEvent::Ui(text)) => command = serde_json::from_str(&text).unwrap_or_default(),
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                if window_id == panel.id() { panel.set_visible(false); }
                else if popup.as_ref().is_some_and(|(_, w)| w.id() == window_id) { popup = None; sound(false); }
                else { login_window = None; }
            }
            _ => {}
        }
        match command["cmd"].as_str() {
            Some("ready") => if !state.is_null() { let _ = view.evaluate_script(&format!("update({state},{auto})")); },
            Some("hide") => panel.set_visible(false),
            Some("popup") => {
                popup = None;
                if command["data"] == "close" { return; }
                let Ok(window) = WindowBuilder::new().with_title("Outage Guard").with_decorations(false).with_resizable(false)
                    .with_always_on_top(true).with_undecorated_shadow(false)
                    .with_inner_size(LogicalSize::new(360.0, 330.0)).build(target) else { return };
                round(&window);
                let mut area = Rect::default();
                unsafe { SystemParametersInfoW(0x30, 0, &mut area as *mut Rect as *mut c_void, 0) };
                let size = window.outer_size();
                window.set_outer_position(PhysicalPosition::new((area.left + area.right - size.width as i32) / 2, (area.top + area.bottom - size.height as i32) / 2));
                let look = settings();
                let mut data = command["data"].clone();
                data["lang"] = json!(look.lang);
                let html = POPUP.replace("__FONT__", FONT).replace("__DATA__", &data.to_string())
                    .replacen("<style>", &format!("<script>document.documentElement.dataset.theme='{}'</script><style>:root{{--a:{};--on:{}}}", look.theme, look.accent, on_color(&look.accent)), 1);
                let proxy = ui_proxy.clone();
                let view = WebViewBuilder::new_with_web_context(&mut web).with_html(html)
                    .with_ipc_handler(move |req| { let _ = proxy.send_event(UserEvent::Ui(req.body().clone())); })
                    .build(&window);
                if let Ok(view) = view { popup = Some((view, window)); }
            }
            Some(c @ ("popup_ok" | "popup_skip")) => {
                sound(false);
                popup = None;
                if c == "popup_skip" { let _ = tx.send(Msg::Skip(command["start"].as_i64().unwrap_or(0))); }
            }
            Some("quit") => { sound(false); tray.take(); *flow = ControlFlow::Exit; }
            Some("cancel") => { let _ = tx.send(Msg::Skip(command["start"].as_i64().unwrap_or(0))); }
            Some("resume") => { let _ = tx.send(Msg::Unskip(command["start"].as_i64().unwrap_or(0))); }
            Some("refresh") => { let _ = tx.send(Msg::Refresh); }
            Some("logout") => { let _ = tx.send(Msg::Logout); }
            Some("test") => ring(15, command["last"] == true),
            Some("stop") => sound(false),
            Some("save") => if let Ok(s) = serde_json::from_value::<Settings>(command["settings"].clone()) {
                save("settings.json", &s);
                let _ = tx.send(Msg::Wake);
            },
            Some("pick") => {
                let proxy = ui_proxy.clone();
                let command = command.clone();
                thread::spawn(move || if let Some(file) = rfd::FileDialog::new().add_filter("WAV audio", &["wav"]).pick_file() {
                    let _ = proxy.send_event(UserEvent::Ui(json!({ "cmd": "sound", "last": command["last"], "path": file.to_string_lossy() }).to_string()));
                });
            }
            Some(c @ ("sound" | "default")) => {
                let mut settings = settings();
                let slot = if command["last"] == true { &mut settings.final_sound } else { &mut settings.sound };
                *slot = command["path"].as_str().unwrap_or("").into();
                save("settings.json", &settings);
                let _ = tx.send(Msg::Wake);
                if c == "sound" { show(&panel, &view); }
            }
            Some("auto") => {
                let exe = format!("\"{}\"", std::env::current_exe().unwrap_or_default().display());
                if command["on"] == true { run("reg", &["add", RUN_KEY, "/v", "OutageGuard", "/d", &exe, "/f"]); }
                else { run("reg", &["delete", RUN_KEY, "/v", "OutageGuard", "/f"]); }
                auto = run("reg", &["query", RUN_KEY, "/v", "OutageGuard"]);
            }
            Some("login") if login_window.is_none() => {
                let Ok(window) = WindowBuilder::new().with_title("Log in, then open your outage schedule").build(target) else { return };
                let tx = tx.clone();
                let page = WebViewBuilder::new_with_web_context(&mut web)
                    .with_url(SITE)
                    .with_initialization_script(HOOK)
                    .with_ipc_handler(move |req| {
                        let from_site = req.uri().host().is_some_and(|h| h == "bargheman.com" || h.ends_with(".bargheman.com"));
                        if let (true, Ok(l)) = (from_site, serde_json::from_str::<Login>(req.body())) {
                            let _ = tx.send(Msg::Login(l));
                        }
                    })
                    .build(&window);
                if let Ok(page) = page { login_window = Some((page, window)); }
            }
            _ => {}
        }
        // Hide the panel once another app takes over, but only after it was actually in front.
        if panel.is_visible() && *flow != ControlFlow::Exit {
            let active = unsafe { GetAncestor(GetForegroundWindow(), 3) } as isize == panel.hwnd() as isize;
            if active { was_active = true; }
            else if was_active { panel.set_visible(false); hidden_at = Instant::now(); was_active = false; }
            *flow = ControlFlow::WaitUntil(Instant::now() + std::time::Duration::from_millis(150));
        } else { was_active = false; }
    });
}
