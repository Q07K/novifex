//! Looking for model servers, and checking one the way real work uses it. The findings are for people who never set up
//! a server: what it means for the work, and what to change.

use crate::clock;
use crate::desk::Inner;
use crate::locked;
use crate::settings::{SAVED, Settings};
use crate::tools;
use novifex_model::{Delta, Error, Kind, Probe, Reply, Server, Stop, WEB_PAGE};
use novifex_model::{ask_once, find, probe, take_turn};
use novifex_rules::address::is_here;
use novifex_rules::context::{Message, Request, weigh};
use novifex_rules::record::Call;
use novifex_wire::model::{
    Answer as A, Command, Event as Told, Finding, Found, Level, Report, Step,
};
use novifex_wire::{Answer, Event};
use std::collections::{BTreeMap, HashMap};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where llama.cpp, LM Studio, Ollama and vLLM listen if nobody says otherwise.
const PORTS: [u16; 4] = [8080, 1234, 11434, 8000];
/// The first answer can take minutes, because some servers load the model only then.
const LOADING: Duration = Duration::from_secs(300);
const SILENCE: Duration = Duration::from_secs(120);
/// How many requests are tried at once.
const MANY: usize = 4;
/// How often a server is asked before the check believes what it saw only in the times. On a busy computer one answer
/// can look as if it came at once, but not every one.
const LOOKS: usize = 3;
/// Seconds for one token. No model on a computer of its own writes faster.
const FASTEST: f64 = 1.0 / 5000.0;
/// Tokens in a second. Below that, a task with many steps means long waits.
const SLOW: f64 = 10.0;
/// Chats in a window above this can get so long that a local model needs minutes to read them again.
const LARGE: u32 = 131_072;
const COUNT: &str = "Write the numbers from 1 to 40 with spaces between them. Write nothing else.";
const FILE: &str = "notes/plan.txt";

/// The running checks by address.
#[derive(Default)]
pub struct Running(Mutex<HashMap<String, Stop>>);

impl Running {
    /// Ends the check of this address. The next one can use the new stop.
    fn replace(&self, address: &str) -> Stop {
        let stop = Stop::default();
        let old = locked(&self.0).insert(address.into(), stop.clone());
        if let Some(old) = old {
            old.press();
        }
        stop
    }
}

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    let answer = match command {
        Command::Find => {
            let found = find(&PORTS, Duration::from_millis(800)).into_iter();
            A::Found(
                found
                    .map(|(address, probe)| Found {
                        address,
                        kind: probe.kind.name().into(),
                        models: probe.models,
                    })
                    .collect(),
            )
        }
        Command::Models { address, key } => {
            let server = server(desk, address, key, "");
            let found = probe(&server, &Stop::default()).map_err(|e| {
                let finding = trouble(&server, &e);
                [Some(finding.text), finding.fix]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ")
            })?;
            A::Models {
                models: found.models,
                window: found.window,
            }
        }
        Command::Check {
            address,
            key,
            model,
            quick,
            window,
        } => {
            let stop = if quick {
                Stop::default()
            } else {
                desk.checks.replace(&address)
            };
            let saved = Settings::of_person(&desk.home).server(Some(&address));
            let check = Check {
                desk,
                typed: window
                    .or(saved.and_then(|s| s.window))
                    .filter(|size| *size > 0),
                server: server(desk, address, key, &model),
                stop,
                quick,
                report: Report {
                    kind: Kind::Unknown.name().into(),
                    models: Vec::new(),
                    window: None,
                    at_once: None,
                    pictures: None,
                    efforts: None,
                    reads: None,
                    writes: None,
                    findings: Vec::new(),
                },
            };
            A::Report(check.run())
        }
        Command::Stop { address } => {
            desk.checks.replace(&address);
            return Ok(Answer::Nothing);
        }
    };
    Ok(Answer::Model(answer))
}

/// The server as chats would use it. A saved key is only ever sent to the address it was saved with. An empty key
/// means none, also if one is saved.
fn server(desk: &Inner, address: String, key: Option<String>, model: &str) -> Server {
    let saved = Settings::of_person(&desk.home).server(Some(&address));
    let mut settings = saved.unwrap_or_default();
    if let Some(key) = key.filter(|key| key != SAVED) {
        settings.key = Some(key);
    }
    settings.address = address;
    settings.connect(model, &desk.home)
}

