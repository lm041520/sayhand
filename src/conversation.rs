//! One long conversation with the model, over a WebSocket that stays open. Nothing of it is stored at OpenAI (`store: false`):
//! an answer can be gone on from only as long as this connection lives. On servers supporting stream IDs, several questions can use lanes of
//! its own; the newest answer of a lane is the one that can be gone on from.
//!
//! DeepSeek has nothing like that: it remembers nothing, and there is no connection to keep. There every question is a request of its own
//! that brings along everything said before it, which is kept here. For everybody else this looks like a connection that never breaks.
use crate::auth::Auth;
use crate::config::Api;
use crate::log::Log;
use crate::protocol;
use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use reqwest::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::{self, Message, client::IntoClientRequest};

/// Maximum lanes for servers supporting stream IDs.
const LANES: usize = 16;
/// OpenAI closes a connection after an hour. A new one is opened a little earlier, when nothing is under way.
const OLD: Duration = Duration::from_secs(55 * 60);
/// After a connection could not be made, the next try comes no sooner than this.
const AGAIN: Duration = Duration::from_secs(5);
const PING: Duration = Duration::from_secs(15);
const NO_LIFE: Duration = Duration::from_secs(40);
/// So many answers can still be gone on from, where all that was said is kept here.
const KEPT: usize = 16;

/// A part of a message with this field goes along once, and is not told again with the rest of the conversation. Nobody else knows the field.
pub const ONCE: &str = "once";

/// The message as the service is to get it.
pub fn as_sent(message: &mut Value) {
    for part in message["content"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        part.remove(ONCE);
    }
}

/// Strip ephemeral per-turn environment metadata (old timestamps, window lists, mark/page directories, UIA hints)
/// from older history messages so multi-step browsing tasks do not bloat +800 tokens per scroll.
#[cfg(test)]
fn strip_ephemeral_text(text: &str) -> String {
    let mut out = Vec::new();
    let mut skipping_list = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("Desktop state:")
            || t.starts_with("It is 20") && t.contains("mouse pointer is at")
            || t.starts_with("Silence since the last word:")
            || t.starts_with("That was said completely,")
        {
            skipping_list = false;
            continue;
        }
        if t.starts_with("Earlier screens you can look back at")
            || t.starts_with("Your marks on the screen now:")
            || t.starts_with("Texts you wrote that are gone")
            || t.starts_with("Nearby clickable UI controls")
        {
            skipping_list = true;
            continue;
        }
        if skipping_list {
            if t.starts_with("- ") || t.is_empty() {
                continue;
            }
            skipping_list = false;
        }
        out.push(line);
    }
    out.join("\n").trim().to_string()
}

/// Keep full screenshots only for the most recent `keep_recent` history turns and dehydrate ephemeral
/// metadata on older user turns while preserving all user speech, tool calls, results, and notes.
#[cfg(test)]
fn prune_old_images(items: &[Arc<str>], keep_recent: usize) -> Vec<Arc<str>> {
    let img_indices: Vec<usize> = items.iter().enumerate().filter(|(_, s)| s.contains("\"input_image\"")).map(|(i, _)| i).collect();
    let drop_img_until = if img_indices.len() > keep_recent { img_indices[img_indices.len() - keep_recent] } else { 0 };
    let user_indices: Vec<usize> = items.iter().enumerate().filter(|(_, s)| s.contains("\"role\":\"user\"")).map(|(i, _)| i).collect();
    let dehydrate_until = if user_indices.len() > 2 { user_indices[user_indices.len() - 2] } else { 0 };
    if drop_img_until == 0 && dehydrate_until == 0 {
        return items.to_vec();
    }
    items
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let need_img = i < drop_img_until && s.contains("\"input_image\"");
            let need_text = i < dehydrate_until && s.contains("\"role\":\"user\"");
            if (need_img || need_text)
                && let Ok(mut v) = serde_json::from_str::<Value>(s)
                && let Some(parts) = v["content"].as_array_mut()
            {
                let mut changed = false;
                for p in parts.iter_mut() {
                    if need_img && p["type"] == "input_image" {
                        *p = json!({"type": "input_text", "text": "[earlier screenshot omitted]"});
                        changed = true;
                    } else if need_text && p["type"] == "input_text"
                        && let Some(raw) = p["text"].as_str()
                    {
                        let cleaned = strip_ephemeral_text(raw);
                        if cleaned != raw {
                            p["text"] = json!(cleaned);
                            changed = true;
                        }
                    }
                }
                if changed {
                    return Arc::<str>::from(v.to_string());
                }
            }
            s.clone()
        })
        .collect()
}

