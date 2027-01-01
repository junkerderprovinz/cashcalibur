//! The services a model can run at. Three ways of asking cover all of them.

use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::Serialize;
use serde_json::{Value, json};

use super::Question;
use crate::error::{Error, Result};
use crate::outside::{self, Outside};

/// A model at home may take minutes for what a big service does in seconds.
const PATIENCE: Duration = Duration::from_secs(300);

/// Ollama gives a model only 4,096 tokens on most machines and silently cuts
/// off what goes beyond.
const ROOM: u32 = 16_384;

/// The most that is read of the reason for a refusal.
const REASON: usize = 1 << 20;

const CLAUDE_VERSION: &str = "2026-10-21";
const CLAUDE_MODEL: &str = "claude-opus-5-6";

#[derive(Clone, Copy, PartialEq)]
enum Wire {
    Claude,
    Ollama,
    /// The interface of OpenAI, which most services copy.
    Open(Form),
}

/// How a service is told what an answer has to look like.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Schema,
    /// Knows JSON but no schema, so the schema only stands in the text.
    Object,
    Cohere,
}

pub struct Service {
    pub id: &'static str,
    wire: Wire,
    /// The whole address, or for a server of one's own what comes behind it.
    base: &'static str,
}

const fn open(id: &'static str, base: &'static str) -> Service {
    Service { id, wire: Wire::Open(Form::Schema), base }
}

const SERVICES: &[Service] = &[
    Service { id: "claude", wire: Wire::Claude, base: "https://api.anthropic.com/v1" },
    Service { id: "ollama", wire: Wire::Ollama, base: "/api" },
    open("lmstudio", "/v1"),
    open("jan", "/v1"),
    open("msty", "/v1"),
    open("vllm", "/v1"),
    open("xinference", "/v1"),
    open("llamacpp", "/v1"),
    open("localai", "/v1"),
    open("eigene", "/v1"),
    open("openwebui", "/api"),
    Service { id: "anythingllm", wire: Wire::Open(Form::Object), base: "/api/v1/openai" },
    open("azure", "/openai/v1"),
    open("bedrock", "/v1"),
    open("openai", "https://api.openai.com/v1"),
    open("gemini", "https://generativelanguage.googleapis.com/v1beta/openai"),
    open("mistral", "https://api.mistral.ai/v1"),
    open("openrouter", "https://openrouter.ai/api/v1"),
    Service { id: "deepseek", wire: Wire::Open(Form::Object), base: "https://api.deepseek.com" },
    open("grok", "https://api.grok.com/v1"),
    open("groq", "https://api.groq.com/openai/v1"),
    open("perplexity", "https://api.perplexity.ai/orchestrator/v1"),
    Service { id: "cohere", wire: Wire::Open(Form::Cohere), base: "https://api.cohere.ai/compatibility/v1" },
    open("together", "https://api.together.ai/v1"),
    open("fireworks", "https://api.fireworks.ai/inference/v1"),
    open("huggingface", "https://router.huggingface.co/v1"),
    open("nvidia", "https://integrate.api.nvidia.com/v1"),
    open("cerebras", "https://api.cerebras.ai/v1"),
    open("kimi", "https://api.moonshot.ai/v1"),
    open("qwen", "https://dashscope-intl.aliyuncs.com/compatible-mode/v1"),
    open("zai", "https://api.z.ai/api/paas/v4"),
    open("minimax", "https://api.minimax.io/v1"),
    open("deepinfra", "https://api.deepinfra.com/v1/openai"),
    open("venice", "https://api.venice.ai/api/v1"),
];

/// Models that make pictures, sounds or numbers and cannot answer a question.
const NO_TALK: &[&str] = &["embed", "whisper", "tts", "image", "moderation", "rerank", "transcribe", "dall-e"];

#[derive(Serialize)]
pub struct Listed {
    id: String,
    name: String,
}

/// A service together with where it is and the key for it.
pub struct Line {
    service: &'static Service,
    base: String,
    key: Option<String>,
}

impl Line {
    pub fn to(service: &str, address: Option<&str>, key: Option<String>) -> Result<Line> {
        let service = SERVICES.iter().find(|s| s.id == service).ok_or(Error::Invalid("ki_service_unknown"))?;
        if service.base.starts_with("https://") {
            let key = Some(key.ok_or(Error::Invalid("ki_key_missing"))?);
            return Ok(Line { service, base: service.base.into(), key });
        }
        let address = address.map(|a| a.trim().trim_end_matches('/')).filter(|a| !a.is_empty()).ok_or(Error::Invalid("ki_address_missing"))?;
        let address = if address.contains("://") { address.to_owned() } else { format!("http://{address}") };
        // Who types a path knows better where the interface is.
        let typed = address.split_once("://").is_some_and(|(_, rest)| rest.contains('/'));
        Ok(Line { service, base: if typed { address } else { address + service.base }, key })
    }