/// What vLLM needs to read the tool calls of a model, by a part of the model's name. The first one that fits counts.
const PARSERS: [(&[&str], &str); 28] = [
    (
        &["deepseek-v3.1"],
        "deepseek_v31 --chat-template examples/tool_chat_template_deepseekv31.jinja",
    ),
    (
        &["deepseek-v3.2"],
        "deepseek_v32 --reasoning-parser deepseek_v3",
    ),
    (
        &["deepseek-v3"],
        "deepseek_v3 --chat-template examples/tool_chat_template_deepseekv3.jinja",
    ),
    (
        &["deepseek-v4.1"],
        "deepseek_v41 --reasoning-parser deepseek_v41",
    ),
    (
        &["deepseek-v4"],
        "deepseek_v4 --reasoning-parser deepseek_v4",
    ),
    (
        &["gemma-4"],
        "gemma4 --reasoning-parser gemma4 --chat-template examples/tool_chat_template_gemma4.jinja",
    ),
    (&["glm-4.5", "glm-4.6"], "glm45"),
    (&["glm-4.7", "glm-5"], "glm47 --reasoning-parser glm47"),
    (&["gpt-oss"], "openai"),
    (&["granite-3.1"], "granite"),
    (&["granite-4.0"], "granite4"),
    (&["granite-4.2"], "granite_toolcall_parser"),
    (&["hermes-2-pro", "hermes-2-theta", "hermes-3"], "hermes"),
    (&["kimi-k2"], "kimi_k2"),
    (&["kimi-k3"], "kimi_k3 --reasoning-parser kimi_k3"),
    (
        &["llama-3.1"],
        "llama3_json --chat-template examples/tool_chat_template_llama3.1_json.jinja",
    ),
    (
        &["llama-3.2"],
        "llama3_json --chat-template examples/tool_chat_template_llama3.2_json.jinja",
    ),
    (
        &["llama-4"],
        "llama4_pythonic --chat-template examples/tool_chat_template_llama4_pythonic.jinja",
    ),
    (
        &["minimax-m2"],
        "minimax_m2 --reasoning-parser minimax_m2_append_think",
    ),
    (&["mistral", "ministral", "magistral"], "mistral"),
    (&["olmo-3"], "olmo3"),
    (&["qwen2.5", "qwq"], "hermes"),
    (&["qwen3-coder"], "qwen3_xml"),
    (
        &["qwen3.5", "qwen3.6"],
        "qwen3_coder --reasoning-parser qwen3",
    ),
    // Not the later ones. They write their calls in another way.
    (
        &[
            "qwen3-0", "qwen3-1", "qwen3-2", "qwen3-3", "qwen3-4", "qwen3-8",
        ],
        "hermes",
    ),
    (&["qwen4"], "qwen4 --reasoning-parser qwen4"),
    (
        &["step-3.5", "step-3.7"],
        "step3p5 --reasoning-parser step3p5",
    ),
    (&["zaya1"], "zaya --reasoning-parser zaya"),
];

fn parser(model: &str) -> Option<&'static str> {
    let model = model.to_lowercase();
    let fits = |names: &[&str]| names.iter().any(|name| model.contains(name));
    let found = PARSERS.iter().find(|(names, _)| fits(names));
    found.map(|(_, parser)| *parser)
}

