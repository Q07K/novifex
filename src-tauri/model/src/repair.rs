//! Small models often write tool calls that are almost right. This fixes what has only one sensible reading.

use serde_json::Value;

/// Returns arguments that parse as a JSON object, or the text as it was.
pub fn arguments(text: &str) -> String {
    let plain = text.trim();
    if plain.is_empty() {
        return "{}".into();
    }
    if is_object(plain) {
        return plain.to_string();
    }
    // Some servers wrap the object in a string.
    if let Ok(Value::String(inner)) = serde_json::from_str(plain)
        && is_object(&inner)
    {
        return inner;
    }
    let unfenced = plain
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let fixed = tidy(unfenced);
    if is_object(&fixed) {
        fixed
    } else {
        text.to_string()
    }
}

fn is_object(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v.is_object())
}

/// Raw line breaks inside strings, commas before a closing bracket, and brackets that were never closed.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut open = Vec::new();
    let (mut inside, mut escaped) = (false, false);
    for c in text.chars() {
        if inside {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => inside = false,
                '\n' => {
                    out.push_str("\\n");
                    continue;
                }
                '\r' => {
                    out.push_str("\\r");
                    continue;
                }
                '\t' => {
                    out.push_str("\\t");
                    continue;
                }
                _ => {}
            }
            out.push(c);
            continue;
        }
        match c {
            '"' => inside = true,
            '{' => open.push('}'),
            '[' => open.push(']'),
            '}' | ']' => {
                while out.ends_with(|c: char| c.is_whitespace() || c == ',') {
                    out.pop();
                }
                open.pop();
            }
            _ => {}
        }
        out.push(c);
    }
    // A string that was never closed may be missing half its text, so only brackets are closed.
    if !inside {
        out.extend(open.iter().rev());
    }
    out
}

/// Finds tool calls that a model wrote as text because the server did not recognise them.
/// Returns the text without them and the calls as (tool, arguments).
pub fn calls_in_text(text: &str, tools: &[String]) -> (String, Vec<(String, String)>) {
    let mut calls = Vec::new();
    let mut rest = String::new();
    let mut left = text;
    while let Some(start) = left.find("<tool_call>") {
        rest.push_str(&left[..start]);
        let inner = &left[start + "<tool_call>".len()..];
        let end = inner.find("</tool_call>");
        let body = &inner[..end.unwrap_or(inner.len())];
        match one_call(body, tools) {
            Some(call) => calls.push(call),
            None => rest.push_str(&left[start..start + "<tool_call>".len() + body.len()]),
        }
        left = end.map_or("", |end| &inner[end + "</tool_call>".len()..]);
    }
    rest.push_str(left);
    if calls.is_empty() {
        return (text.to_string(), calls);
    }
    (rest.trim().to_string(), calls)
}

fn one_call(body: &str, tools: &[String]) -> Option<(String, String)> {
    let known = |name: &str| tools.iter().any(|t| t == name);
    if let Ok(value) = serde_json::from_str::<Value>(&arguments(body)) {
        let name = value["name"].as_str()?;
        let arguments = match &value["arguments"] {
            Value::String(text) => arguments(text),
            Value::Null => "{}".into(),
            other => other.to_string(),
        };
        return known(name).then(|| (name.to_string(), arguments));
    }
    // <function=read><parameter=path>a.txt</parameter></function>
    let (name, mut left) = body.split_once("<function=")?.1.split_once('>')?;
    let mut object = serde_json::Map::new();
    while let Some((_, after)) = left.split_once("<parameter=") {
        let (key, after) = after.split_once('>')?;
        let (value, after) = after.split_once("</parameter>")?;
        let value = value.strip_prefix('\n').unwrap_or(value);
        let value = value.strip_suffix('\n').unwrap_or(value);
        // Numbers and lists come as text in this form. Text that only looks like a number stays harmless.
        let parsed = serde_json::from_str(value)
            .ok()
            .filter(|v: &Value| !v.is_string());
        object.insert(
            key.to_string(),
            parsed.unwrap_or_else(|| Value::String(value.to_string())),
        );
        left = after;
    }
    known(name).then(|| (name.to_string(), Value::Object(object).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixes_only_what_has_one_reading() {
        assert_eq!(arguments(""), "{}");
        assert_eq!(arguments(r#"{"a":1,}"#), r#"{"a":1}"#);
        assert_eq!(arguments("{\"a\":\"x\ny\"}"), "{\"a\":\"x\\ny\"}");
        assert_eq!(arguments(r#"{"a":[1,2"#), r#"{"a":[1,2]}"#);
        assert_eq!(arguments("```json\n{\"a\":1}\n```"), r#"{"a":1}"#);
        assert_eq!(arguments(r#""{\"a\":1}""#), r#"{"a":1}"#);
        // Half a text must not become a whole file.
        assert_eq!(
            arguments(r#"{"content":"half of"#),
            r#"{"content":"half of"#
        );
        assert_eq!(arguments("[1]"), "[1]");
    }

    #[test]
    fn finds_calls_written_as_text() {
        let tools = ["read".to_string()];
        let (text, calls) = calls_in_text(
            "Look.\n<tool_call>\n{\"name\":\"read\",\"arguments\":{\"path\":\"a\"}}\n</tool_call>",
            &tools,
        );
        assert_eq!(
            (text.as_str(), calls),
            ("Look.", vec![("read".into(), r#"{"path":"a"}"#.into())])
        );
        let (_, calls) = calls_in_text(
            "<tool_call><function=read><parameter=path>\na.txt\n</parameter><parameter=from>3</parameter></function></tool_call>",
            &tools,
        );
        assert_eq!(
            calls,
            [(
                "read".to_string(),
                r#"{"path":"a.txt","from":3}"#.to_string()
            )]
        );
        for plain in [
            "no calls",
            "<tool_call>{\"name\":\"rm\"}</tool_call>",
            "<tool_call>oops",
        ] {
            assert_eq!(calls_in_text(plain, &tools), (plain.to_string(), vec![]));
        }
    }
}