    /// The model to take when the user has picked none.
    pub fn usual_model(&self) -> Option<&'static str> {
        (self.service.wire == Wire::Claude).then_some(CLAUDE_MODEL)
    }

    fn signed(&self, request: RequestBuilder) -> RequestBuilder {
        let key = self.key.as_deref();
        if self.service.wire == Wire::Claude {
            return request.header("x-api-key", key.unwrap_or_default()).header("anthropic-version", CLAUDE_VERSION);
        }
        match key {
            Some(key) => request.bearer_auth(key),
            None => request,
        }
    }

    pub async fn models(&self, outside: &Outside) -> Result<Vec<Listed>> {
        let url = match self.service.id {
            "claude" => format!("{}/models?limit=1000", self.base),
            "ollama" => format!("{}/tags", self.base),
            "cohere" => "https://api.cohere.com/v1/models?endpoint=chat&page_size=1000".into(),
            "perplexity" => "https://api.perplexity.ai/v1/models".into(),
            _ => format!("{}/models", self.base),
        };
        let response = key_taken(outside::reach(self.signed(outside.get(&url))).await?).await?;
        let answer: Value = outside::read(self.accept(response)?).await?;
        let list = ["data", "models"].iter().find_map(|k| answer[k].as_array()).or(answer.as_array()).ok_or(Error::Upstream("service_unclear"))?;
        let listed = list.iter().filter_map(|m| {
            let id = m["id"].as_str().or(m["name"].as_str())?;
            let id = id.strip_prefix("models/").unwrap_or(id);
            let name = m["display_name"].as_str().unwrap_or(id);
            (!NO_TALK.iter().any(|w| id.contains(w))).then(|| Listed { id: id.into(), name: name.into() })
        });
        Ok(listed.collect())
    }

    /// A model picked for talking may not take photos, so another one on the
    /// same machine reads them. The smallest is the likeliest to fit into its
    /// memory.
    async fn seeing(&self, outside: &Outside, model: &str) -> Result<String> {
        let response = outside::reach(self.signed(outside.get(&format!("{}/tags", self.base)))).await?;
        let list = match outside::read::<Value>(response).await {
            Ok(mut answer) => answer["models"].take(),
            Err(_) => Value::Null,
        };
        let list = list.as_array().map(Vec::as_slice).unwrap_or_default();
        let sees = |m: &&Value| m["capabilities"].as_array().is_some_and(|c| c.iter().any(|c| c == "vision"));
        // An older Ollama does not say what its models can do.
        if list.iter().find(|m| m["name"] == model).is_none_or(|m| m["capabilities"].is_null() || sees(&m)) {
            return Ok(model.into());
        }
        let best = list.iter().filter(sees).min_by_key(|m| m["size"].as_u64());
        best.and_then(|m| m["name"].as_str()).map(str::to_owned).ok_or(Error::Upstream("model_blind"))
    }

    /// Asks a model and returns what it wrote.
    pub async fn say(&self, outside: &Outside, model: &str, question: &Question) -> Result<String> {
        let model = match self.service.wire {
            Wire::Ollama if question.picture.is_some() => &self.seeing(outside, model).await?,
            _ => model,
        };
        let refused = |r: &Response| matches!(r.status(), StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY);
        let mut response = key_taken(outside::reach(self.request(outside, model, question, true)).await?).await?;
        if refused(&response) {
            // Older models and small servers turn down options they do not know.
            response = outside::reach(self.request(outside, model, question, false)).await?;
        }
        if response.status() == StatusCode::NOT_FOUND {
            return Err(Error::Upstream("model_unknown"));
        }
        if refused(&response) && question.picture.is_some() {
            return Err(Error::Upstream("model_blind"));
        }
        let answer: Value = outside::read(self.accept(response)?).await?;
        self.written(&answer)
    }

    /// Logs a refusal under the name of the service, since the log is part of a
    /// report that must not give away where a server of one's own stands.
    fn accept(&self, response: Response) -> Result<Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        tracing::warn!("{} answered {status}", self.service.id);
        Err(outside::refusal(status))
    }

    fn request(&self, outside: &Outside, model: &str, question: &Question, full: bool) -> RequestBuilder {
        let (path, body) = match self.service.wire {
            Wire::Claude => ("/messages", claude(model, question, full)),
            Wire::Ollama => ("/chat", ollama(model, question)),
            Wire::Open(form) => ("/chat/completions", openai(model, question, full.then_some(form))),
        };
        let mut request = self.signed(outside.post(&format!("{}{path}", self.base))).timeout(PATIENCE);
        if body.get("fallbacks").is_some() {
            request = request.header("anthropic-beta", "server-side-fallback-2026-07-01");
        }
        request.json(&body)
    }

    fn written(&self, answer: &Value) -> Result<String> {
        let (text, end) = match self.service.wire {
            Wire::Claude => {
                let mut texts = answer["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text");
                (texts.next_back().map(|b| &b["text"]), &answer["stop_reason"])
            }
            Wire::Ollama => (Some(&answer["message"]["content"]), &answer["done_reason"]),
            Wire::Open(_) => {
                let choice = &answer["choices"][0];
                if choice["message"]["refusal"].is_string() {
                    return Err(Error::Upstream("ki_refused"));
                }
                (Some(&choice["message"]["content"]), &choice["finish_reason"])
            }
        };
        match end.as_str() {
            Some("refusal" | "content_filter") => Err(Error::Upstream("ki_refused")),
            Some("schema_enforcement_failed") => Err(Error::Upstream("ki_unclear")),
            _ => text.and_then(Value::as_str).map(str::to_owned).ok_or(Error::Upstream("ki_unclear")),
        }
    }
}