/// What the person can do. The names go to the screens, which translate by them.
///
/// The advice about servers is what their documentation said on 2026-12-25: docs.vllm.ai (Tool Calling, vllm serve),
/// qwen.readthedocs.io (Function Calling, for Qwen 3 in vLLM), the pages of Qwen 3.5 and 3.6 and of MiniMax M2 on
/// huggingface.co, the recipes of vLLM (Gemma 4), docs.sglang.io (Server Arguments), of llama.cpp
/// tools/server/README.md and docs/function-calling.md, of Ollama docs/context-length.mdx, and lmstudio.ai/docs.
const FIXES: [(&str, &str); 44] = [
    (
        "address",
        "An address looks like this: `http://127.0.0.1:8000/v1`",
    ),
    (
        "name",
        "Look for a typing mistake. The number of the computer works too, for example `http://192.168.0.5:8000/v1`",
    ),
    (
        "secure",
        "Servers in your own network usually need `http://` instead of `https://`.",
    ),
    (
        "start",
        "Start the server, or compare the port with the one that the server shows.",
    ),
    (
        "network",
        "Is the server running, and may other computers reach it? For llama.cpp, vLLM and SGLang that is `--host 0.0.0.0`, for Ollama `OLLAMA_HOST=0.0.0.0`, for LM Studio the switch \"Serve on Local Network\".",
    ),
    (
        "page",
        "Use the address of the model server itself, not the one of its chat page. It often has another port and ends in `/v1`.",
    ),
    (
        "again",
        "It may still be loading a model. Wait a moment and try again. If that does not help, start it again.",
    ),
    ("key", "Enter the key that the server was started with."),
    ("wait", "Wait a moment and try again."),
    (
        "compare",
        "Compare the address and the port with those that the server shows. Most addresses end in `/v1`.",
    ),
    ("log", "The window or log of the server says more."),
    (
        "pull",
        "Fetch one with `ollama pull` and the name of the model.",
    ),
    ("download", "Download a model in LM Studio first."),
    ("with_model", "Start the server with a model."),
    ("restart", "Try another model, or start the server again."),
    (
        "damaged",
        "If answers in chats make no sense either, the file of the model is damaged or does not fit the server. Try another model or another version of the file.",
    ),
    (
        "buffering",
        "If there is another program between Novifex and the server, turn off its buffering.",
    ),
    ("choose", "Choose another model from the list."),
    (
        "smaller",
        "The model may be too large for this computer. Try a smaller one, or start the server again.",
    ),
    (
        "streaming",
        "Look for a setting named \"streaming\" in the server, or use a newer version of it.",
    ),
    (
        "jinja",
        "Start llama.cpp with `--jinja`, and without `--no-jinja` and `--skip-chat-parsing`.",
    ),
    (
        "jinja_or_model",
        "Try a model that is made for tools or agents. If this one is, start llama.cpp without `--no-jinja`, or give it a chat template that knows tools with `--chat-template-file`.",
    ),
    (
        "vllm_parser",
        "Start vLLM with `--enable-auto-tool-choice --tool-call-parser {parser}`. The documentation names this for models of this kind.",
    ),
    (
        "vllm_template",
        "Start vLLM with `--enable-auto-tool-choice --tool-call-parser {parser}`. The documentation names this for models of this kind. The folder `examples` belongs to the source code of vLLM.",
    ),
    (
        "vllm_tools",
        "Start vLLM with `--enable-auto-tool-choice --tool-call-parser` and the parser for this model. The documentation of vLLM lists them under \"Tool Calling\". If the model is not there, its own page often names one.",
    ),
    (
        "sglang_tools",
        "Start SGLang with `--tool-call-parser auto`. It then finds the parser in the chat template of the model.",
    ),
    (
        "newer",
        "Use a newer version of the server, or another model.",
    ),
    (
        "larger",
        "A larger model, or a less compressed version of this one, does better.",
    ),
    (
        "think_less",
        "Turn its thinking down or off. Many models take `{\"chat_template_kwargs\": {\"enable_thinking\": false}}` as extra fields in the settings of the server.",
    ),
    (
        "tool_model",
        "Try a model that is made for tools or agents.",
    ),
    (
        "template",
        "The chat template of the model does not fit. Use a newer version of the server or another file of the model.",
    ),
    (
        "other_model",
        "Try another model. If others work, the chat template of this one does not fit the server.",
    ),
    (
        "swa",
        "Some models need `--swa-full` for this. It takes more memory.",
    ),
    ("prefix", "Start vLLM with `--enable-prefix-caching`."),
    (
        "graphics",
        "A smaller model is faster, above all one that fits completely into the memory of the graphics card.",
    ),
    (
        "llama_one",
        "Start llama.cpp with `-c 32768 -np 1`. Without `-np 1` the window may be shared between several chats.",
    ),
    ("llama_window", "Start llama.cpp with `-c 32768`."),
    ("vllm_window", "Start vLLM with `--max-model-len 32768`."),
    (
        "sglang_window",
        "Start SGLang with `--context-length 32768`.",
    ),
    (
        "ollama_window",
        "Raise the context length in the settings of the Ollama app, or start Ollama with `OLLAMA_CONTEXT_LENGTH=32768`. For agents, Ollama itself advises `64000`, if the memory of the graphics card is large enough.",
    ),
    (
        "studio_window",
        "In LM Studio, open My Models, click the gear of this model and set its context size to 32768. Then load it again.",
    ),
    (
        "any_window",
        "Start the server with a context of 32768 tokens.",
    ),
    (
        "enter_window",
        "Enter the size in the field \"Context size\" of this server.",
    ),
    ("less", "Use a smaller model, or a smaller window."),
];

/// Puts the values into the text, where `{name}` stands for a value. `fix` is a name in `FIXES` or empty.
fn finding(
    id: &str,
    level: Level,
    title: &str,
    text: &str,
    fix: &str,
    values: &[(&str, String)],
) -> Finding {
    // In one pass, so that a value with brackets stays as it is. Brackets around anything else are part of the text.
    let fill = |text: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            let value = values.iter().find_map(|(name, value)| {
                let end = after.strip_prefix(name)?.strip_prefix('}')?;
                Some((value.as_str(), end))
            });
            let (value, end) = value.unwrap_or(("{", after));
            out.push_str(value);
            rest = end;
        }
        out + rest
    };
    let known = FIXES.iter().find(|(name, _)| *name == fix);
    let (text, fixed) = (fill(text), known.map(|(_, text)| fill(text)));
    let mut values: BTreeMap<String, String> = values
        .iter()
        .map(|(name, value)| ((*name).into(), value.clone()))
        .collect();
    if known.is_some() {
        values.insert("fix".into(), fix.into());
    }
    Finding {
        id: id.into(),
        level,
        title: title.into(),
        text,
        fix: fixed,
        values,
    }
}

