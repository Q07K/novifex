//! Looks at a server before any work starts: is it there, which program is it, which models, how large is the window.

use crate::chat::refusal;
use crate::http::{Call, send};
use crate::{Error, Server, Stop};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpStream};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);
/// The reason in `Error::Broken` and `Error::Status` when an ordinary web page answers.
pub const WEB_PAGE: &str = "a web page answered";

/// The program behind an address. They need different settings to work well.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    LlamaCpp,
    LmStudio,
    Ollama,
    Sglang,
    Vllm,
    #[default]
    Unknown,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::LlamaCpp => "llama.cpp",
            Self::LmStudio => "LM Studio",
            Self::Ollama => "Ollama",
            Self::Sglang => "SGLang",
            Self::Vllm => "vLLM",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    pub kind: Kind,
    /// Loaded models come first, if the server tells.
    pub models: Vec<String>,
    /// The context window for the chosen model, if the server tells.
    pub window: Option<u32>,
    /// How many requests it works on at once, if it tells.
    pub at_once: Option<u32>,
    /// Whether the chosen model reads pictures, if the server tells.
    pub pictures: Option<bool>,
    /// Whether the chosen model can be told how much to think, if the server tells.
    pub efforts: Option<bool>,
    /// Percent of the model that did not fit into the memory of the graphics card, if the server tells.
    pub outside: Option<u32>,
    /// The version of the program, if it tells.
    pub version: Option<String>,
    /// How the model was made smaller, for example "Q4_K_M": what the server says, or else the name of the model.
    pub quant: Option<String>,
}

pub fn probe(server: &Server, stop: &Stop) -> Result<Probe, Error> {
    look(server, PATIENCE, stop)
}

/// Looks for servers on these ports of this computer, all at the same time. Returns within `limit`, whatever they do.
/// A server that wants a key is found without models.
pub fn find(ports: &[u16], limit: Duration) -> Vec<(String, Probe)> {
    let end = Instant::now() + limit;
    let stop = Stop::default();
    let (tell, heard) = channel();
    // Windows takes two seconds to say that nobody listens on a port. Nobody waits for these threads.
    let hosts: [IpAddr; 2] = [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()];
    for (place, port) in ports.iter().enumerate() {
        for (second, host) in hosts.into_iter().enumerate() {
            let (tell, stop, port) = (tell.clone(), stop.clone(), *port);
            std::thread::spawn(move || {
                let to = (host, port).into();
                if TcpStream::connect_timeout(&to, limit / 2).is_err() {
                    return;
                }
                let server = Server {
                    address: format!("http://{to}/v1"),
                    ..Server::default()
                };
                let found = match look(&server, limit, &stop) {
                    Ok(probe) => probe,
                    Err(Error::Status { code: 401, message }) if message != WEB_PAGE => {
                        Probe::default()
                    }
                    Err(_) => return,
                };
                let _ = tell.send((place, second, server.address, found));
            });
        }
    }
    drop(tell);
    let mut all = Vec::new();
    while let Ok(found) = heard.recv_timeout(end.saturating_duration_since(Instant::now())) {
        all.push(found);
    }
    stop.press();
    all.sort_by_key(|(place, second, ..)| (*place, *second));
    // Most servers that listen on both addresses are one and the same.
    all.dedup_by_key(|(place, ..)| *place);
    all.into_iter().map(|(.., at, probe)| (at, probe)).collect()
}

