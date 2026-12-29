//! Anthropic Messages API (`/v1/messages`) adapter with automatic ephemeral prompt-cache breakpoints.
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn endpoint(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    if base.ends_with("/messages") {
        base.to_string()
    } else if base.ends_with("/v1") {
        format!("{base}/messages")
    } else {
        format!("{base}/v1/messages")
    }
}

fn parse_data_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    let media = meta.split(';').next().filter(|s| !s.is_empty()).unwrap_or("image/jpeg");
    Some((media, data))
}

fn push_msg(messages: &mut Vec<Value>, role: &str, mut blocks: Vec<Value>) {
    if blocks.is_empty() {
        return;
    }
    if let Some(last) = messages.last_mut()
        && last["role"].as_str() == Some(role)
        && let Some(arr) = last["content"].as_array_mut()
    {
        arr.append(&mut blocks);
        return;
    }
    messages.push(json!({"role": role, "content": blocks}));
}

fn convert_user_blocks(content: &Value) -> Vec<Value> {
    match content {
        Value::String(s) if !s.is_empty() => vec![json!({"type": "text", "text": s})],
        Value::Array(parts) => {
            let mut out = Vec::with_capacity(parts.len());
            for p in parts {
                match p["type"].as_str().unwrap_or("") {
                    "input_text" | "text" => {
                        if let Some(t) = p["text"].as_str().filter(|s| !s.is_empty()) {
                            out.push(json!({"type": "text", "text": t}));
                        }
                    }
                    "input_image" => {
                        if let Some(u) = p["image_url"].as_str()
                            && let Some((media, data)) = parse_data_url(u)
                        {
                            out.push(json!({
                                "type": "image",
                                "source": {"type": "base64", "media_type": media, "data": data}
                            }));
                        }
                    }
                    _ => {}
                }
            }
            out
        }
        _ => vec![],
    }
}