/// 32768 → "32,768"
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Why a server cannot be used at all.
fn trouble(server: &Server, error: &Error) -> Finding {
    let bad = |id: &str, text: &str, fix: &str, values: &[(&str, String)]| {
        finding(id, Level::Bad, "Connection", text, fix, values)
    };
    let address = &server.address;
    let place = address.split("://").nth(1).unwrap_or(address);
    let place = place.split('/').next().unwrap_or(place).to_string();
    match error {
        Error::Address(_) => bad(
            "reach.address",
            "This address cannot be used.",
            "address",
            &[],
        ),
        Error::Unknown(name) => bad(
            "reach.unknown",
            "No computer with the name {name} was found.",
            "name",
            &[("name", name.clone())],
        ),
        Error::Unreachable(_) if address.starts_with("https:") && listens(&place) => bad(
            "reach.secure",
            "Something is there, but no secure connection came about.",
            "secure",
            &[],
        ),
        Error::Unreachable(_) if is_here(&place) => bad(
            "reach.nobody",
            "Nobody answers at {place}.",
            "start",
            &[("place", place)],
        ),
        Error::Unreachable(_) => bad(
            "reach.away",
            "Nobody answers at {place}.",
            "network",
            &[("place", place)],
        ),
        Error::Broken(why) if why == WEB_PAGE => bad("reach.page", WEB_PAGE_TEXT, "page", &[]),
        Error::Broken(why) if why.starts_with("no word") => bad(
            "reach.silent",
            "The server took the call but said nothing for 10 seconds.",
            "again",
            &[],
        ),
        Error::Status {
            code: 401 | 403, ..
        } => {
            if server.key.as_ref().is_some_and(|k| !k.is_empty()) {
                bad(
                    "reach.badkey",
                    "The server does not accept this API key.",
                    "key",
                    &[],
                )
            } else {
                bad("reach.key", "The server wants an API key.", "key", &[])
            }
        }
        Error::Status { message, .. } if message == WEB_PAGE => {
            bad("reach.page", WEB_PAGE_TEXT, "page", &[])
        }
        Error::Status { code: 503, .. } => bad(
            "reach.loading",
            "The server is still loading its model.",
            "wait",
            &[],
        ),
        Error::Status {
            code: 404 | 405, ..
        } => bad(
            "reach.missing",
            "Something answers here, but it has no list of models.",
            "compare",
            &[],
        ),
        Error::Status { code, message } => bad(
            "reach.status",
            "The server answered with error {code}: {message}",
            "log",
            &[("code", code.to_string()), ("message", message.clone())],
        ),
        _ => bad(
            "reach.other",
            "Something answers here, but not the way a model server does.",
            "compare",
            &[],
        ),
    }
}

const WEB_PAGE_TEXT: &str = "There is a web page at this address, not a model server.";

fn listens(place: &str) -> bool {
    let port = |(host, port): (&str, &str)| Some((host.to_string(), port.parse().ok()?));
    let (host, port) = place
        .rsplit_once(':')
        .and_then(port)
        .unwrap_or((place.to_string(), 443));
    let host = host.trim_matches(['[', ']']);
    let addresses = novifex_model::look_up(host, port).into_iter().flatten();
    addresses
        .take(2)
        .any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok())
}

struct Check<'a> {
    desk: &'a Inner,
    /// The size of the window that the person entered.
    typed: Option<u32>,
    server: Server,
    stop: Stop,
    quick: bool,
    report: Report,
}

/// A reply and when it came, in seconds since the request.
struct Heard {
    reply: Reply,
    first: f64,
    last: f64,
    pieces: u32,
    /// Pieces that came at the same time count as one.
    moments: u32,
    /// The server itself read a tool call. Without this, it was found in the text.
    real_call: bool,
}

impl Heard {
    fn written(&self) -> u32 {
        match self.reply.written {
            0 => weigh(&self.reply.text) + weigh(&self.reply.thinking),
            told => told,
        }
    }

    /// Tokens in a second.
    fn speed(&self) -> f64 {
        f64::from(self.written().saturating_sub(1)) / (self.last - self.first)
    }

    /// Faster than any model writes. Something on the way held the answer back, or this program had to wait for the
    /// processor and then found everything there.
    fn came_at_once(&self) -> bool {
        self.moments < 3 || self.last - self.first < f64::from(self.written()) * FASTEST
    }
}

/// Reports are not finished when the person stops.
type Goes = Result<(), Stopped>;
struct Stopped;

