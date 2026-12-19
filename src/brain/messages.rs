//! One reply from a model over the Messages API. The Claude API speaks it, and
//! so does our own llama.cpp server. Replies arrive in pieces.

use std::{
    fmt,
    io::{BufRead, BufReader, Read},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use super::chat;
use serde_json::{Map, Value, json};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

const VERSION: &str = "2026-10-21";
/// One line of a reply is never longer than this.
pub(super) const LONGEST_LINE: usize = 4 * 1024 * 1024;

/// A key that cannot be printed by accident.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty()).then(|| Self(text.into()))
    }

    /// Only where it is sent, never to be shown.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(secret)")
    }
}

/// The form a service wants requests in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talks {
    /// The Claude way. Our own llama.cpp server speaks it too.
    Messages,
    /// The OpenAI way: see `chat`.
    Chat,
}

/// The name of the Claude API's own server.
pub const CLAUDE: &str = "Claude";

#[derive(Clone, Debug)]
pub struct Server {
    /// For the user, when something goes wrong.
    pub name: &'static str,
    pub talks: Talks,
    /// Sent beside the conversation, only for `Talks::Chat`.
    pub extra: Value,
    /// Names one conversation, where the service wants that.
    pub session: Option<String>,
    pub url: String,
    pub key: Option<Secret>,
    /// Over the internet, not on this PC.
    pub cloud: bool,
    /// The longest one reply may take.
    pub limit: Duration,
}

/// What a reply is made of.
#[derive(Debug)]
pub enum Got {
    /// The next few words.
    Words(String),
    /// A request that has fully arrived. `input` is an error if it was broken.
    Call {
        id: String,
        name: String,
        input: Result<Value, String>,
    },
    /// The reply is over. Everything in it, to send back unchanged.
    End(Result<Vec<Value>, String>),
}

/// Ask in a thread of its own. Dropping the receiver forgets the reply.
pub fn ask(server: &Arc<Server>, body: Value) -> Receiver<Got> {
    let (give, take) = channel();
    let server = server.clone();
    thread::spawn(move || {
        let end = reply(&server, &body, &give);
        let _ = give.send(Got::End(end));
    });
    take
}

/// The system's own HTTPS. Every agent that leaves this PC must be given it:
/// ureq's default is not built in, and panics at the first https address.
pub fn tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

pub(super) fn agent(server: &Server) -> Agent {
    let config = Agent::config_builder()
        // The key must never follow a redirect.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .tls_config(tls())
        .user_agent("mikuda")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(server.limit));
    if server.cloud {
        config.build().new_agent()
    } else {
        // What stays on this PC must not go through a proxy.
        config.proxy(None).build().new_agent()
    }
}

/// An error in words for the user. Never holds the key or the request.
pub(super) fn no_connection(server: &Server, error: &ureq::Error) -> String {
    let name = server.name;
    match error {
        ureq::Error::Timeout(_) => "The brain took too long to answer.".into(),
        _ if !server.cloud => format!("{name} does not answer. Is it running?"),
        ureq::Error::Tls(_) | ureq::Error::NativeTls(_) => {
            format!("I could not make a safe connection to {name}.")
        }
        _ => format!("I cannot reach {name}. Check the internet."),
    }
}

pub(super) fn bad_status(server: &Server, status: u16, body: &str) -> String {
    let name = server.name;
    let body = body.to_lowercase();
    if !server.cloud && body.contains("context") {
        return "This became too long for the local model. Ask again in fewer steps.".into();
    }
    match status {
        401 if name == CLAUDE => "Claude does not accept the key. Check ANTHROPIC_API_KEY.".into(),
        401 => format!("{name} does not accept the key. Check it in Settings, Brain."),
        402 => format!("{name} says there is no credit left, or a billing problem."),
        400 if body.contains("credit balance") => {
            format!("The {name} account has no credit left.")
        }
        403 => format!("{name} does not let this key use that model."),
        400 | 404 if body.contains("tool") => {
            "That model cannot use tools, so it cannot work here. Choose another.".into()
        }
        400 | 404 if body.contains("image") => {
            "That model cannot take pictures. Choose another.".into()
        }
        404 => format!("That model was not found at {name}."),
        413 => format!("The request was too big for {name}."),
        429 => format!("The limit at {name} is reached. Try again in a while."),
        500..=599 => format!("{name} is busy or down. Try again in a while."),
        _ => format!("{name} did not accept the request ({status})."),
    }
}

fn reply(server: &Server, body: &Value, give: &Sender<Got>) -> Result<Vec<Value>, String> {
    let agent = agent(server);
    let chat = server.talks == Talks::Chat;
    let body = if chat {
        chat::body(server, body).to_string()
    } else {
        body.to_string()
    };
    let send = || {
        let mut request = agent
            .post(&server.url)
            .header("content-type", "application/json");
        if !chat {
            request = request.header("anthropic-version", VERSION);
        }
        if let Some(session) = &server.session {
            request = request.header("CommandCode-Session-Id", session);
        }
        if let Some(key) = &server.key {
            request = if server.name == CLAUDE {
                request.header("x-api-key", &key.0)
            } else {
                request.header("authorization", format!("Bearer {}", key.0))
            };
        }
        request.send(body.as_str())
    };
    // Nothing has run yet, so a connection that breaks while starting may be
    // tried once more. Not after a time limit: that would double the wait.
    let response = match send() {
        Err(error) if !matches!(error, ureq::Error::Timeout(_)) => send(),
        first => first,
    }
    .map_err(|error| no_connection(server, &error))?;
    let status = response.status().as_u16();
    let mut body = response.into_body();
    if status != 200 {
        let mut text = Vec::new();
        let _ = body.as_reader().take(64 * 1024).read_to_end(&mut text);
        return Err(bad_status(server, status, &String::from_utf8_lossy(&text)));
    }
    let pieces = BufReader::new(body.into_reader());
    if chat {
        chat::read(pieces, give)
    } else {
        read(pieces, give)
    }
}