/// The message as it is told again later.
fn as_kept(message: &mut Value) {
    if let Some(parts) = message["content"].as_array_mut() {
        parts.retain(|p| p.get(ONCE).is_none());
    }
}

#[derive(Default)]
struct State {
    /// Counts the connections: what was said on an earlier one is gone.
    number: u64,
    out: Option<mpsc::UnboundedSender<String>>,
    born: Option<Instant>,
    opening: bool,
    failed: Option<Instant>,
    /// Questions whose answers are not complete yet.
    lanes: HashMap<String, mpsc::UnboundedSender<Value>>,
    /// The lane to try first: each in turn, so that what was said last on one of them stays there for a while.
    turn: usize,
    /// What was said up to each of the last answers and with it, where the other side does not remember it: every piece as it is sent.
    /// Conversations that share a beginning share the pieces, for the pictures in them are large.
    told: VecDeque<(String, Vec<Arc<str>>)>,
}

#[derive(Clone)]
pub struct Line {
    api: Api,
    url: String,
    auth: Auth,
    log: Log,
    /// Set for a service that remembers nothing.
    http: Option<reqwest::Client>,
    pub(crate) pictures: Arc<crate::vision::PictureCache>,
    state: Arc<Mutex<State>>,
}

/// The answer to one question, piece by piece.
pub struct Answer {
    pub lane: String,
    pub events: mpsc::UnboundedReceiver<Value>,
}

/// Nothing more comes on this lane after that.
fn last(kind: &str) -> bool {
    matches!(kind, "response.completed" | "response.incomplete" | "response.failed" | "error")
}

impl Line {
    /// `url`: the address for ordinary requests.
    pub fn new(url: &str, auth: Auth, log: Log) -> Self {
        Self { api: Api::OpenAi, url: url.replacen("http", "ws", 1), auth, log, http: None, pictures: Arc::default(), state: Arc::default() }
    }

    /// For a service that remembers nothing (defaults to DeepSeek Responses).
    #[cfg(test)]
    pub fn telling_all(url: &str, auth: Auth, log: Log, http: reqwest::Client) -> Self {
        Self::telling_all_for(Api::DeepSeek, url, auth, log, http)
    }

    /// For any stateless HTTP protocol (`DeepSeek`, `OpenAiChat`, `Anthropic`).
    pub fn telling_all_for(api: Api, url: &str, auth: Auth, log: Log, http: reqwest::Client) -> Self {
        Self { api, url: url.into(), auth, log, http: Some(http), pictures: Arc::default(), state: Arc::default() }
    }

    // OpenAI rejects stream_id. Never let two untagged answers share one socket.
    pub(crate) fn single(&self) -> bool {
        self.url.starts_with("wss://api.openai.com/")
    }

    /// True when this line runs over per-request HTTP (e.g. DeepSeek) rather than a persistent WebSocket.
    pub(crate) fn is_http(&self) -> bool {
        self.http.is_some()
    }

    /// Connection number if the line is alive, even when a single-lane WebSocket is temporarily busy.
    pub(crate) fn active_number(&self) -> Option<u64> {
        let s = self.state.lock().unwrap();
        if self.http.is_some() {
            return Some(s.number);
        }
        s.out.as_ref().map(|_| s.number)
    }

