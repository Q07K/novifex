//! The design canvas inside the app, for chats with the tools of "canvas". The app runs these tools.

use super::{At, Does, Outcome, fit, text};
use crate::exec::{Folder, Place};
use crate::files::named_right;
use novifex_rules::context::{Message, Request, request};
use novifex_rules::policy::Touch;
use novifex_rules::record::{Chat, Tool};
use serde_json::{Value, json};

/// Comes with the first look at the canvas, because most chats never draw.
const HOW: &str = "\
[If you draw here:
- Everything stands in a frame, so begin with one.
- A design system is drawn as frames next to each other: the colours with their names and values, the text sizes, the \
spacing, and the components, such as buttons, fields and cards, as they really look.
- Draw 10 to 30 steps at a time, and look at the result before you go on.]";

pub fn tools() -> Vec<Box<dyn Does>> {
    vec![
        Box::new(Open),
        Box::new(Look),
        Box::new(Change),
        Box::new(Code),
    ]
}

struct Open;
struct Look;
struct Change;
struct Code;

fn place(arguments: &Value, folder: &Folder) -> Result<Place, String> {
    let place = folder.place(&text(arguments, "path")?)?;
    // The app only opens files of the folder it shows.
    if !place.inside {
        return Err(format!(
            "{} is outside the folder of this chat.",
            place.shown
        ));
    }
    named_right(&place)?;
    Ok(place)
}

fn shown(arguments: &Value) -> &str {
    arguments["path"].as_str().unwrap_or("the open design")
}

fn reads(arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
    if arguments["path"].is_null() {
        return Ok(vec![Touch::Nothing]);
    }
    Ok(vec![place(arguments, folder)?.read()])
}

fn writes(arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
    Ok(vec![place(arguments, folder)?.write()])
}

/// Hands the call to the app with exactly the folder and the file that the rules have judged.
fn in_app(tool: &str, mut arguments: Value, at: &mut At) -> Outcome {
    if !arguments["path"].is_null() {
        arguments["path"] = place(&arguments, at.folder)?.shown.into();
    }
    arguments["folder"] = at.folder.root().to_string_lossy().into();
    let answer = at.host.app(tool, &arguments)?;
    let part = fit(&answer, at.room.max(200));
    Ok(if part.len() < answer.len() {
        format!("{part}\n[The rest was cut. Ask for one smaller layer.]")
    } else {
        answer
    })
}

/// Adds how to draw, unless the model still sees it or cannot draw.
fn with_how(answer: String, chat: &Chat) -> String {
    let Request {
        tools, messages, ..
    } = request(chat);
    let told = |m: &Message| matches!(m, Message::Result { text, .. } if text.contains(HOW));
    if messages.iter().any(told) || !tools.iter().any(|t| t.name == "canvas_change") {
        return answer;
    }
    format!("{answer}\n\n{HOW}")
}

/// The steps of a change. Some models send the list as text.
fn steps(arguments: &Value) -> Result<Vec<Value>, String> {
    let list = match &arguments["steps"] {
        Value::Array(steps) => steps.clone(),
        Value::String(text) => serde_json::from_str(text)
            .map_err(|e| format!("The argument \"steps\" is not a list: {e}"))?,
        Value::Null => return Err("The argument \"steps\" is missing.".into()),
        one @ Value::Object(_) => vec![one.clone()],
        _ => return Err("The argument \"steps\" must be a list.".into()),
    };
    if list.is_empty() {
        return Err("The list of steps is empty.".into());
    }
    if let Some(n) = list.iter().position(|s| !s.is_object()) {
        return Err(format!(
            "Step {} must be an object such as {{\"do\": \"set\", \"id\": \"…\"}}.",
            n + 1
        ));
    }
    Ok(list)
}

impl Does for Open {
    fn tool(&self) -> Tool {
        Tool {
            name: "canvas_open".into(),
            description: "Show a design file (.fig) on the canvas. Starts a new one if there is no such file."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Open {} on the canvas", shown(arguments))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        if place(arguments, folder)?.full.exists() {
            reads(arguments, folder)
        } else {
            writes(arguments, folder)
        }
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let answer = in_app("canvas_open", json!({"path": arguments["path"]}), at)?;
        Ok(with_how(answer, at.chat))
    }
}

impl Does for Look {
    fn tool(&self) -> Tool {
        Tool {
            name: "canvas_look".into(),
            description: "Outline of the design on the canvas: id, type, name, x,y, size and colours of its layers. With id, only that layer in depth."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "id": {"type": "string"}}
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Look at {}", shown(arguments))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        reads(arguments, folder)
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let wanted = json!({"path": arguments["path"], "id": arguments["id"]});
        let answer = in_app("canvas_look", wanted, at)?;
        let whole = arguments["id"].as_str().unwrap_or_default().is_empty();
        Ok(if whole {
            with_how(answer, at.chat)
        } else {
            answer
        })
    }
}

