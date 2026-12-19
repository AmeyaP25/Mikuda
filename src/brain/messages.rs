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

use serde_json::{Map, Value, json};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

const VERSION: &str = "2026-10-21";
/// One line of a reply is never longer than this.
const LONGEST_LINE: usize = 4 * 1024 * 1024;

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

#[derive(Clone, Debug)]
pub struct Server {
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

fn agent(server: &Server) -> Agent {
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
fn no_connection(server: &Server, error: &ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "The brain took too long to answer.",
        _ if !server.cloud => "The local model stopped answering.",
        ureq::Error::Tls(_) | ureq::Error::NativeTls(_) => {
            "I could not make a safe connection to Claude."
        }
        _ => "I cannot reach Claude. Check the internet.",
    }
    .into()
}

fn bad_status(server: &Server, status: u16, body: &str) -> String {
    if !server.cloud {
        return if body.contains("context") {
            "This became too long for the local model. Ask again in fewer steps.".into()
        } else {
            format!("The local model gave an error ({status}).")
        };
    }
    match status {
        401 => "Claude does not accept the key. Check ANTHROPIC_API_KEY.",
        402 => "The Claude account has a billing problem.",
        400 if body.contains("credit balance") => "The Claude account has no credit left.",
        403 => "This key may not use that Claude model.",
        404 => "That Claude model was not found.",
        413 => "The request was too big for Claude.",
        429 => "The Claude limit is reached. Try again in a while.",
        500..=599 => "Claude is busy or down. Try again in a while.",
        _ => return format!("Claude did not accept the request ({status})."),
    }
    .into()
}

fn reply(server: &Server, body: &Value, give: &Sender<Got>) -> Result<Vec<Value>, String> {
    let agent = agent(server);
    let send = || {
        let mut request = agent
            .post(&server.url)
            .header("content-type", "application/json")
            .header("anthropic-version", VERSION);
        if let Some(key) = &server.key {
            request = request.header("x-api-key", &key.0);
        }
        request.send(body.to_string())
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
    read(BufReader::new(body.into_reader()), give)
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

const CUT_OFF: &str = "The answer stopped in the middle.";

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
                    Some("overloaded_error") => "Claude is busy. Try again in a while.".into(),
                    Some("rate_limit_error") => {
                        "The Claude limit is reached. Try again in a while.".into()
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
            url: "https://example.com".into(),
            key: Secret::new(" sk-very-secret \n"),
            cloud: true,
            limit: Duration::from_secs(1),
        };
        assert!(!format!("{server:?}").contains("very"), "{server:?}");
        assert!(Secret::new("  ").is_none());
    }
}