/// Convert canonical Responses-shaped body into Anthropic `/v1/messages` JSON payload.
pub fn translate_body(body: &Value) -> Value {
    let mut messages: Vec<Value> = vec![];
    match &body["input"] {
        Value::String(s) => push_msg(&mut messages, "user", vec![json!({"type": "text", "text": s})]),
        Value::Array(items) => {
            for item in items {
                let role = item["role"].as_str().unwrap_or("");
                let ty = item["type"].as_str().unwrap_or("");
                if ty == "function_call" {
                    let call_id = item["call_id"].as_str().or_else(|| item["id"].as_str()).unwrap_or("toolu_0");
                    let name = item["name"].as_str().unwrap_or("");
                    let input: Value = item["arguments"]
                        .as_str()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or_else(|| json!({}));
                    push_msg(&mut messages, "assistant", vec![json!({"type": "tool_use", "id": call_id, "name": name, "input": input})]);
                } else if ty == "function_call_output" {
                    let call_id = item["call_id"].as_str().unwrap_or("toolu_0");
                    let output = item["output"].as_str().unwrap_or("");
                    push_msg(&mut messages, "user", vec![json!({"type": "tool_result", "tool_use_id": call_id, "content": output})]);
                } else if role == "user" {
                    push_msg(&mut messages, "user", convert_user_blocks(&item["content"]));
                } else if role == "assistant" {
                    let blocks: Vec<Value> = item["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p["text"].as_str().filter(|s| !s.is_empty()).map(|t| json!({"type": "text", "text": t})))
                        .collect();
                    push_msg(&mut messages, "assistant", blocks);
                }
            }
        }
        _ => {}
    }

    // Place an ephemeral cache breakpoint on the latest user turn to maximize Anthropic prefix cache hits.
    if let Some(last_user) = messages.iter_mut().rev().find(|m| m["role"] == "user")
        && let Some(last_block) = last_user["content"].as_array_mut().and_then(|a| a.last_mut())
        && let Some(obj) = last_block.as_object_mut()
    {
        obj.insert("cache_control".into(), json!({"type": "ephemeral"}));
    }

    let stream = body["stream"].as_bool().unwrap_or(false);
    let mut out = json!({
        "model": body["model"],
        "max_tokens": 4096,
        "messages": messages,
        "stream": stream,
    });
    if let Some(instr) = body["instructions"].as_str().filter(|s| !s.trim().is_empty()) {
        out["system"] = json!([{"type": "text", "text": instr, "cache_control": {"type": "ephemeral"}}]);
    }
    if let Some(tools) = body["tools"].as_array().filter(|t| !t.is_empty()) {
        let mut converted: Vec<Value> = tools
            .iter()
            .filter_map(|t| {
                let name = t["name"].as_str()?;
                Some(json!({
                    "name": name,
                    "description": t["description"].as_str().unwrap_or(""),
                    "input_schema": t["parameters"].clone(),
                }))
            })
            .collect();
        if let Some(last_tool) = converted.last_mut().and_then(Value::as_object_mut) {
            last_tool.insert("cache_control".into(), json!({"type": "ephemeral"}));
        }
        if !converted.is_empty() {
            out["tools"] = Value::Array(converted);
            if body["tool_choice"].as_str() == Some("required") {
                out["tool_choice"] = json!({"type": "any"});
            }
        }
    }
    out
}

fn normalize_usage(inp: u64, cached: u64, written: u64, out: u64) -> Value {
    json!({
        "input_tokens": inp + cached + written,
        "output_tokens": out,
        "input_tokens_details": {
            "cached_tokens": cached,
            "cache_write_tokens": written,
        },
        "output_tokens_details": {"reasoning_tokens": 0},
    })
}

pub fn parse_nonstream(resp: &Value) -> Value {
    let mut output = vec![];
    for (i, blk) in resp["content"].as_array().into_iter().flatten().enumerate() {
        if blk["type"] == "tool_use" {
            let call_id = blk["id"].as_str().unwrap_or("toolu_0");
            let name = blk["name"].as_str().unwrap_or("");
            let args = blk["input"].to_string();
            output.push(json!({
                "type": "function_call",
                "id": format!("fc_{i}"),
                "call_id": call_id,
                "name": name,
                "arguments": args,
            }));
        }
    }
    let u = &resp["usage"];
    let usage = normalize_usage(
        u["input_tokens"].as_u64().unwrap_or(0),
        u["cache_read_input_tokens"].as_u64().unwrap_or(0),
        u["cache_creation_input_tokens"].as_u64().unwrap_or(0),
        u["output_tokens"].as_u64().unwrap_or(0),
    );
    json!({
        "id": resp["id"].as_str().unwrap_or("msg_0"),
        "output": output,
        "usage": usage,
    })
}

#[derive(Default)]
struct BlockAcc {
    item_id: String,
    call_id: String,
    name: String,
    args: String,
    is_tool: bool,
}

#[derive(Default)]
pub struct AnthropicSseState {
    id: String,
    blocks: BTreeMap<usize, BlockAcc>,
    text: String,
    in_tokens: u64,
    cached_tokens: u64,
    written_tokens: u64,
    out_tokens: u64,
    finished: bool,
}

impl AnthropicSseState {
    pub fn feed(&mut self, ev: &Value) -> Vec<Value> {
        let mut out = vec![];
        match ev["type"].as_str().unwrap_or("") {
            "error" => {
                self.finished = true;
                out.push(json!({"type": "error", "error": ev["error"]}));
            }
            "message_start" => {
                let m = &ev["message"];
                if let Some(id) = m["id"].as_str() {
                    self.id = id.to_string();
                }
                let u = &m["usage"];
                self.in_tokens = u["input_tokens"].as_u64().unwrap_or(0);
                self.cached_tokens = u["cache_read_input_tokens"].as_u64().unwrap_or(0);
                self.written_tokens = u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
            }
            "content_block_start" => {
                let idx = ev["index"].as_u64().unwrap_or(0) as usize;
                let cb = &ev["content_block"];
                if cb["type"] == "tool_use" {
                    let item_id = format!("fc_{idx}");
                    let call_id = cb["id"].as_str().map(String::from).unwrap_or_else(|| format!("toolu_{idx}"));
                    let name = cb["name"].as_str().unwrap_or("").to_string();
                    out.push(json!({
                        "type": "response.output_item.added",
                        "item": {"type": "function_call", "id": item_id, "call_id": call_id, "name": name}
                    }));
                    self.blocks.insert(idx, BlockAcc { item_id, call_id, name, args: String::new(), is_tool: true });
                } else {
                    self.blocks.insert(idx, BlockAcc { is_tool: false, ..BlockAcc::default() });
                }
            }
            "content_block_delta" => {
                let idx = ev["index"].as_u64().unwrap_or(0) as usize;
                let delta = &ev["delta"];
                match delta["type"].as_str().unwrap_or("") {
                    "input_json_delta" => {
                        if let Some(d) = delta["partial_json"].as_str().filter(|s| !s.is_empty())
                            && let Some(b) = self.blocks.get_mut(&idx)
                        {
                            b.args += d;
                            out.push(json!({
                                "type": "response.function_call_arguments.delta",
                                "item_id": b.item_id,
                                "delta": d,
                            }));
                        }
                    }
                    "text_delta" => {
                        if let Some(t) = delta["text"].as_str().filter(|s| !s.is_empty()) {
                            self.text += t;
                            out.push(json!({"type": "response.output_text.delta", "delta": t}));
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let idx = ev["index"].as_u64().unwrap_or(0) as usize;
                if let Some(b) = self.blocks.get(&idx).filter(|b| b.is_tool) {
                    out.push(json!({
                        "type": "response.function_call_arguments.done",
                        "item_id": b.item_id,
                        "arguments": if b.args.is_empty() { "{}" } else { &b.args },
                    }));
                }
            }
            "message_delta" => {
                if let Some(n) = ev["usage"]["output_tokens"].as_u64() {
                    self.out_tokens = n;
                }
            }
            "message_stop" => {
                out.extend(self.finish());
            }
            _ => {}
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
        for b in self.blocks.values().filter(|b| b.is_tool) {
            output_items.push(json!({
                "type": "function_call",
                "id": b.item_id,
                "call_id": b.call_id,
                "name": b.name,
                "arguments": if b.args.is_empty() { "{}" } else { &b.args },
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
        let id = if self.id.is_empty() { format!("msg_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()) } else { self.id.clone() };
        out.push(json!({
            "type": "response.completed",
            "response": {
                "id": id,
                "output": output_items,
                "usage": normalize_usage(self.in_tokens, self.cached_tokens, self.written_tokens, self.out_tokens),
            }
        }));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_tool_use_and_cache_usage() {
        let mut st = AnthropicSseState::default();
        let mut evs = vec![];
        evs.extend(st.feed(&json!({"type": "message_start", "message": {"id": "msg_1", "usage": {"input_tokens": 200, "cache_read_input_tokens": 1800, "cache_creation_input_tokens": 0}}})));
        evs.extend(st.feed(&json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "toolu_1", "name": "act", "input": {}}})));
        evs.extend(st.feed(&json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{\"steps\":[]}"}})));
        evs.extend(st.feed(&json!({"type": "content_block_stop", "index": 0})));
        evs.extend(st.feed(&json!({"type": "message_delta", "usage": {"output_tokens": 42}})));
        evs.extend(st.feed(&json!({"type": "message_stop"})));
        assert_eq!(evs[0]["type"], "response.output_item.added");
        assert_eq!(evs[1]["type"], "response.function_call_arguments.delta");
        assert_eq!(evs[2]["type"], "response.function_call_arguments.done");
        let done = evs.last().unwrap();
        assert_eq!(done["type"], "response.completed");
        assert_eq!(done["response"]["usage"]["input_tokens"], 2000);
        assert_eq!(done["response"]["usage"]["input_tokens_details"]["cached_tokens"], 1800);
        assert_eq!(done["response"]["usage"]["output_tokens"], 42);
    }
}