fn look(server: &Server, patience: Duration, stop: &Stop) -> Result<Probe, Error> {
    let base = server.address.trim_end_matches('/');
    let root = base.trim_end_matches("/v1");
    let ask = |url: &str, json| ask(url, json, server.key.as_deref(), patience, stop);
    let get = |url: &str| ask(url, None);
    let list = get(&format!("{base}/models"))?;
    let entries = [&list["data"], &list["models"], &list]
        .into_iter()
        .find_map(Value::as_array)
        .ok_or_else(|| Error::Broken("the answer is not a list of models".into()))?;
    let name = |m: &Value| {
        m["id"]
            .as_str()
            .or_else(|| m["name"].as_str())
            .map(str::to_string)
    };
    let chosen = entries
        .iter()
        .find(|m| name(m).as_deref() == Some(&server.model))
        .or_else(|| entries.first());
    let mut probe = Probe {
        models: entries.iter().filter_map(name).collect(),
        window: chosen.and_then(window_in),
        // What another model reads says nothing about this one.
        pictures: chosen
            .filter(|m| entries.len() == 1 || name(m).as_deref() == Some(&server.model))
            .and_then(pictures_in),
        quant: quant_in(&server.model),
        ..Probe::default()
    };
    let maker = chosen.and_then(|m| m["owned_by"].as_str());
    if let Some(kind) = match maker {
        Some("vllm") => Some(Kind::Vllm),
        Some("sglang") => Some(Kind::Sglang),
        _ => None,
    } {
        probe.kind = kind;
        if kind == Kind::Vllm {
            probe.version = text(&get(&format!("{root}/version")).unwrap_or_default()["version"]);
            // The name can be one that the person gave it. This is what was loaded.
            let loaded = chosen.and_then(|m| quant_in(m["root"].as_str()?));
            probe.quant = loaded.or(probe.quant);
        }
        return Ok(probe);
    }
    let props = get(&format!("{root}/props")).unwrap_or_default();
    if props["default_generation_settings"].is_object() {
        probe.kind = Kind::LlamaCpp;
        // What it really runs with can be smaller than what the model was trained for.
        probe.window = number(&props["default_generation_settings"]["n_ctx"]).or(probe.window);
        probe.at_once = number(&props["total_slots"]);
        probe.pictures = props["modalities"]["vision"].as_bool().or(probe.pictures);
        // The text that makes a prompt out of a chat. What it does not name never reaches the model.
        let template = props["chat_template"].as_str();
        probe.efforts = template.map(|t| t.contains("reasoning_effort"));
        probe.version = text(&props["build_info"]);
        let loaded = props["model_path"].as_str().and_then(quant_in);
        probe.quant = loaded.or(probe.quant);
        return Ok(probe);
    }
    if probe.window.is_some() {
        return Ok(probe);
    }
    // Ollama tells the window of a model only while it is loaded.
    if let Some(running) = get(&format!("{root}/api/ps")).unwrap_or_default()["models"].as_array() {
        probe.kind = Kind::Ollama;
        probe.version = text(&get(&format!("{root}/api/version")).unwrap_or_default()["version"]);
        if let Some(model) = running.iter().find(|m| m["name"] == server.model.as_str()) {
            probe.quant = text(&model["details"]["quantization_level"]).or(probe.quant);
            probe.window = number(&model["context_length"]);
            probe.outside = model["size"].as_u64().filter(|s| *s > 0).and_then(|size| {
                let inside = model["size_vram"].as_u64()?.min(size);
                Some(((size - inside) * 100 / size) as u32)
            });
        }
        let model = json!({ "model": server.model }).to_string();
        let about = ask(&format!("{root}/api/show"), Some(&model)).unwrap_or_default();
        probe.pictures = about["capabilities"]
            .as_array()
            .map(|can| can.iter().any(|one| one == "vision"));
        return Ok(probe);
    }
    let own = get(&format!("{root}/api/v0/models")).unwrap_or_default();
    if let Some(all) = own["data"].as_array().filter(|a| {
        a.iter()
            .any(|m| m["state"].is_string() && m["max_context_length"].is_u64())
    }) {
        probe.kind = Kind::LmStudio;
        let entry = |id: &str| all.iter().find(|m| m["id"] == id);
        let loaded = |id: &str| entry(id).is_some_and(|m| m["state"] == "loaded");
        probe
            .models
            .retain(|id| entry(id).is_none_or(|m| m["type"] != "embeddings"));
        probe.models.sort_by_key(|id| !loaded(id));
        let chosen = entry(&server.model);
        probe.window = chosen.and_then(|m| number(&m["loaded_context_length"]));
        probe.pictures = chosen.and_then(|m| Some(m["type"].as_str()? == "vlm"));
        probe.quant = chosen
            .and_then(|m| text(&m["quantization"]))
            .or(probe.quant);
    }
    Ok(probe)
}