/// One part of the reply while it is still arriving.
struct Block {
    value: Map<String, Value>,
    /// The parts of a tool request, as text until it is complete.
    input: String,
}

impl Block {
    fn add(&mut self, name: &str, text: &str) {
        match self.value.get_mut(name) {
            Some(Value::String(old)) => old.push_str(text),
            _ => {
                self.value.insert(name.into(), text.into());
            }
        }
    }

    fn text(&self, name: &str) -> &str {
        self.value
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }
}

pub(super) const CUT_OFF: &str = "The answer stopped in the middle.";

fn read(mut from: impl BufRead, give: &Sender<Got>) -> Result<Vec<Value>, String> {
    let mut done: Vec<Value> = Vec::new();
    let mut open: Option<Block> = None;
    let mut stop = String::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        // Whole lines only, so a letter cut in two is put together again.
        let count = (&mut from)
            .take(LONGEST_LINE as u64)
            .read_until(b'\n', &mut line)
            .unwrap_or(0);
        if count == 0 || count == LONGEST_LINE {
            return Err(CUT_OFF.into());
        }
        let Some(data) = line.strip_prefix(b"data:") else {
            continue;
        };
        let Ok(event) = serde_json::from_slice::<Value>(data.trim_ascii()) else {
            return Err(CUT_OFF.into());
        };
        match event["type"].as_str().unwrap_or_default() {
            "content_block_start" => {
                let Value::Object(value) = event["content_block"].clone() else {
                    return Err(CUT_OFF.into());
                };
                let block = Block {
                    value,
                    input: String::new(),
                };
                if !block.text("text").is_empty() {
                    let _ = give.send(Got::Words(block.text("text").into()));
                }
                open = Some(block);
            }
            "content_block_delta" => {
                let Some(block) = &mut open else { continue };
                let delta = &event["delta"];
                let text = |name: &str| delta[name].as_str().unwrap_or_default();
                match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => {
                        block.add("text", text("text"));
                        // The receiver is gone: the user stopped it.
                        if give.send(Got::Words(text("text").into())).is_err() {
                            return Err(CUT_OFF.into());
                        }
                    }
                    "input_json_delta" => block.input.push_str(text("partial_json")),
                    "thinking_delta" => block.add("thinking", text("thinking")),
                    "signature_delta" => block.add("signature", text("signature")),
                    _ => {}
                }
            }
            "content_block_stop" => {
                let Some(block) = open.take() else { continue };
                if let Some(whole) = complete(block, give)? {
                    done.push(whole);
                }
            }
            "message_delta" => {
                if let Some(why) = event["delta"]["stop_reason"].as_str() {
                    stop = why.into();
                }
            }
            "message_stop" => {
                return match stop.as_str() {
                    "max_tokens" => Err("The answer was too long and was cut off.".into()),
                    "model_context_window_exceeded" => {
                        Err("This became too long for the brain. Ask again in fewer steps.".into())
                    }
                    "refusal" => Err("The brain declined this request.".into()),
                    _ if open.is_some() => Err(CUT_OFF.into()),
                    _ => Ok(done),
                };
            }
            "error" => {
                return Err(match event["error"]["type"].as_str() {
                    Some("overloaded_error") => "The brain is busy. Try again in a while.".into(),
                    Some("rate_limit_error") => {
                        "The brain's limit is reached. Try again in a while.".into()
                    }
                    _ => "The brain had an error in the middle of its answer.".into(),
                });
            }
            _ => {}
        }
    }
}

/// A part has fully arrived. Only now may a request in it be used.
fn complete(mut block: Block, give: &Sender<Got>) -> Result<Option<Value>, String> {
    match block.text("type") {
        // An empty part is not accepted back.
        "text" if block.text("text").is_empty() => return Ok(None),
        "tool_use" => {
            let text = block.input.trim();
            let input = if text.is_empty() {
                Ok(block.value.get("input").cloned().unwrap_or(json!({})))
            } else {
                match serde_json::from_str::<Value>(text) {
                    Ok(input @ Value::Object(_)) => Ok(input),
                    _ => Err("The request was not complete.".to_string()),
                }
            };
            let call = Got::Call {
                id: block.text("id").into(),
                name: block.text("name").into(),
                input: input.clone(),
            };
            block
                .value
                .insert("input".into(), input.unwrap_or(json!({})));
            if give.send(call).is_err() {
                return Err(CUT_OFF.into());
            }
        }
        _ => {}
    }
    Ok(Some(Value::Object(block.value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_cannot_be_printed() {
        let server = Server {
            name: CLAUDE,
            talks: Talks::Messages,
            extra: Value::Null,
            session: None,
            url: "https://example.com".into(),
            key: Secret::new(" sk-very-secret \n"),
            cloud: true,
            limit: Duration::from_secs(1),
        };
        assert!(!format!("{server:?}").contains("very"), "{server:?}");
        assert!(Secret::new("  ").is_none());
    }
}
