//! OpenAI Chat Completions (`/v1/chat/completions`) adapter.
//! Works with OpenRouter, Aliyun Bailian (Qwen-VL), Volcengine Ark (Doubao Vision),
//! SiliconFlow, Zhipu, Gemini OpenAI-compat endpoint, Ollama, vLLM, and OpenAI-compatible proxies.
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn endpoint(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

fn convert_user_content(content: &Value) -> Value {
    match content {
        Value::String(s) => json!(s),
        Value::Array(parts) => {
            let mut out = Vec::with_capacity(parts.len());
            for p in parts {
                match p["type"].as_str().unwrap_or("") {
                    "input_text" | "text" => {
                        if let Some(t) = p["text"].as_str() {
                            out.push(json!({"type": "text", "text": t}));
                        }
                    }
                    "input_image" => {
                        if let Some(u) = p["image_url"].as_str() {
                            out.push(json!({"type": "image_url", "image_url": {"url": u}}));
                        }
                    }
                    "image_url" => out.push(p.clone()),
                    _ => {}
                }
            }
            Value::Array(out)
        }
        other => other.clone(),
    }
}

/// Convert canonical Responses-shaped body into `/v1/chat/completions` JSON payload.
pub fn translate_body(body: &Value) -> Value {
    let mut messages: Vec<Value> = vec![];
    if let Some(instr) = body["instructions"].as_str().filter(|s| !s.trim().is_empty()) {
        messages.push(json!({"role": "system", "content": instr}));
    }

    let mut pending_calls: Vec<Value> = vec![];
    let flush_calls = |messages: &mut Vec<Value>, pending: &mut Vec<Value>| {
        if !pending.is_empty() {
            messages.push(json!({"role": "assistant", "content": Value::Null, "tool_calls": std::mem::take(pending)}));
        }
    };

    match &body["input"] {
        Value::String(s) => messages.push(json!({"role": "user", "content": s})),
        Value::Array(items) => {
            for item in items {
                let role = item["role"].as_str().unwrap_or("");
                let ty = item["type"].as_str().unwrap_or("");
                if ty == "function_call" {
                    let call_id = item["call_id"].as_str().or_else(|| item["id"].as_str()).unwrap_or("call_0");
                    let name = item["name"].as_str().unwrap_or("");
                    let args = item["arguments"].as_str().unwrap_or("{}");
                    pending_calls.push(json!({
                        "id": call_id,
                        "type": "function",
                        "function": {"name": name, "arguments": args}
                    }));
                } else if ty == "function_call_output" {
                    flush_calls(&mut messages, &mut pending_calls);
                    let call_id = item["call_id"].as_str().unwrap_or("call_0");
                    let output = item["output"].as_str().unwrap_or("");
                    messages.push(json!({"role": "tool", "tool_call_id": call_id, "content": output}));
                } else if role == "user" {
                    flush_calls(&mut messages, &mut pending_calls);
                    messages.push(json!({"role": "user", "content": convert_user_content(&item["content"])}));
                } else if role == "assistant" {
                    flush_calls(&mut messages, &mut pending_calls);
                    let text: String = item["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !text.is_empty() {
                        messages.push(json!({"role": "assistant", "content": text}));
                    }
                }
            }
            flush_calls(&mut messages, &mut pending_calls);
        }
        _ => {}
    }

    let stream = body["stream"].as_bool().unwrap_or(false);
    let mut out = json!({
        "model": body["model"],
        "messages": messages,
        "stream": stream,
    });
    if stream {
        out["stream_options"] = json!({"include_usage": true});
    }
    if let Some(tools) = body["tools"].as_array().filter(|t| !t.is_empty()) {
        let converted: Vec<Value> = tools
            .iter()
            .filter_map(|t| {
                let name = t["name"].as_str()?;
                Some(json!({
                    "type": "function",
                    "function": {
                        "name": name,
                        "description": t["description"].as_str().unwrap_or(""),
                        "parameters": t["parameters"].clone(),
                    }
                }))
            })
            .collect();
        if !converted.is_empty() {
            out["tools"] = Value::Array(converted);
            if let Some(tc) = body["tool_choice"].as_str() {
                out["tool_choice"] = json!(tc);
            }
        }
    }
    out
}

fn normalize_usage(u: &Value) -> Value {
    let inp = u["prompt_tokens"].as_u64().or_else(|| u["input_tokens"].as_u64()).unwrap_or(0);
    let out = u["completion_tokens"].as_u64().or_else(|| u["output_tokens"].as_u64()).unwrap_or(0);
    let cached = u["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .or_else(|| u["prompt_cache_hit_tokens"].as_u64())
        .unwrap_or(0);
    let thought = u["completion_tokens_details"]["reasoning_tokens"].as_u64().unwrap_or(0);
    json!({
        "input_tokens": inp,
        "output_tokens": out,
        "input_tokens_details": {"cached_tokens": cached},
        "output_tokens_details": {"reasoning_tokens": thought},
    })
}

pub fn parse_nonstream(resp: &Value) -> Value {
    let mut output = vec![];
    if let Some(msg) = resp["choices"].as_array().and_then(|c| c.first()).map(|c| &c["message"]) {
        for (i, tc) in msg["tool_calls"].as_array().into_iter().flatten().enumerate() {
            let call_id = tc["id"].as_str().map(String::from).unwrap_or_else(|| format!("call_{i}"));
            let name = tc["function"]["name"].as_str().unwrap_or("");
            let args = tc["function"]["arguments"].as_str().unwrap_or("{}");
            output.push(json!({
                "type": "function_call",
                "id": format!("fc_{i}"),
                "call_id": call_id,
                "name": name,
                "arguments": args,
            }));
        }
    }
    json!({
        "id": resp["id"].as_str().unwrap_or("chat_0"),
        "output": output,
        "usage": normalize_usage(&resp["usage"]),
    })
}

#[derive(Default)]
struct ToolAcc {
    item_id: String,
    call_id: String,
    name: String,
    args: String,
    added: bool,
}

#[derive(Default)]
pub struct ChatSseState {
    id: String,
    tools: BTreeMap<usize, ToolAcc>,
    text: String,
    usage: Value,
    finished: bool,
}

impl ChatSseState {
    pub fn feed(&mut self, chunk: &Value) -> Vec<Value> {
        let mut out = vec![];
        if chunk["error"].is_object() || chunk["error"].is_string() {
            self.finished = true;
            out.push(json!({"type": "error", "error": chunk["error"]}));
            return out;
        }
        if let Some(id) = chunk["id"].as_str() {
            self.id = id.to_string();
        }
        if chunk["usage"].is_object() {
            self.usage = normalize_usage(&chunk["usage"]);
        }
        let Some(choice) = chunk["choices"].as_array().and_then(|c| c.first()) else {
            return out;
        };
        let delta = &choice["delta"];
        if let Some(s) = delta["content"].as_str().filter(|s| !s.is_empty()) {
            self.text += s;
            out.push(json!({"type": "response.output_text.delta", "delta": s}));
        }
        if let Some(tcs) = delta["tool_calls"].as_array() {
            for tc in tcs {
                let idx = tc["index"].as_u64().unwrap_or(0) as usize;
                let acc = self.tools.entry(idx).or_insert_with(|| ToolAcc {
                    item_id: format!("fc_{idx}"),
                    call_id: format!("call_{idx}"),
                    ..ToolAcc::default()
                });
                if let Some(cid) = tc["id"].as_str().filter(|s| !s.is_empty()) {
                    acc.call_id = cid.to_string();
                }
                if let Some(n) = tc["function"]["name"].as_str().filter(|s| !s.is_empty()) {
                    acc.name += n;
                }
                if !acc.added && !acc.name.is_empty() {
                    acc.added = true;
                    out.push(json!({
                        "type": "response.output_item.added",
                        "item": {
                            "type": "function_call",
                            "id": acc.item_id,
                            "call_id": acc.call_id,
                            "name": acc.name,
                        }
                    }));
                }
                if let Some(a) = tc["function"]["arguments"].as_str().filter(|s| !s.is_empty()) {
                    acc.args += a;
                    if acc.added {
                        out.push(json!({
                            "type": "response.function_call_arguments.delta",
                            "item_id": acc.item_id,
                            "delta": a,
                        }));
                    }
                }
            }
        }
        out
    }

    pub fn finish(&mut self) -> Vec<Value> {
        if self.finished {
            return vec![];
        }
        self.finished = true;
        let mut out = vec![];
        let mut output_items = vec![];
        for acc in self.tools.values() {
            if !acc.added && !acc.name.is_empty() {
                out.push(json!({
                    "type": "response.output_item.added",
                    "item": {"type": "function_call", "id": acc.item_id, "call_id": acc.call_id, "name": acc.name}
                }));
            }
            out.push(json!({
                "type": "response.function_call_arguments.done",
                "item_id": acc.item_id,
                "arguments": acc.args,
            }));
            output_items.push(json!({
                "type": "function_call",
                "id": acc.item_id,
                "call_id": acc.call_id,
                "name": acc.name,
                "arguments": acc.args,
            }));
        }
        if !self.text.is_empty() {
            out.push(json!({"type": "response.output_text.done", "text": self.text}));
            output_items.push(json!({
                "type": "message",
                "role": "assistant",
                "content": [{"type": "output_text", "text": self.text}],
            }));
        }
        let id = if self.id.is_empty() { format!("chat_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()) } else { self.id.clone() };
        let usage = if self.usage.is_object() { self.usage.clone() } else { normalize_usage(&Value::Null) };
        out.push(json!({
            "type": "response.completed",
            "response": {
                "id": id,
                "output": output_items,
                "usage": usage,
            }
        }));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_tool_calls_into_canonical_events() {
        let mut st = ChatSseState::default();
        let mut evs = vec![];
        evs.extend(st.feed(&json!({"id": "c1", "choices": [{"delta": {"tool_calls": [{"index": 0, "id": "call_1", "function": {"name": "act", "arguments": "{\"steps\":["}}]}}]})));
        evs.extend(st.feed(&json!({"id": "c1", "choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": "{\"do\":\"click\",\"x\":10,\"y\":20}]}"}}]}}]})));
        evs.extend(st.feed(&json!({"id": "c1", "choices": [], "usage": {"prompt_tokens": 1000, "completion_tokens": 50, "prompt_tokens_details": {"cached_tokens": 800}}})));
        evs.extend(st.finish());
        assert_eq!(evs[0]["type"], "response.output_item.added");
        assert_eq!(evs[0]["item"]["name"], "act");
        assert_eq!(evs[1]["type"], "response.function_call_arguments.delta");
        assert_eq!(evs.last().unwrap()["type"], "response.completed");
        assert_eq!(evs.last().unwrap()["response"]["usage"]["input_tokens"], 1000);
        assert_eq!(evs.last().unwrap()["response"]["usage"]["input_tokens_details"]["cached_tokens"], 800);
    }

    #[test]
    fn translates_multiturn_images_and_tool_results() {
        let body = json!({
            "model": "qwen-vl-max",
            "instructions": "sys",
            "stream": true,
            "tool_choice": "required",
            "tools": [{"type": "function", "name": "act", "description": "do", "parameters": {"type": "object"}}],
            "input": [
                {"role": "user", "content": [{"type": "input_text", "text": "hi"}, {"type": "input_image", "image_url": "data:image/jpeg;base64,AAA"}]},
                {"type": "function_call", "call_id": "c1", "name": "act", "arguments": "{}"},
                {"type": "function_call_output", "call_id": "c1", "output": "ok"}
            ]
        });
        let chat = translate_body(&body);
        assert_eq!(chat["messages"].as_array().unwrap().len(), 4);
        assert_eq!(chat["messages"][0]["role"], "system");
        assert_eq!(chat["messages"][1]["content"][1]["type"], "image_url");
        assert_eq!(chat["messages"][2]["tool_calls"][0]["id"], "c1");
        assert_eq!(chat["messages"][3]["role"], "tool");
    }
}