impl Does for Change {
    fn tool(&self) -> Tool {
        let (word, number) = (json!({"type": "string"}), json!({"type": "number"}));
        let one_of = |words: &[&str]| json!({"type": "string", "enum": words});
        Tool {
            name: "canvas_change".into(),
            description: "Change the design in steps. Steps that work are kept if another one fails. A layer is named by its id, or by the name an earlier step gave it. x and y count from the frame the layer is in. Colours: #rrggbb or none."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": word,
                    "steps": {"type": "array", "items": {
                        "type": "object",
                        "properties": {
                            "do": one_of(&["add", "set", "delete", "move"]),
                            "type": one_of(&["frame", "text", "rectangle", "ellipse"]),
                            "id": {"type": "string", "description": "Layer to set, delete or move"},
                            "in": {"type": "string", "description": "Frame to add or move into"},
                            "name": word, "text": word,
                            "x": number, "y": number,
                            "width": {"type": ["number", "string"], "description": "Number, fill or fit"},
                            "height": {"type": ["number", "string"]},
                            "fill": word, "stroke": word, "stroke_width": number,
                            "radius": number, "opacity": number, "font_size": number, "font_weight": number,
                            "layout": one_of(&["row", "column", "none"]),
                            "gap": number, "padding": number,
                            "justify": one_of(&["start", "center", "end", "between"]),
                            "align": one_of(&["start", "center", "end", "stretch"])
                        },
                        "required": ["do"]
                    }}
                },
                "required": ["path", "steps"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let count = steps(arguments).map_or(0, |s| s.len());
        let word = if count == 1 { "step" } else { "steps" };
        format!("Change {} ({count} {word})", shown(arguments))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        steps(arguments)?;
        writes(arguments, folder)
    }

    fn detail(&self, arguments: &Value) -> String {
        let steps = steps(arguments).unwrap_or_default();
        let lines: Vec<String> = steps.iter().map(Value::to_string).collect();
        format!("{}\n\n{}", shown(arguments), lines.join("\n"))
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let wanted = json!({"path": arguments["path"], "steps": steps(arguments)?});
        let answer = in_app("canvas_change", wanted, at)?;
        // Whoever came here from a comment on a layer has not looked around before.
        Ok(with_how(answer, at.chat))
    }
}

impl Does for Code {
    fn tool(&self) -> Tool {
        Tool {
            name: "canvas_code".into(),
            description: "One layer of the design as HTML and CSS.".into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "id": {"type": "string"}},
                "required": ["id"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Read a layer of {} as code", shown(arguments))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        text(arguments, "id")?;
        reads(arguments, folder)
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let wanted = json!({"path": arguments["path"], "id": text(arguments, "id")?});
        in_app("canvas_code", wanted, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Desk;
    use crate::testing::{FakeModel, Say, Temp};
    use novifex_rules::context::weigh;
    use novifex_wire::chat::{Command as C, Event as E, Mode, Start, State, What};
    use novifex_wire::{Command, Event};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn write_of(path: &str) -> Vec<Touch> {
        vec![Touch::Write {
            path: path.into(),
            inside: true,
        }]
    }

    #[test]
    fn the_tools_stay_small() {
        let size = |t: &Tool| {
            weigh(&t.name) + weigh(&t.description) + weigh(&t.parameters.to_string()) + 8
        };
        let all: u32 = tools().iter().map(|t| size(&t.tool())).sum();
        assert!(all < 700, "{all} tokens");
    }

    #[test]
    fn a_change_says_which_file_it_writes() {
        let temp = Temp::new();
        temp.write("old.fig", "");
        let folder = Folder::open(temp.path()).unwrap();
        let steps = json!([{"do": "add", "type": "frame"}]);
        let full = temp.path().join("a/b.fig").to_string_lossy().to_string();
        for path in ["a/b.fig", "./a/../a/b.fig", &full] {
            let touched = Change.touches(&json!({"path": path, "steps": steps}), &folder);
            assert_eq!(touched.unwrap(), write_of("a/b.fig"), "{path}");
        }
        let open = |path: &str| Open.touches(&json!({"path": path}), &folder).unwrap();
        assert_eq!(open("new.fig"), write_of("new.fig"));
        assert!(matches!(open("old.fig")[..], [Touch::Read { .. }]));
        assert_eq!(Look.touches(&json!({}), &folder).unwrap(), [Touch::Nothing]);
    }

    #[test]
    fn calls_that_make_no_sense_never_reach_the_app() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        let steps = json!([{"do": "delete", "id": "1:2"}]);
        let wrong = [
            json!({"steps": steps}),
            json!({"path": "../a.fig", "steps": steps}),
            json!({"path": "a.html", "steps": steps}),
            json!({"path": "a.fig"}),
            json!({"path": "a.fig", "steps": []}),
            json!({"path": "a.fig", "steps": ["delete it"]}),
            json!({"path": "a.fig", "steps": "[{"}),
        ];
        for arguments in wrong {
            assert!(Change.touches(&arguments, &folder).is_err(), "{arguments}");
        }
        // As some models send it.
        let as_text = json!({"path": "a.fig", "steps": steps.to_string()});
        assert!(Change.touches(&as_text, &folder).is_ok());
        assert_eq!(Change.title(&as_text), "Change a.fig (1 step)");
    }

    type Asked = Vec<(String, Value)>;
    type Read = Vec<(bool, String)>;

    fn change() -> (&'static str, Value) {
        let step = json!({"do": "delete", "id": "1:2"});
        let change = json!({"path": "./a.fig", "folder": "/elsewhere", "steps": [step]});
        ("canvas_change", change)
    }

    /// What the app is asked to run and what the model reads, in a whole chat with these calls one after the other. The
    /// app can only show designs.
    fn chat(mode: Mode, calls: &[(&'static str, Value)]) -> (Asked, Read) {
        let (work, home) = (Temp::new(), Temp::new());
        let mut says: Vec<Say> = calls.iter().map(|c| Say::Calls(vec![c.clone()])).collect();
        says.push(Say::Text("Done."));
        let model = FakeModel::new(32768, says);
        let (send, events) = channel();
        let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
        let start = Start {
            folder: work.path().to_string_lossy().into(),
            text: "Remove it.".into(),
            server: Some(model.address.clone()),
            mode: Some(mode),
            with: vec!["canvas".into()],
            ..Start::default()
        };
        desk.order(Command::Chat(C::Start(start))).unwrap();
        let (mut asked, mut read) = (Vec::new(), Vec::new());
        loop {
            match events.recv_timeout(Duration::from_secs(20)).unwrap() {
                Event::Chat(E::AppTool {
                    ask,
                    tool,
                    arguments,
                    ..
                }) => {
                    let ok = tool != "canvas_change";
                    let text = if ok {
                        "a.fig, page \"Page 1\""
                    } else {
                        "Step 1 did not work: there is no layer 1:2."
                    };
                    asked.push((tool, serde_json::from_str(&arguments).unwrap()));
                    let text = text.into();
                    desk.order(Command::Chat(C::ToolDone {
                        ask,
                        ok,
                        text,
                        pictures: Vec::new(),
                    }))
                    .unwrap();
                }
                Event::Chat(E::Item { item, .. }) => {
                    if let What::Answered { ok, text, .. } = item.what {
                        read.push((ok, text));
                    }
                }
                Event::Chat(E::Card(card)) if card.state == State::Idle && !read.is_empty() => {
                    break;
                }
                _ => {}
            }
        }
        (asked, read)
    }

    #[test]
    fn the_app_changes_the_judged_file_and_the_model_reads_its_answer() {
        let (asked, read) = chat(Mode::All, &[change()]);
        assert_eq!(asked.len(), 1);
        let (tool, arguments) = &asked[0];
        assert_eq!(
            (tool.as_str(), &arguments["path"]),
            ("canvas_change", &json!("a.fig"))
        );
        assert_ne!(arguments["folder"], "/elsewhere");
        assert_eq!(arguments["steps"].as_array().unwrap().len(), 1);
        assert!(!read[0].0 && read[0].1.contains("no layer 1:2"), "{read:?}");
    }

    #[test]
    fn a_chat_that_only_looks_cannot_change_the_design() {
        let (asked, read) = chat(Mode::Look, &[change()]);
        assert!(asked.is_empty() && !read[0].0, "{read:?}");
    }

    #[test]
    fn how_to_draw_comes_once_and_only_to_those_who_can() {
        let calls = [
            ("canvas_look", json!({"id": "1:2"})),
            ("canvas_open", json!({"path": "a.fig"})),
            ("canvas_look", json!({})),
        ];
        let told = |mode| {
            let (_, read) = chat(mode, &calls);
            let told = read.iter().map(|(ok, text)| *ok && text.contains(HOW));
            told.collect::<Vec<_>>()
        };
        assert_eq!(told(Mode::All), [false, true, false]);
        assert_eq!(told(Mode::Look), [false, false, false]);
    }
}