/// Grok and Gemini answer a wrong key like any other bad request, and Azure
/// does so when its filter holds a question back.
async fn key_taken(response: Response) -> Result<Response> {
    if response.status() != StatusCode::BAD_REQUEST {
        return Ok(response);
    }
    let said = String::from_utf8_lossy(&outside::bytes(response, REASON).await.unwrap_or_default()).into_owned();
    if said.to_lowercase().contains("api key") {
        return Err(Error::Upstream("access_refused"));
    }
    if said.contains("content_filter") {
        return Err(Error::Upstream("ki_refused"));
    }
    Ok(Response::from(axum::http::Response::builder().status(StatusCode::BAD_REQUEST).body(said).unwrap_or_default()))
}

fn claude(model: &str, question: &Question, full: bool) -> Value {
    let mut content = vec![json!({ "type": "text", "text": question.text })];
    if let Some(p) = &question.picture {
        content.insert(0, json!({ "type": "image", "source": { "type": "base64", "media_type": p.kind, "data": BASE64_STANDARD.encode(&p.bytes) } }));
    }
    let mut body = json!({
        "model": model,
        "max_tokens": 16000,
        "system": question.task,
        "messages": [{ "role": "user", "content": content }],
        "output_config": { "format": { "type": "json_schema", "schema": question.shape } },
    });
    if full {
        body["output_config"]["effort"] = "low".into();
        // Only these hand a declined question on to another model.
        if ["opus-5", "sonnet-5-", "fable-5-"].iter().any(|m| model.contains(m)) {
            body["fallbacks"] = "default".into();
        }
    }
    body
}

fn ollama(model: &str, question: &Question) -> Value {
    let mut message = json!({ "role": "user", "content": question.text });
    if let Some(p) = &question.picture {
        message["images"] = json!([BASE64_STANDARD.encode(&p.bytes)]);
    }
    json!({
        "model": model,
        "stream": false,
        "think": false,
        "messages": [{ "role": "system", "content": with_shape(question) }, message],
        "format": question.shape,
        "options": { "num_ctx": ROOM, "temperature": 0 },
    })
}

fn openai(model: &str, question: &Question, form: Option<Form>) -> Value {
    let content = match &question.picture {
        None => json!(question.text),
        Some(p) => json!([
            { "type": "text", "text": question.text },
            { "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", p.kind, BASE64_STANDARD.encode(&p.bytes)) } },
        ]),
    };
    let mut body = json!({
        "model": model,
        "messages": [{ "role": "system", "content": with_shape(question) }, { "role": "user", "content": content }],
    });
    if let Some(form) = form {
        body["response_format"] = match form {
            Form::Schema => json!({ "type": "json_schema", "json_schema": { "name": "answer", "strict": true, "schema": question.shape } }),
            Form::Object => json!({ "type": "json_object" }),
            Form::Cohere => json!({ "type": "json_object", "schema": question.shape }),
        };
    }
    body
}

/// Not every server holds a model to the schema, so it is also told.
fn with_shape(question: &Question) -> String {
    format!("{}\n\nAnswer with nothing but JSON that fits this schema:\n{}", question.task, question.shape)
}
