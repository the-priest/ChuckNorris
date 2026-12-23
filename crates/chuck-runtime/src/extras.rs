//! What the agent does for the user beside the work itself: pictures and
//! videos shown in the window, reminders, and daemons that keep an eye on
//! something.

use crate::agent::Ctx;
use crate::events::Event;
use crate::exec::LeadCall;
use chuck_core::evidence::clip;
use chuck_core::AgentId;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// Pictures or videos shown per ask.
const MEDIA_N: usize = 6;
/// Downloaded pictures kept on disk.
const MEDIA_KEEP: usize = 300;

/// Run `f` over `items`, all at once (there are few), keeping the order.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|s| {
        let hs: Vec<_> = items.iter().map(|it| s.spawn(|| f(it))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

/// One of these calls, carried out: what the agent reads back.
pub fn extra(ctx: &Ctx, id: AgentId, call: &LeadCall) -> String {
    let what = if call.arg.trim().is_empty() { call.body.trim() } else { call.arg.trim() };
    if what.is_empty() {
        return format!("[{}: nothing given]", call.tag);
    }
    let t0 = Instant::now();
    let (ok, summary, text) = match call.tag.as_str() {
        "images" | "videos" => {
            ctx.events.emit(Event::Running { id, tool: call.tag.clone(), cmd: clip(what, 200) });
            media(ctx, &call.tag, what)
        }
        kind => schedule(ctx, kind, format!("{} {}", call.arg.trim(), call.body.trim()).trim()),
    };
    ctx.kernel.syscall(id, &call.tag, what, t0.elapsed().as_secs_f64() * 1000.0, text.len(), false);
    ctx.events.emit(Event::Action { id, tool: call.tag.clone(), arg: what.chars().take(200).collect(), ok,
                                    summary: summary.chars().take(300).collect() });
    text
}

/// ```remind```, ```daemon``` and ```routine```: checked, then handed to whoever keeps them.
pub(crate) fn schedule(ctx: &Ctx, tag: &str, spec: &str) -> (bool, String, String) {
    match chuck_daemon::split_spec(spec, chuck_daemon::now()) {
        Ok((when, what)) => {
            let (kind, set) = match tag { "remind" => ("remind", "reminder set,"), "routine" => ("job", "job scheduled,"), _ => ("report", "watcher set,") };
            let said = format!("{set} {}: {}",
                               chuck_daemon::describe(&when), what);
            ctx.events.emit(Event::Schedule { kind: kind.into(), when, what, waits: false });
            (true, said.clone(), format!("[{said}]"))
        }
        Err(e) => (false, e.clone(), format!("[{tag} not set: {e}]")),
    }
}

/// ```images``` / ```videos```: found, the pictures downloaded and checked,
/// shown to the user as a card. -> (ok, summary, what the model reads).
fn media(ctx: &Ctx, tag: &str, query: &str) -> (bool, String, String) {
    let Some(web) = ctx.cfg.web.as_deref() else {
        return (false, "no web".into(), format!("[{tag}: the web isn't available in this run]"));
    };
    let dir = ctx.cfg.store.join("media");
    let found = if tag == "images" { web.images(query, MEDIA_N) } else { web.videos(query, MEDIA_N) };
    let found = match found {
        Ok(f) => f,
        Err(e) => return (false, e.clone(), format!("[{tag} {query}: {e}]")),
    };
    let stop = || ctx.stop.load(Ordering::Relaxed);
    let counted = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    if tag == "images" {
        let got: Vec<Option<crate::Picture>> = parallel(&found, |m| {
            if stop() {
                return None;
            }
            // the full picture, else its thumbnail
            let path = web.download_image(&m.src, &dir)
                .or_else(|e| m.thumb.as_deref().map_or(Err(e), |t| web.download_image(t, &dir)));
            path.ok().map(|path| crate::Picture { path, src: m.src.clone(), page: m.page.clone(), title: m.title.clone() })
        });
        let items: Vec<crate::Picture> = got.into_iter().flatten().collect();
        chuck_web::media::prune(&dir, MEDIA_KEEP);
        if items.is_empty() {
            return (false, "none downloaded".into(), format!("[images {query}: {} found, but none could be downloaded as a \
                picture]", found.len()));
        }
        let list: Vec<String> = items.iter().map(|p| format!("- {} ({})", if p.title.is_empty() { "untitled" } else { &p.title },
                                                              chuck_web::domain(&p.page))).collect();
        let n = counted(items.len(), "picture");
        ctx.events.emit(Event::Gallery { query: query.into(), items });
        (true, n.clone(), format!("[images {query}: showed the user {n} — you don't see them:\n{}]", list.join("\n")))
    } else {
        let items: Vec<crate::Video> = parallel(&found, |m| crate::Video {
            title: m.title.clone(), url: m.src.clone(), length: m.length.clone(),
            thumb: if stop() { None } else { m.thumb.as_deref().and_then(|t| web.download_image(t, &dir).ok()) },
        });
        chuck_web::media::prune(&dir, MEDIA_KEEP);
        let list: Vec<String> = items.iter().map(|v| format!("- {}{} {}", v.title,
            v.length.as_ref().map(|l| format!(" ({l})")).unwrap_or_default(), v.url)).collect();
        let n = counted(items.len(), "video");
        ctx.events.emit(Event::Videos { query: query.into(), items });
        (true, n.clone(), format!("[videos {query}: showed the user {n}:\n{}]", list.join("\n")))
    }
}
