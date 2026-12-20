use serde::{Deserialize, Serialize};

/// Разобранная команда из URL deskpilot://.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[allow(dead_code)]
pub struct AppCommand {
    pub kind: CommandKind,
    pub payload: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code)]
pub enum CommandKind {
    OpenPalette,
    Search,
    CopyPath,
    Organize,
}

impl AppCommand {
    #[allow(dead_code)]
    pub const URL_PREFIX: &'static str = "deskpilot://";

    /// Разбирает URL вида deskpilot://, deskpilot://search?q=…, deskpilot://copy?path=…,
    /// deskpilot://organize?path=… . Незнакомые формы дают OpenPalette.
    #[allow(dead_code)]
    pub fn try_parse_url(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if !trimmed.to_lowercase().starts_with(Self::URL_PREFIX) {
            return None;
        }

        let rest = trimmed[Self::URL_PREFIX.len()..].trim_start_matches('/');
        if rest.is_empty() || rest.starts_with('?') {
            return Some(Self { kind: CommandKind::OpenPalette, payload: None });
        }

        let (command, query) = match rest.split_once('?') {
            Some((c, q)) => (c, q),
            None => (rest, ""),
        };

        let params = parse_query(query);

        match command.to_lowercase().as_str() {
            "search" => Some(Self {
                kind: CommandKind::Search,
                payload: params.get("q").cloned(),
            }),
            "copy" => Some(Self {
                kind: CommandKind::CopyPath,
                payload: params.get("path").cloned(),
            }),
            "organize" => Some(Self {
                kind: CommandKind::Organize,
                payload: params.get("path").cloned(),
            }),
            _ => Some(Self { kind: CommandKind::OpenPalette, payload: None }),
        }
    }
}

#[allow(dead_code)]
fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    if query.is_empty() {
        return map;
    }

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(url_decode(k), url_decode(v));
        }
    }
    map
}

/// Простое URL-декодирование (%XX и +).
#[allow(dead_code)]
pub fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());

    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() + 1 && i + 2 < bytes.len() + 1 => {
                let hex = &input[i + 1..(i + 3).min(input.len())];
                if hex.len() == 2 {
                    if let Ok(v) = u8::from_str_radix(hex, 16) {
                        result.push(v);
                        i += 3;
                        continue;
                    }
                }
                result.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                result.push(b' ');
                i += 1;
            }
            other => {
                result.push(other);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&result).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_url_opens_palette() {
        let cmd = AppCommand::try_parse_url("deskpilot://").unwrap();
        assert_eq!(cmd.kind, CommandKind::OpenPalette);
        assert!(cmd.payload.is_none());
    }

    #[test]
    fn search_extracts_query() {
        let cmd = AppCommand::try_parse_url("deskpilot://search?q=otchet").unwrap();
        assert_eq!(cmd.kind, CommandKind::Search);
        assert_eq!(cmd.payload.as_deref(), Some("otchet"));
    }

    #[test]
    fn copy_extracts_decoded_path() {
        let cmd = AppCommand::try_parse_url("deskpilot://copy?path=C%3A%5Ctemp").unwrap();
        assert_eq!(cmd.kind, CommandKind::CopyPath);
        assert_eq!(cmd.payload.as_deref(), Some("C:\\temp"));
    }

    #[test]
    fn unknown_opens_palette() {
        let cmd = AppCommand::try_parse_url("deskpilot://unknown").unwrap();
        assert_eq!(cmd.kind, CommandKind::OpenPalette);
    }

    #[test]
    fn foreign_scheme_returns_none() {
        assert!(AppCommand::try_parse_url("https://example.com").is_none());
    }

    #[test]
    fn url_decode_basic() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
    }
}