fn ask(
    url: &str,
    json: Option<&str>,
    key: Option<&str>,
    patience: Duration,
    stop: &Stop,
) -> Result<Value, Error> {
    let mut answer = send(
        &Call {
            url,
            key,
            json,
            patience,
        },
        stop,
    )?;
    let text = answer.text(stop)?;
    let page = text.trim_start().starts_with('<');
    let json = serde_json::from_str(&text);
    match (answer.status, json) {
        (200, Ok(value)) => Ok(value),
        (200, Err(_)) if page => Err(Error::Broken(WEB_PAGE.into())),
        (200, Err(_)) => Err(Error::Broken("the answer is not JSON".into())),
        (code, _) if page => Err(Error::Status {
            code,
            message: WEB_PAGE.into(),
        }),
        (code, json) => Err(refusal(code, &json.unwrap_or(Value::String(text)))),
    }
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64().map(|n| n as u32).filter(|n| *n > 0)
}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.chars().take(60).collect())
}

/// Finds "Q4_K_M", "FP8" or "GPTQ Int4" in the name of a model or of its file.
fn quant_in(name: &str) -> Option<String> {
    let known = |part: &&str| {
        let part = part.to_ascii_uppercase();
        let gguf = part.trim_start_matches('I').strip_prefix('Q');
        gguf.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            || part
                .strip_suffix("BIT")
                .is_some_and(|n| n.parse::<u8>().is_ok())
            || [
                "F16", "BF16", "FP16", "F32", "FP8", "FP4", "NF4", "MXFP4", "NVFP4", "AWQ", "GPTQ",
                "INT4", "INT8", "W4A16", "W8A8", "W8A16",
            ]
            .contains(&part.as_str())
    };
    let file = name.rsplit(['/', '\\']).next()?;
    let parts: Vec<&str> = file
        .split(['-', '.', ':', '@', ' '])
        .filter(known)
        .collect();
    (!parts.is_empty()).then(|| parts.join(" ").to_ascii_uppercase())
}

/// Servers name this differently: vLLM, llama.cpp, LM Studio, OpenRouter.
fn window_in(model: &Value) -> Option<u32> {
    let places = [
        &model["max_model_len"],
        &model["meta"]["n_ctx"],
        &model["loaded_context_length"],
        &model["context_length"],
        &model["context_window"],
        &model["n_ctx"],
    ];
    places.into_iter().find_map(number)
}

