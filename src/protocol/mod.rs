//! Protocol adapters translating provider wire formats (OpenAI Chat Completions, Anthropic Messages)
//! to and from Sayhand's canonical Responses-style event stream so `Reader`, `conversation::Line`,
//! `second_look`, `judge_confirm`, and `wishes` work identically across all providers.
pub mod anthropic;
pub mod openai_chat;

use crate::config::Api;
use reqwest::header::{AUTHORIZATION, HeaderName, HeaderValue};
use serde_json::Value;

/// Explicit capability flags replacing scattered provider-name checks across the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// Server-side stateful WebSocket with `previous_response_id` (OpenAI Responses).
    pub stateful_ws: bool,
    /// Supports `reasoning.effort` in the request payload.
    pub reasoning_effort: bool,
    /// Supports `plain_after_ms` non-thinking racing.
    pub plain_race: bool,
    /// Supports enlarged crop parts (`look_closer`, `show_press`, `second_look`).
    pub parts: bool,
    /// Align screenshot dimensions to a vision patch grid (e.g. 14px for DeepSeek / Qwen-VL).
    pub patch_align: Option<u32>,
    /// Requires explicit `cache_control` breakpoints (Anthropic).
    pub explicit_cache: bool,
}

impl Api {
    pub const fn capabilities(self) -> Capabilities {
        match self {
            Api::OpenAi => Capabilities {
                stateful_ws: true,
                reasoning_effort: true,
                plain_race: false,
                parts: false,
                patch_align: None,
                explicit_cache: false,
            },
            Api::DeepSeek => Capabilities {
                stateful_ws: false,
                reasoning_effort: true,
                plain_race: true,
                parts: true,
                patch_align: Some(14),
                explicit_cache: false,
            },
            Api::OpenAiChat => Capabilities {
                stateful_ws: false,
                reasoning_effort: false,
                plain_race: false,
                parts: true,
                patch_align: Some(14),
                explicit_cache: false,
            },
            Api::Anthropic => Capabilities {
                stateful_ws: false,
                reasoning_effort: false,
                plain_race: false,
                parts: true,
                patch_align: None,
                explicit_cache: true,
            },
        }
    }
}

/// Endpoint URL for a given protocol and base URL.
pub fn endpoint(api: Api, base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    match api {
        Api::OpenAi | Api::DeepSeek => format!("{base}/responses"),
        Api::OpenAiChat => openai_chat::endpoint(base),
        Api::Anthropic => anthropic::endpoint(base),
    }
}

/// Auth & protocol headers for an HTTP request.
pub fn apply_headers(req: reqwest::RequestBuilder, api: Api, auth_header: &HeaderValue) -> reqwest::RequestBuilder {
    match api {
        Api::Anthropic => {
            let s = auth_header.to_str().unwrap_or("");
            let raw = s.strip_prefix("Bearer ").unwrap_or(s).trim();
            req.header(HeaderName::from_static("x-api-key"), raw)
                .header(HeaderName::from_static("anthropic-version"), HeaderValue::from_static("2023-06-01"))
        }
        Api::OpenAi | Api::DeepSeek | Api::OpenAiChat => req.header(AUTHORIZATION, auth_header.clone()),
    }
}

/// Translate canonical Responses-shaped request body into the target wire protocol body.
pub fn translate_body(api: Api, body: Value) -> Value {
    match api {
        Api::OpenAi | Api::DeepSeek => body,
        Api::OpenAiChat => openai_chat::translate_body(&body),
        Api::Anthropic => anthropic::translate_body(&body),
    }
}

/// Translate a non-streaming HTTP JSON response (used by `second_look::find`) into canonical `{output, usage}`.
pub fn parse_nonstream(api: Api, resp: Value) -> Value {
    match api {
        Api::OpenAi | Api::DeepSeek => resp,
        Api::OpenAiChat => openai_chat::parse_nonstream(&resp),
        Api::Anthropic => anthropic::parse_nonstream(&resp),
    }
}

/// Stateful SSE normalizer that converts provider-specific SSE payloads into canonical Responses events.
pub enum SseAdapter {
    Passthrough,
    OpenAiChat(openai_chat::ChatSseState),
    Anthropic(anthropic::AnthropicSseState),
}

impl SseAdapter {
    pub fn for_api(api: Api) -> Self {
        match api {
            Api::OpenAi | Api::DeepSeek => Self::Passthrough,
            Api::OpenAiChat => Self::OpenAiChat(openai_chat::ChatSseState::default()),
            Api::Anthropic => Self::Anthropic(anthropic::AnthropicSseState::default()),
        }
    }

    /// Consume one SSE `data:` line (raw trimmed payload after `data:`). Returns 0 or more canonical events.
    pub fn feed_line(&mut self, data: &str) -> Vec<Value> {
        let trimmed = data.trim();
        if trimmed.is_empty() {
            return vec![];
        }
        if trimmed == "[DONE]" {
            return self.finish();
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            return vec![];
        };
        match self {
            Self::Passthrough => vec![v],
            Self::OpenAiChat(st) => st.feed(&v),
            Self::Anthropic(st) => st.feed(&v),
        }
    }

    /// Flush terminal events when the HTTP stream reaches EOF.
    pub fn finish(&mut self) -> Vec<Value> {
        match self {
            Self::Passthrough => vec![],
            Self::OpenAiChat(st) => st.finish(),
            Self::Anthropic(st) => st.finish(),
        }
    }
}