    /// The number of the connection, if there is one that can be used now.
    pub fn number(&self) -> Option<u64> {
        let mut s = self.state.lock().unwrap();
        if self.http.is_some() {
            return Some(s.number);
        }
        if s.lanes.is_empty() && s.born.is_some_and(|b| b.elapsed() > OLD) {
            (s.out, s.born) = (None, None);
        }
        if self.single() && !s.lanes.is_empty() {
            return None; // Build a complete independent HTTP request while busy.
        }
        s.out.as_ref().map(|_| s.number)
    }

    /// Connect in the background, unless that is done or being done.
    pub fn open(&self) {
        if self.http.is_some() {
            return;
        }
        {
            let mut s = self.state.lock().unwrap();
            if s.out.is_some() || s.opening || s.failed.is_some_and(|t| t.elapsed() < AGAIN) {
                return;
            }
            s.opening = true;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let t0 = Instant::now();
            if let Err(e) = me.serve(t0).await {
                me.log.ev("line_down", json!({"error": me.auth.redact(&format!("{e:#}")), "after_s": t0.elapsed().as_secs()}));
            }
        });
    }

    async fn serve(&self, t0: Instant) -> Result<()> {
        let connect = async {
            let (mut req, auth) = (self.url.as_str().into_client_request()?, self.auth.header().await?);
            req.headers_mut().insert(AUTHORIZATION, auth.clone());
            let c = tokio::time::timeout(Duration::from_secs(10), crate::ws_transport::connect(req)).await.context("连接超时")?;
            if let (Err(tungstenite::Error::Http(r)), Some(p)) = (&c, self.auth.plan())
                && r.status() == 401
            {
                p.renew_refused(&auth).await?;
            }
            anyhow::Ok(c?.0)
        };
        let ws = connect.await;
        let (out, mut to_send) = mpsc::unbounded_channel::<String>();
        let number = {
            let mut s = self.state.lock().unwrap();
            s.opening = false;
            if ws.is_err() {
                s.failed = Some(Instant::now());
            } else {
                s.number += 1;
                (s.out, s.born, s.failed) = (Some(out), Some(Instant::now()), None);
                s.lanes.clear();
            }
            s.number
        };
        let (mut write, mut read) = ws?.split();
        self.log.ev("line_up", json!({"ms": t0.elapsed().as_millis() as u64, "number": number}));
        let writing = tokio::spawn(async move {
            let mut ping = tokio::time::interval(PING);
            loop {
                let m = tokio::select! {
                    t = to_send.recv() => match t {
                        Some(t) => Message::text(t),
                        None => break drop(write.close().await),
                    },
                    _ = ping.tick() => Message::Ping(Default::default()),
                };
                if write.send(m).await.is_err() {
                    break;
                }
            }
        });
        let r = loop {
            let m = match tokio::time::timeout(NO_LIFE, read.next()).await {
                Err(_) => break Err(anyhow::anyhow!("连接无响应")),
                Ok(None) => break Ok(()),
                Ok(Some(Err(e))) => break Err(e.into()),
                Ok(Some(Ok(m))) => m,
            };
            match m {
                Message::Text(t) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        self.pass_on(number, v);
                    }
                }
                Message::Close(c) => break c.map_or(Ok(()), |c| Err(anyhow::anyhow!("{} {}", c.code, c.reason))),
                _ => {}
            }
        };
        writing.abort();
        self.drop_line(number);
        r
    }

    /// Give this connection up. The next one gets another number.
    pub fn cut(&self) {
        let number = self.state.lock().unwrap().number;
        self.drop_line(number);
    }

    /// Whoever still waits for an answer on this connection finds the end of it.
    fn drop_line(&self, number: u64) {
        let mut s = self.state.lock().unwrap();
        if s.number == number {
            (s.out, s.born) = (None, None);
            s.lanes.clear();
            if self.http.is_some() {
                s.number += 1;
                s.told.clear();
            }
        }
    }

    fn pass_on(&self, number: u64, v: Value) {
        let (kind, mut s) = (v["type"].as_str().unwrap_or("").to_string(), self.state.lock().unwrap());
        if s.number != number { return; }
        // an error may come without a name; it can only be about the one question there is, or about all of them
        let lanes: Vec<String> = match v["stream_id"].as_str() {
            Some(l) => vec![l.into()],
            None => s.lanes.keys().cloned().collect(),
        };
        for l in lanes {
            if let Some(tx) = s.lanes.get(&l) {
                let _ = tx.send(v.clone());
            }
            if last(&kind) {
                s.lanes.remove(&l);
            }
        }
    }

    /// One request with all that was said before it.
    fn tell_all(&self, http: &reqwest::Client, number: u64, mut body: Value) -> Result<Answer> {
        let (tx, events) = mpsc::unbounded_channel();
        let b = body.as_object_mut().context("请求格式错误")?;
        let (from, new) = (b.remove("previous_response_id"), b.remove("input"));
        let (mut said, lane) = {
            let mut s = self.state.lock().unwrap();
            if s.number != number {
                bail!("之前的对话已失效");
            }
            s.turn += 1;
            let before = match from.as_ref().and_then(Value::as_str) {
                Some(id) => s.told.iter().find(|t| t.0 == id).context("之前的对话已失效")?.1.clone(),
                None => vec![],
            };
            (before, format!("lane-{}", s.turn))
        };
        let written = |as_: fn(&mut Value)| new.as_ref().and_then(Value::as_array).into_iter().flatten().map(move |i| {
            let mut i = i.clone();
            as_(&mut i);
            Arc::<str>::from(i.to_string())
        });
        // Keep earlier turns byte-identical so strict prefix caches hit 90%+ across turns;
        // clean resets happen via `anew` once `keep_tokens` is reached.
        let whole = if self.api == Api::DeepSeek {
            let rest = body.to_string();
            let joined = said.iter().cloned().chain(written(as_sent)).collect::<Vec<_>>().join(",");
            format!("{{\"input\":[{joined}],{}", &rest[1..])
        } else {
            let all_items: Vec<Value> = said
                .iter()
                .cloned()
                .chain(written(as_sent))
                .filter_map(|s| serde_json::from_str::<Value>(&s).ok())
                .collect();
            body["input"] = Value::Array(all_items);
            protocol::translate_body(self.api, body).to_string()
        };
        said.extend(written(as_kept));
        let (http, me) = (http.clone(), self.clone());
        tokio::spawn(async move {
            let went = async {
                let auth = me.auth.header().await?;
                let req = protocol::apply_headers(http.post(&me.url), me.api, &auth)
                    .header("Content-Type", "application/json")
                    .body(whole);
                let r = req.send().await?;
                if !r.status().is_success() {
                    bail!("HTTP {}: {}", r.status(), r.text().await.unwrap_or_default().chars().take(300).collect::<String>());
                }
                let (mut buf, mut stream) = (vec![], r.bytes_stream());
                let mut adapter = protocol::SseAdapter::for_api(me.api);
                while let Some(chunk) = stream.next().await {
                    buf.extend_from_slice(&chunk?);
                    while let Some(p) = buf.iter().position(|&c| c == b'\n') {
                        let line: Vec<u8> = buf.drain(..=p).collect();
                        let line = String::from_utf8_lossy(&line);
                        let Some(data) = line.trim_end().strip_prefix("data:") else { continue };
                        for v in adapter.feed_line(data) {
                            if v["type"] == "response.completed" {
                                me.keep(number, &v["response"], std::mem::take(&mut said));
                            }
                            if tx.send(v).is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
                for v in adapter.finish() {
                    if v["type"] == "response.completed" {
                        me.keep(number, &v["response"], std::mem::take(&mut said));
                    }
                    if tx.send(v).is_err() {
                        return Ok(());
                    }
                }
                anyhow::Ok(())
            };
            tokio::select! {
                biased;
                _ = tx.closed() => return,
                res = went => {
                    if let Err(e) = res {
                        let _ = tx.send(json!({"type": "error", "message": me.auth.redact(&format!("{e:#}"))}));
                    }
                }
            }
        });
        Ok(Answer { lane, events })
    }

    /// This answer can be gone on from. All of it belongs to the conversation: DeepSeek turns down a request without the thoughts that
    /// led to an earlier step.
    fn keep(&self, number: u64, answer: &Value, mut said: Vec<Arc<str>>) {
        let Some(id) = answer["id"].as_str() else { return };
        said.extend(answer["output"].as_array().into_iter().flatten().map(|i| i.to_string().into()));
        let mut s = self.state.lock().unwrap();
        if s.number == number {
            s.told.push_back((id.into(), said));
            if s.told.len() > KEPT {
                s.told.pop_front();
            }
        }
    }

    /// Ask on the connection with this number. `not`: the lane of the answer it goes on from, which other questions may still need.
    pub fn ask(&self, number: u64, mut body: Value, not: Option<&str>) -> Result<Answer> {
        if let Some(http) = &self.http {
            return self.tell_all(http, number, body);
        }
        let mut s = self.state.lock().unwrap();
        let out = s.out.clone().filter(|_| s.number == number).context("长连接已断开")?;
        if self.single() && !s.lanes.is_empty() {
            bail!("WebSocket busy");
        }
        let mut lanes = (s.turn..s.turn + LANES).map(|i| (i, format!("lane-{}", i % LANES)));
        let Some((i, lane)) = lanes.find(|(_, l)| !s.lanes.contains_key(l) && not != Some(l)) else {
            bail!("并发请求过多");
        };
        s.turn = (i + 1) % LANES;
        let (tx, events) = mpsc::unbounded_channel();
        s.lanes.insert(lane.clone(), tx);
        drop(s);
        let b = body.as_object_mut().context("请求格式错误")?;
        b.insert("type".into(), json!("response.create"));
        if !self.single() {
            b.insert("stream_id".into(), json!(lane));
        }
        b.remove("stream");
        out.send(body.to_string()).ok().context("长连接已断开")?;
        Ok(Answer { lane, events })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Answers every question that comes over a WebSocket by what `reply` says: events, each some milliseconds after the one before.
    /// The lane is added to them. None: the connection breaks.
    pub async fn stand_in(reply: impl Fn(&Value) -> Option<Vec<(u64, Value)>> + Send + Sync + 'static) -> (String, mpsc::UnboundedReceiver<Value>) {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let ((tx, rx), reply) = (mpsc::unbounded_channel(), Arc::new(reply));
        tokio::spawn(async move {
            while let Ok((s, _)) = server.accept().await {
                let (tx, reply) = (tx.clone(), reply.clone());
                tokio::spawn(async move {
                    let Ok(ws) = tokio_tungstenite::accept_async(s).await else { return };
                    let (mut write, mut read) = ws.split();
                    let (back, mut out) = mpsc::unbounded_channel::<Option<String>>();
                    tokio::spawn(async move {
                        while let Some(Some(t)) = out.recv().await {
                            if write.send(Message::text(t)).await.is_err() {
                                break;
                            }
                        }
                        let _ = write.close().await;
                    });
                    while let Some(Ok(m)) = read.next().await {
                        let Message::Text(t) = m else { continue };
                        let q: Value = serde_json::from_str(&t).unwrap();
                        let (lane, events, back) = (q["stream_id"].clone(), reply(&q), back.clone());
                        let _ = tx.send(q);
                        tokio::spawn(async move {
                            let Some(events) = events else { return drop(back.send(None)) };
                            for (ms, mut e) in events {
                                tokio::time::sleep(Duration::from_millis(ms)).await;
                                e["stream_id"] = lane.clone();
                                let _ = back.send(Some(e.to_string()));
                            }
                        });
                    }
                });
            }
        });
        (url, rx)
    }

    pub async fn connected(l: &Line) -> u64 {
        l.open();
        for _ in 0..200 {
            if let Some(n) = l.number() {
                return n;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no connection");
    }

    #[test]
    fn old_images_are_pruned_while_keeping_recent_and_text() {
        let mk = |n: u32| -> Arc<str> {
            json!({"role": "user", "content": [
                {"type": "input_text", "text": format!("The user says: step {n}\nDesktop state: Active window: \"Chrome\" | IME: EN.\nIt is 2026-12-27 16:00:00. Nothing on the screen has changed for 100 ms. The user's mouse pointer is at (10, 20), and they hold down nothing.\nYour marks on the screen now:\n- r1 at (1, 2)")},
                {"type": "input_image", "image_url": format!("data:image/jpeg;base64,img{n}")}
            ]}).to_string().into()
        };
        let reply: Arc<str> = json!({"type": "function_call", "name": "act"}).to_string().into();
        let items = vec![mk(1), reply.clone(), mk(2), mk(3), mk(4)];
        let pruned = prune_old_images(&items, 2);
        assert!(pruned[0].contains("step 1") && !pruned[0].contains("input_image") && pruned[0].contains("omitted"));
        assert!(!pruned[0].contains("Desktop state:") && !pruned[0].contains("mouse pointer is at") && !pruned[0].contains("r1 at"));
        assert_eq!(pruned[1], reply);
        assert!(pruned[2].contains("step 2") && !pruned[2].contains("input_image") && !pruned[2].contains("Desktop state:"));
        assert!(pruned[3].contains("img3") && pruned[3].contains("Desktop state:") && pruned[4].contains("img4"));
    }

    #[test]
    fn openai_answers_without_stream_ids_stay_isolated() {
        let dir = std::env::temp_dir().join(format!("sayhand-single-{}", std::process::id()));
        let l = Line::new("https://api.openai.com/v1/responses", Auth::Key(crate::key::Key::fake("test")), Log::open(&dir, true).unwrap());
        let (tx, mut rx) = mpsc::unbounded_channel();
        l.state.lock().unwrap().out = Some(tx);
        let n = l.number().unwrap();
        let mut first = l.ask(n, json!({"input":"test"}), None).unwrap();
        let q: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert!(q.get("stream_id").is_none());
        assert!(l.number().is_none() && l.ask(n, json!({}), None).is_err());
        l.pass_on(n+1, json!({"type":"response.completed"}));
        assert!(first.events.try_recv().is_err());
        l.pass_on(n, json!({"type":"response.completed"}));
        assert!(first.events.try_recv().is_ok());
        assert_eq!(l.number(), Some(n));
    }

    #[tokio::test]
    async fn several_questions_at_a_time_each_get_their_own_answer() {
        let dir = std::env::temp_dir().join(format!("sayhand-line-{}", std::process::id()));
        let (url, mut got) = stand_in(|q| {
            let n = q["input"].as_u64().unwrap();
            (n < 9).then(|| vec![(80 / n, json!({"type": "response.created", "n": n})), (20, json!({"type": "response.completed", "n": n}))])
        })
        .await;
        let l = Line::new(&url, Auth::Key(crate::key::Key::fake("test")), Log::open(&dir, true).unwrap());
        assert!(l.number().is_none() && l.ask(1, json!({}), None).is_err(), "nothing without a connection");
        let n = connected(&l).await;
        let ask = |v: u64, not: Option<&str>| l.ask(n, json!({"input": v, "stream": true}), not).unwrap();
        let (mut a, mut b) = (ask(1, None), ask(4, Some("lane-1")));
        assert_eq!((a.lane.as_str(), b.lane.as_str()), ("lane-0", "lane-2"), "the lane that is still needed is left alone");
        for (x, n) in [(&mut b, 4), (&mut a, 1)] {
            for kind in ["response.created", "response.completed"] {
                let e = x.events.recv().await.unwrap();
                assert_eq!((e["type"].as_str(), e["n"].as_u64()), (Some(kind), Some(n)));
            }
            assert!(x.events.recv().await.is_none(), "that was all");
        }
        let q = got.recv().await.unwrap();
        assert_eq!((q["type"].as_str(), q.get("stream")), (Some("response.create"), None));
        // the connection breaks: whoever waits is told, and a new one gets another number
        let mut c = ask(9, None);
        assert!(c.events.recv().await.is_none() && l.number().is_none());
        assert!(connected(&l).await > n && l.ask(n, json!({}), None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