impl Check<'_> {
    fn run(mut self) -> Report {
        let _ = self.steps();
        self.report
    }

    fn step(&self, step: Step) {
        if self.quick {
            return;
        }
        (self.desk.tell)(Event::Model(Told::Checking {
            address: self.server.address.clone(),
            step,
            findings: self.report.findings.clone(),
        }));
    }

    fn add(
        &mut self,
        id: &str,
        level: Level,
        title: &str,
        text: &str,
        fix: &str,
        values: &[(&str, String)],
    ) {
        self.report
            .findings
            .push(finding(id, level, title, text, fix, values));
    }

    fn take(&mut self, found: Probe) {
        self.report.kind = found.kind.name().into();
        self.report.models = found.models;
        self.report.window = found.window;
        self.report.at_once = found.at_once;
        self.report.pictures = found.pictures;
        self.report.efforts = found.efforts;
    }

    fn steps(&mut self) -> Goes {
        self.step(Step::Look);
        let mut found = match probe(&self.server, &self.stop) {
            Ok(found) => found,
            Err(Error::Stopped) => return Err(Stopped),
            Err(error) => {
                self.report.findings.push(trouble(&self.server, &error));
                return Ok(());
            }
        };
        self.take(found.clone());
        if found.models.is_empty() {
            let fix = match found.kind {
                Kind::Ollama => "pull",
                Kind::LmStudio => "download",
                _ => "with_model",
            };
            let text = "The server is there, but it has no model yet.";
            self.add("reach.empty", Level::Bad, "Connection", text, fix, &[]);
            return Ok(());
        }
        if found.window.is_some() {
            self.desk.learn(&self.server, &found);
        }
        if self.quick {
            return Ok(());
        }
        // Chats wait meanwhile. Their requests would spoil every number.
        let _turn = take_turn(&self.server, &self.stop, &mut || self.step(Step::Wait))
            .map_err(|_| Stopped)?;

        self.step(Step::Answer);
        if !self.answers()? {
            return Ok(());
        }
        if found.window.is_none() {
            // Now the model is loaded, and some servers tell more.
            found = probe(&self.server, &self.stop).unwrap_or(found);
            self.report.window = found.window;
        }
        if found.window.is_some() {
            self.desk.learn(&self.server, &found);
        }

        self.step(Step::Tools);
        let first = self.calls_a_tool()?;
        if let Some(first) = &first {
            self.step(Step::Result);
            self.reads_a_result(first)?;
        }
        self.window(&found);

        // If every answer comes at once, nobody can see which ones were written at the same time.
        let whole = self.report.findings.iter().any(|f| f.id == "answer.whole");
        if self.report.at_once.is_none() && !whole {
            self.step(Step::Many);
            self.report.at_once = Some(self.at_once()?);
        }
        if let Some(count) = self.report.at_once {
            self.many(count);
        }
        Ok(())
    }

    /// Sends one request and takes the times. An error of the server is the inner one.
    fn ask(
        &self,
        request: &Request,
        at_most: u32,
        patience: Duration,
    ) -> Result<Result<Heard, Error>, Stopped> {
        let since = Instant::now();
        let (mut first, mut last, mut pieces, mut real_call) = (None, 0.0, 0, false);
        let mut moments = 0;
        let reply = ask_once(
            &self.server,
            request,
            at_most,
            patience,
            &self.stop,
            &mut |delta| {
                let now = since.elapsed().as_secs_f64();
                moments += u32::from(first.is_none() || now - last > FASTEST);
                last = now;
                first.get_or_insert(now);
                pieces += 1;
                real_call |= matches!(delta, Delta::Tool(_));
            },
        );
        match reply {
            Err(Error::Stopped) => Err(Stopped),
            Err(error) => Ok(Err(error)),
            Ok(reply) => Ok(Ok(Heard {
                reply,
                first: first.unwrap_or(last),
                last,
                pieces,
                moments,
                real_call,
            })),
        }
    }

    /// Whether there is any use in going on.
    fn answers(&mut self) -> Result<bool, Stopped> {
        let mut heard = match self.ask(&says(COUNT), 200, LOADING)? {
            Ok(heard) => heard,
            Err(error) => {
                self.no_answer(&error);
                return Ok(false);
            }
        };
        // One or two pieces are what the server sent. Many pieces at the same time may be a busy computer.
        for _ in 1..LOOKS {
            if heard.pieces < 3 || !heard.came_at_once() {
                break;
            }
            let Ok(again) = self.ask(&says(COUNT), 200, SILENCE)? else {
                break;
            };
            heard = again;
        }
        let written = heard.written();
        let text = heard.reply.text.trim();
        if written == 0 {
            let text = "The model answered with nothing.";
            let fix = "restart";
            self.add("answer.empty", Level::Bad, "Answer", text, fix, &[]);
            return Ok(false);
        }
        let whole = written >= 20 && heard.came_at_once();
        // A model that thinks first may not have come to the numbers yet.
        let numbers: Vec<&str> = text.split_whitespace().collect();
        let odd = !text.is_empty()
            && !(1..=9).all(|n| numbers.iter().any(|w| w.trim_matches(',') == n.to_string()));
        if odd {
            let short: String = text.chars().take(80).collect();
            self.add(
                "answer.odd",
                Level::Warning,
                "Answer",
                "The model was asked to count and wrote this instead: \"{text}\"",
                "damaged",
                &[("text", short)],
            );
        } else if whole {
            self.add(
                "answer.whole",
                Level::Warning,
                "Answer",
                "The model answers, but the whole answer comes at once. You will see nothing while it writes.",
                "buffering",
                &[],
            );
        } else {
            let text = "The model answers, and its words arrive as it writes them.";
            self.add("answer.good", Level::Good, "Answer", text, "", &[]);
        }
        if !whole && written >= 10 && heard.last > heard.first {
            let mut writes = heard.speed();
            if writes < SLOW
                && let Ok(again) = self.ask(&says(COUNT), 48, SILENCE)?
                && !again.came_at_once()
            {
                writes = writes.max(again.speed());
            }
            self.report.writes = Some(writes);
        }
        Ok(true)
    }

    fn no_answer(&mut self, error: &Error) {
        let model = ("model", self.server.model.clone());
        match error {
            Error::Status { code: 404, .. } => self.add(
                "answer.gone",
                Level::Bad,
                "Answer",
                "The server does not know the model {model}.",
                "choose",
                &[model],
            ),
            Error::Status { code: 503, .. } => {
                self.report.findings.push(trouble(&self.server, error));
            }
            Error::Broken(why) if why.starts_with("no word") => self.add(
                "answer.silent",
                Level::Bad,
                "Answer",
                "The model said nothing for 5 minutes.",
                "smaller",
                &[],
            ),
            Error::Broken(why) if why.contains("without a reason") => self.add(
                "answer.stream",
                Level::Bad,
                "Answer",
                "The server does not send its answers piece by piece. Novifex needs that.",
                "streaming",
                &[],
            ),
            error => self.add(
                "answer.failed",
                Level::Bad,
                "Answer",
                "The server could not answer: {message}",
                "log",
                &[("message", error.to_string())],
            ),
        }
    }

    /// Asks for a file the way a chat would, with the same tools. Returns how long that took to read and what it was.
    fn calls_a_tool(&mut self) -> Result<Option<(Request, Heard)>, Stopped> {
        // Never the same twice, or a second check would find everything read already.
        let files: String = (1..=120)
            .map(|n| format!("src/part-{n:03}/main.txt\n"))
            .collect();
        let request = Request {
            system: format!(
                "Check {}. You are a coding agent. You work in a folder by calling tools.",
                clock::new_id()
            ),
            tools: tools::basic().iter().map(|t| t.tool()).collect(),
            messages: vec![Message::User(format!(
                "These files are in the folder:\n{files}{FILE}\n\nRead {FILE} and tell me the code word in it."
            ))],
        };
        let mut first: Option<Heard> = None;
        for again in [false, true] {
            let heard = match self.ask(&request, 1500, SILENCE)? {
                Ok(heard) => heard,
                Err(error) => {
                    self.no_tools(&error);
                    return Ok(None);
                }
            };
            let right = heard.reply.calls.iter().any(|(tool, arguments)| {
                let arguments: serde_json::Value =
                    serde_json::from_str(arguments).unwrap_or_default();
                let path = arguments["path"].as_str().unwrap_or("").replace('\\', "/");
                tool == "read" && path.ends_with(FILE)
            });
            let (real, cut) = (heard.real_call, heard.reply.cut);
            let called = !heard.reply.calls.is_empty();
            let first = first.get_or_insert(heard);
            if right && !real {
                let (fix, values) = self.tools_fix("jinja", "newer");
                self.add(
                    "tools.text",
                    Level::Warning,
                    "Tools",
                    "The model calls tools, but the server passes the calls on as ordinary text. Novifex can read them most of the time, not always.",
                    fix,
                    &values,
                );
            } else if right && again {
                self.add(
                    "tools.second",
                    Level::Warning,
                    "Tools",
                    "The model called a tool correctly only the second time. Expect it to go wrong now and then.",
                    "larger",
                    &[],
                );
            } else if right {
                let text = "The model calls tools correctly. It can read files, change them and run commands.";
                self.add("tools.good", Level::Good, "Tools", text, "", &[]);
            } else if !again {
                continue;
            } else if cut {
                self.add(
                    "tools.long",
                    Level::Bad,
                    "Tools",
                    "The model thought for so long that it never came to call a tool.",
                    "think_less",
                    &[],
                );
            } else if called {
                self.add(
                    "tools.wrong",
                    Level::Bad,
                    "Tools",
                    "The model calls tools, but wrongly. It was asked to read a file and did something else.",
                    "tool_model",
                    &[],
                );
            } else {
                let (fix, values) = self.tools_fix("jinja_or_model", "tool_model");
                self.add(
                    "tools.none",
                    Level::Bad,
                    "Tools",
                    "The model did not call a tool, it only wrote text. So it cannot read or change files.",
                    fix,
                    &values,
                );
            }
            let new = first.reply.prompt.saturating_sub(first.reply.cached);
            if new > 500 && first.first > 0.0 {
                self.report.reads = Some(f64::from(new) / first.first);
            }
            break;
        }
        self.speed();
        Ok(first.map(|heard| (request, heard)))
    }

    /// How to turn the tools on, by the program and the model.
    fn tools_fix(
        &self,
        llama: &'static str,
        other: &'static str,
    ) -> (&'static str, Vec<(&'static str, String)>) {
        let fix = match (self.report.kind.as_str(), parser(&self.server.model)) {
            ("llama.cpp", _) => llama,
            ("SGLang", _) => "sglang_tools",
            ("vLLM", Some(parser)) => {
                let fix = if parser.contains("examples/") {
                    "vllm_template"
                } else {
                    "vllm_parser"
                };
                return (fix, vec![("parser", parser.into())]);
            }
            ("vLLM", None) => "vllm_tools",
            _ => other,
        };
        (fix, Vec::new())
    }

    fn no_tools(&mut self, error: &Error) {
        let message = error.to_string();
        let (fix_vllm, mut values) = self.tools_fix("jinja", "vllm_tools");
        let low = message.to_lowercase();
        let (id, text, fix) = if low.contains("--jinja") {
            (
                "tools.jinja",
                "llama.cpp was started without support for tools. So the model cannot read or change files.",
                "jinja",
            )
        } else if low.contains("enable-auto-tool-choice") || low.contains("tool-call-parser") {
            (
                "tools.vllm",
                "vLLM was started without support for tools. So the model cannot read or change files.",
                fix_vllm,
            )
        } else if low.contains("does not support tools") {
            (
                "tools.unable",
                "This model cannot use tools. So it cannot read or change files.",
                "tool_model",
            )
        } else if matches!(error, Error::TooLong { .. }) {
            (
                "tools.space",
                "Even a short request with tools does not fit into the window of this server.",
                self.window_fix(),
            )
        } else {
            (
                "tools.failed",
                "The server cannot handle a request with tools: {message}",
                "log",
            )
        };
        values.push(("message", message));
        self.add(id, Level::Bad, "Tools", text, fix, &values);
    }

    /// The second request starts like the first one. A good server does not read that part again.
    fn reads_a_result(&mut self, (request, first): &(Request, Heard)) -> Goes {
        let id = clock::new_id();
        let word = format!("lantern-{}", &id[id.len() - 4..]);
        let mut request = request.clone();
        request.messages.push(Message::Model {
            text: String::new(),
            thinking: String::new(),
            calls: vec![Call {
                id: 1,
                tool: "read".into(),
                arguments: format!(r#"{{"path":"{FILE}"}}"#),
            }],
        });
        request.messages.push(Message::Result {
            call: 1,
            text: format!("Plan for this week\n- tidy up the notes\n- the code word is {word}\n"),
        });
        let second = match self.ask(&request, 1500, SILENCE)? {
            Ok(second) => second,
            Err(error) => {
                self.add(
                    "result.failed",
                    Level::Bad,
                    "Tool results",
                    "The server fails when it gets the result of a tool: {message}",
                    "template",
                    &[("message", error.to_string())],
                );
                return Ok(());
            }
        };
        if second.reply.text.to_lowercase().contains(&word) {
            let text = "The model reads the results of its tools and uses them.";
            self.add("result.good", Level::Good, "Tool results", text, "", &[]);
        } else if second.reply.cut {
            self.add(
                "result.long",
                Level::Warning,
                "Tool results",
                "The model thinks for very long before it answers. Every step of the work will take that time.",
                "think_less",
                &[],
            );
        } else {
            self.add(
                "result.missed",
                Level::Bad,
                "Tool results",
                "The model got the content of a file and could not say what is in it. It will lose track in real work.",
                "other_model",
                &[],
            );
        }
        let told = second.reply.cached > first.reply.prompt / 2 && second.reply.cached > 500;
        let quick = |heard: &Heard, all: f64| heard.pieces > 0 && heard.first <= all / 2.0;
        // Below that, the difference is too small to say anything.
        let clear = |all: f64| told || all >= 0.4;
        // How long it takes to read everything.
        let mut all = first.first;
        // A busy computer can make an answer late. So more steps of the same chat, only until their first word.
        request.messages.push(Message::Model {
            text: second.reply.text.clone(),
            thinking: String::new(),
            calls: Vec::new(),
        });
        let again = Message::User("Say the code word once more.".into());
        request.messages.push(again);
        let mut newest = second;
        for _ in 1..LOOKS {
            if told || !clear(all) || quick(&newest, all) {
                break;
            }
            let Ok(more) = self.ask(&request, 16, SILENCE)? else {
                return Ok(());
            };
            newest = more;
        }
        // The very first answer can be late too, and then every other one looks quick. So everything is read once more, with
        // a beginning that no server knows. No computer is so busy that this matters for a longer time.
        if !told && all < 5.0 && clear(all) && quick(&newest, all) {
            request.messages.truncate(1);
            request.system.insert_str(0, "Once more. ");
            if let Ok(fresh) = self.ask(&request, 16, SILENCE)?
                && fresh.pieces > 0
            {
                all = all.min(fresh.first);
            }
        }
        let (known, remembers) = (clear(all), told || quick(&newest, all));
        if known && remembers {
            self.add(
                "cache.good",
                Level::Good,
                "Memory of the server",
                "The server remembers what it has read. Each step reads only what is new.",
                "",
                &[],
            );
        } else if known {
            let fix = match self.report.kind.as_str() {
                "llama.cpp" => "swa",
                "vLLM" => "prefix",
                _ => "",
            };
            self.add(
                "cache.none",
                Level::Warning,
                "Memory of the server",
                "The server read the same beginning twice. In long chats every step waits for that again.",
                fix,
                &[],
            );
        }
        Ok(())
    }

    fn speed(&mut self) {
        let Some(writes) = self.report.writes else {
            return;
        };
        let round = |n: f64| match n {
            n if n < 10.0 => format!("{n:.1}"),
            n if n < 1000.0 => format!("{n:.0}"),
            n => grouped((n / 100.0).round() as u32 * 100),
        };
        let mut values = vec![("writes", round(writes))];
        let mut slow = writes < SLOW;
        // What it takes to read 10,000 tokens, about as much as three or four files.
        if let Some(reads) = self.report.reads {
            slow |= reads < 200.0;
            values.push(("reads", round(reads)));
            values.push(("wait", round(10_000.0 / reads)));
        }
        let known = self.report.reads.is_some();
        let (id, level, text) = match (slow, known) {
            (true, true) => (
                "speed.slow",
                Level::Warning,
                "Writes about {writes} and reads about {reads} tokens in a second. To read a few files takes about {wait} seconds, and a task has many such steps.",
            ),
            (true, false) => (
                "speed.slowly",
                Level::Warning,
                "Writes about {writes} tokens in a second. That makes for long waits, because a task has many steps.",
            ),
            (false, true) => (
                "speed.good",
                Level::Good,
                "Writes about {writes} and reads about {reads} tokens in a second.",
            ),
            (false, false) => (
                "speed.writes",
                Level::Good,
                "Writes about {writes} tokens in a second.",
            ),
        };
        let fix = if slow { "graphics" } else { "" };
        self.add(id, level, "Speed", text, fix, &values);
    }

    /// How to give the model more room, by the program.
    fn window_fix(&self) -> &'static str {
        match self.report.kind.as_str() {
            "llama.cpp" if self.report.at_once.is_some_and(|n| n > 1) => "llama_one",
            "llama.cpp" => "llama_window",
            "vLLM" => "vllm_window",
            "SGLang" => "sglang_window",
            "Ollama" => "ollama_window",
            "LM Studio" => "studio_window",
            _ => "any_window",
        }
    }

    fn window(&mut self, found: &Probe) {
        let fix = self.window_fix();
        if let (None, Some(typed)) = (found.window, self.typed) {
            self.add(
                "window.typed",
                Level::Good,
                "Window",
                "The server does not say how much the model can read at once. Novifex counts on the {window} tokens that you entered.",
                "",
                &[("window", grouped(typed))],
            );
            if typed >= 32_768 {
                return;
            }
        }
        let Some(window) = found.window.or(self.typed) else {
            self.add(
                "window.unknown",
                Level::Warning,
                "Window",
                "The server does not say how much the model can read at once. Novifex counts on 8,192 tokens, which is little.",
                "enter_window",
                &[],
            );
            return;
        };
        let values = [("window", grouped(window))];
        if window < 16_384 {
            self.add(
                "window.tiny",
                Level::Bad,
                "Window",
                "The model can read only {window} tokens at once. That is too little for real work: a few files, and it is full.",
                fix,
                &values,
            );
        } else if window < 32_768 {
            self.add(
                "window.small",
                Level::Warning,
                "Window",
                "The model can read {window} tokens at once. Small tasks work. In longer ones it has to shorten its notes often.",
                fix,
                &values,
            );
        } else if window > LARGE {
            self.add(
                "window.large",
                Level::Good,
                "Window",
                "The model can read {window} tokens at once, and Novifex can use all of them. A local model needs minutes to read a very long chat again, so older parts of a chat are shortened earlier. You can change from when on in the settings of the server.",
                "",
                &values,
            );
        } else {
            let text = "The model can read {window} tokens at once. That is enough for real work.";
            self.add("window.good", Level::Good, "Window", text, "", &values);
        }
        if let Some(outside) = found.outside.filter(|n| *n > 0) {
            self.add(
                "memory.split",
                Level::Warning,
                "Graphics card",
                "{part}% of the model does not fit into the memory of the graphics card. That makes it much slower.",
                "less",
                &[("part", outside.to_string())],
            );
        }
    }

    /// How many requests are answered at the same time. One after the other and all together are clear answers.
    /// Anything between may be a computer that is busy, so it has to come again.
    fn at_once(&self) -> Result<u32, Stopped> {
        let mut most = 1;
        for _ in 0..LOOKS {
            let (count, clear) = self.together()?;
            if clear && (count <= 1 || count == MANY as u32) {
                return Ok(count.max(1));
            }
            most = most.max(count);
        }
        Ok(most)
    }

    /// Sends a few requests at the same time and counts how many are answered at the same time. An answer that came at
    /// once says nothing about that, so then it is not clear.
    fn together(&self) -> Result<(u32, bool), Stopped> {
        let since = Instant::now();
        let request = says(COUNT);
        let heard: Vec<Result<Option<Heard>, Stopped>> = std::thread::scope(|scope| {
            let one = || {
                let start = since.elapsed().as_secs_f64();
                let heard = self.ask(&request, 48, SILENCE)?.ok();
                Ok(heard.map(|h| Heard {
                    first: start + h.first,
                    last: start + h.last,
                    ..h
                }))
            };
            let all: Vec<_> = (0..MANY).map(|_| scope.spawn(one)).collect();
            all.into_iter()
                .map(|t| t.join().unwrap_or(Ok(None)))
                .collect()
        });
        let heard = heard.into_iter().collect::<Result<Vec<_>, _>>()?;
        let heard: Vec<Heard> = heard.into_iter().flatten().collect();
        // The end of one answer and the start of the next can be seen in the wrong order.
        let during = |at: f64| {
            let goes_on = |h: &&Heard| h.first <= at && at + (h.last - h.first) / 10.0 <= h.last;
            heard.iter().filter(goes_on).count()
        };
        let count = heard.iter().map(|h| during(h.first)).max();
        let clear = !heard.iter().any(Heard::came_at_once);
        Ok((count.unwrap_or(1) as u32, clear))
    }

    fn many(&mut self, count: u32) {
        let values = [("count", count.to_string())];
        if count > 1 {
            self.add(
                "many.more",
                Level::Good,
                "Several chats",
                "The server can answer {count} requests at the same time. Novifex sends one after the other, which keeps each chat fast. You can change this in the settings.",
                "",
                &values,
            );
        } else {
            let text = "The server answers one request after the other. Several chats take turns.";
            self.add("many.one", Level::Good, "Several chats", text, "", &values);
        }
    }
}

fn says(text: &str) -> Request {
    Request {
        system: String::new(),
        tools: Vec::new(),
        messages: vec![Message::User(text.into())],
    }
}

#[cfg(test)]
mod tests;