/// What a model reads: "text", "image" and more. Servers put the list in different places.
fn pictures_in(model: &Value) -> Option<bool> {
    let places = [
        &model["architecture"]["input_modalities"],
        &model["input_modalities"],
        &model["modalities"],
    ];
    let kinds = places.into_iter().find_map(Value::as_array)?;
    Some(kinds.iter().any(|kind| kind == "image"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Answers a path with a status and a text, and everything else with 404.
    fn serve(pages: Vec<(&'static str, u16, String)>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut tcp in listener.incoming().flatten() {
                let mut lines = BufReader::new(tcp.try_clone().unwrap()).lines();
                let Some(Ok(first)) = lines.next() else {
                    continue;
                };
                lines
                    .map_while(Result::ok)
                    .take_while(|l| !l.is_empty())
                    .count();
                let path = first.split(' ').nth(1).unwrap_or_default();
                let (status, text) = pages
                    .iter()
                    .find(|(p, ..)| *p == path)
                    .map_or((404, "{}"), |(_, status, text)| (*status, text));
                let _ = write!(
                    tcp,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        port
    }

    fn look_at(port: u16, model: &str) -> Result<Probe, Error> {
        let server = Server {
            address: format!("http://127.0.0.1:{port}/v1"),
            model: model.into(),
            ..Server::default()
        };
        probe(&server, &Stop::default())
    }

    #[test]
    fn finds_the_window_of_each_server() {
        assert_eq!(window_in(&json!({"max_model_len": 40960})), Some(40960));
        assert_eq!(
            window_in(&json!({"meta": {"n_ctx": 8192, "n_ctx_train": 262144}})),
            Some(8192)
        );
        assert_eq!(window_in(&json!({"id": "a"})), None);
    }

    #[test]
    fn knows_the_servers_apart() {
        let list = |owner: &str| {
            json!({"data": [{"id": "a", "owned_by": owner}, {"id": "b", "owned_by": owner}]})
                .to_string()
        };
        let vllm = json!({"data": [{"id": "a", "owned_by": "vllm", "max_model_len": 32768, "root": "maker/Large-32B-AWQ"}]});
        let vllm = serve(vec![
            ("/v1/models", 200, vllm.to_string()),
            ("/version", 200, r#"{"version": "0.9.1"}"#.into()),
        ]);
        let found = look_at(vllm, "a").unwrap();
        assert_eq!((found.kind, found.window), (Kind::Vllm, Some(32768)));
        assert_eq!(told(&found), (Some("0.9.1"), Some("AWQ")));

        let props = json!({"default_generation_settings": {"n_ctx": 8192}, "total_slots": 4,
            "build_info": "b6000-abc", "chat_template": "{{ reasoning_effort }}", "model_path": "C:\\models\\Large-32B-UD-Q4_K_XL.gguf"});
        let llama = serve(vec![
            ("/v1/models", 200, list("llamacpp")),
            ("/props", 200, props.to_string()),
        ]);
        let found = look_at(llama, "a").unwrap();
        assert_eq!(
            (found.kind, found.window, found.at_once),
            (Kind::LlamaCpp, Some(8192), Some(4))
        );
        assert_eq!(told(&found), (Some("b6000-abc"), Some("Q4_K_XL")));
        assert_eq!(found.efforts, Some(true));

        let running = json!({"models": [{"name": "b", "size": 100, "size_vram": 60, "context_length": 4096, "details": {"quantization_level": "Q8_0"}}]});
        let ollama = serve(vec![
            ("/v1/models", 200, list("library")),
            ("/api/version", 200, r#"{"version": "0.12.3"}"#.into()),
            ("/api/ps", 200, running.to_string()),
        ]);
        let found = look_at(ollama, "b").unwrap();
        assert_eq!(
            (found.kind, found.window, found.outside),
            (Kind::Ollama, Some(4096), Some(40))
        );
        assert_eq!(told(&found), (Some("0.12.3"), Some("Q8_0")));
        assert_eq!(look_at(ollama, "a").unwrap().window, None);

        let own = json!({"data": [
            {"id": "a", "type": "embeddings", "state": "not-loaded", "max_context_length": 512},
            {"id": "b", "type": "llm", "state": "loaded", "max_context_length": 262144, "loaded_context_length": 4096, "quantization": "4bit"},
        ]});
        let studio = serve(vec![
            ("/v1/models", 200, list("x")),
            ("/api/v0/models", 200, own.to_string()),
        ]);
        let found = look_at(studio, "b").unwrap();
        assert_eq!(told(&found), (None, Some("4bit")));
        assert_eq!(
            (found.kind, found.window, found.models, found.pictures),
            (Kind::LmStudio, Some(4096), vec!["b".into()], Some(false))
        );
    }

    fn told(probe: &Probe) -> (Option<&str>, Option<&str>) {
        (probe.version.as_deref(), probe.quant.as_deref())
    }

    #[test]
    fn a_name_can_say_how_the_model_was_made_smaller() {
        for (name, quant) in [
            ("maker/Qwen3-30B-A3B-GPTQ-Int4", "GPTQ INT4"),
            ("small-8b.i1-IQ3_XS.gguf", "IQ3_XS"),
            ("small:8b-instruct-q4_k_m", "Q4_K_M"),
            ("mlx/small-8b-4bit", "4BIT"),
            ("small-8b-FP8", "FP8"),
        ] {
            assert_eq!(quant_in(name).as_deref(), Some(quant), "{name}");
        }
        for name in [
            "Qwen3-30B-A3B-Instruct-2507",
            "Q4_K_M/small-8b",
            "gpt-oss-20b",
            "",
        ] {
            assert_eq!(quant_in(name), None, "{name}");
        }
    }

    #[test]
    fn hears_whether_a_model_reads_pictures() {
        let list = |more: Value| {
            let mut model = json!({"id": "a", "max_model_len": 4096});
            model
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            json!({ "data": [model] }).to_string()
        };
        let of = |pages| look_at(serve(pages), "a").unwrap().pictures;
        let reads = |kinds: Value| {
            let more = json!({"architecture": {"input_modalities": kinds}});
            of(vec![("/v1/models", 200, list(more))])
        };
        assert_eq!(reads(json!(["text", "image"])), Some(true));
        assert_eq!(reads(json!(["text"])), Some(false));
        assert_eq!(reads(Value::Null), None);
        let llama = |more: Value| {
            let mut props = json!({"default_generation_settings": {"n_ctx": 8192}});
            props
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            of(vec![
                ("/v1/models", 200, list(json!({}))),
                ("/props", 200, props.to_string()),
            ])
        };
        assert_eq!(llama(json!({"modalities": {"vision": true}})), Some(true));
        assert_eq!(llama(json!({"modalities": {"vision": false}})), Some(false));
        assert_eq!(llama(json!({})), None);

        // What the list says of another model says nothing about this one.
        let two = json!({"data": [
            {"id": "b", "architecture": {"input_modalities": ["text"]}},
            {"id": "c", "architecture": {"input_modalities": ["text", "image"]}},
        ]});
        assert_eq!(of(vec![("/v1/models", 200, two.to_string())]), None);

        let ollama = |can: Value| {
            of(vec![
                (
                    "/v1/models",
                    200,
                    json!({"data": [{"id": "a"}]}).to_string(),
                ),
                ("/api/ps", 200, json!({"models": []}).to_string()),
                ("/api/show", 200, can.to_string()),
            ])
        };
        let can = |all: Value| json!({ "capabilities": all });
        assert_eq!(ollama(can(json!(["completion", "vision"]))), Some(true));
        assert_eq!(ollama(can(json!(["completion"]))), Some(false));
        assert_eq!(ollama(json!({})), None);
    }

    #[test]
    fn says_what_is_there_instead_of_a_model_server() {
        let page = |status| {
            let port = serve(vec![(
                "/v1/models",
                status,
                "\n<!doctype html><p>Hi".into(),
            )]);
            look_at(port, "").unwrap_err()
        };
        assert_eq!(page(200), Error::Broken(WEB_PAGE.into()));
        assert_eq!(
            page(404),
            Error::Status {
                code: 404,
                message: WEB_PAGE.into()
            }
        );
        let other = serve(vec![(
            "/v1/models",
            200,
            r#"{"error": "Unexpected endpoint"}"#.into(),
        )]);
        assert!(matches!(look_at(other, ""), Err(Error::Broken(_))));
    }

    #[test]
    fn a_search_ends_in_time_and_shows_only_model_servers() {
        let models = json!({"data": [{"id": "m"}]}).to_string();
        let good = serve(vec![("/v1/models", 200, models)]);
        let locked = serve(vec![(
            "/v1/models",
            401,
            r#"{"error": "Unauthorized"}"#.into(),
        )]);
        let page = serve(vec![("/v1/models", 401, "<html>Sign in</html>".into())]);
        // Takes the connection and never says a word.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut ports = vec![silent.local_addr().unwrap().port(), locked, page, good];
        // Nobody listens on these.
        for _ in 0..3 {
            let free = TcpListener::bind("127.0.0.1:0").unwrap();
            ports.push(free.local_addr().unwrap().port());
        }
        let since = Instant::now();
        let found = find(&ports, Duration::from_millis(700));
        assert!(
            since.elapsed() < Duration::from_secs(1),
            "{:?}",
            since.elapsed()
        );
        let found: Vec<(String, usize)> = found
            .into_iter()
            .map(|(at, p)| (at, p.models.len()))
            .collect();
        let at = |port: u16| format!("http://127.0.0.1:{port}/v1");
        assert_eq!(found, [(at(locked), 0), (at(good), 1)]);
    }
}
