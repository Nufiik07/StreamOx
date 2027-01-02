use std::collections::HashMap;
use streamox_core::ChatBadge;

#[derive(Debug, Clone, PartialEq)]
pub enum IrcMessage {
    Ping(String),
    PrivMsg {
        id: String,
        user_id: String,
        user: String,
        color: Option<String>,
        badges: Vec<ChatBadge>,
        text: String,
    },
    ClearMsg {
        target_msg_id: String,
    },
    ClearChat {
        target_user: Option<String>,
    },
    Notice(String),
    Reconnect,
    Other,
}

fn unescape_tag(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('s') => out.push(' '),
            Some(':') => out.push(';'),
            Some('\\') => out.push('\\'),
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

/// Parses Twitch IRCv3 `badges` tag (e.g. `broadcaster/1,moderator/1,vip/1,subscriber/12`).
pub fn parse_badges(raw: &str) -> Vec<ChatBadge> {
    let mut out = Vec::new();
    for entry in raw.split(',').filter(|s| !s.is_empty()) {
        let name = entry.split('/').next().unwrap_or("");
        let badge = match name {
            "broadcaster" => Some(ChatBadge::Broadcaster),
            "moderator" => Some(ChatBadge::Moderator),
            "vip" => Some(ChatBadge::Vip),
            "partner" => Some(ChatBadge::Verified),
            "subscriber" => Some(ChatBadge::Subscriber),
            "founder" => Some(ChatBadge::OgFounder),
            "sub-gifter" | "sub-gift-leader" => Some(ChatBadge::SubGifter),
            "staff" | "admin" | "global_mod" => Some(ChatBadge::Staff),
            _ => None,
        };
        if let Some(b) = badge {
            if !out.contains(&b) {
                out.push(b);
            }
        }
    }
    out
}

pub fn parse_irc_line(line: &str) -> IrcMessage {
    let mut rest = line.trim_end_matches(['\r', '\n']);
    let mut tags: HashMap<String, String> = HashMap::new();

    if let Some(stripped) = rest.strip_prefix('@') {
        let (tag_str, after) = stripped.split_once(' ').unwrap_or((stripped, ""));
        for kv in tag_str.split(';') {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            tags.insert(k.to_string(), unescape_tag(v));
        }
        rest = after.trim_start();
    }

    let mut prefix = "";
    if let Some(stripped) = rest.strip_prefix(':') {
        let (p, after) = stripped.split_once(' ').unwrap_or((stripped, ""));
        prefix = p;
        rest = after.trim_start();
    }

    let (command, params) = rest.split_once(' ').unwrap_or((rest, ""));
    match command {
        "PING" => IrcMessage::Ping(params.trim_start_matches(':').to_string()),
        "RECONNECT" => IrcMessage::Reconnect,
        "NOTICE" => {
            let text = params.split_once(" :").map(|(_, t)| t).unwrap_or(params);
            IrcMessage::Notice(text.to_string())
        }
        "CLEARMSG" => {
            let target_msg_id = tags.get("target-msg-id").cloned().unwrap_or_default();
            if target_msg_id.is_empty() {
                IrcMessage::Other
            } else {
                IrcMessage::ClearMsg { target_msg_id }
            }
        }
        "CLEARCHAT" => {
            let target_user = params
                .split_once(" :")
                .map(|(_, u)| u.trim().to_string())
                .filter(|u| !u.is_empty());
            IrcMessage::ClearChat { target_user }
        }
        "PRIVMSG" => {
            let Some((_, text)) = params.split_once(" :") else {
                return IrcMessage::Other;
            };
            let nick = prefix.split('!').next().unwrap_or("").to_string();
            let user = tags
                .get("display-name")
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or(nick);
            let color = tags.get("color").filter(|s| !s.is_empty()).cloned();
            let id = tags.get("id").cloned().unwrap_or_default();
            let user_id = tags.get("user-id").cloned().unwrap_or_default();
            let mut badges = tags.get("badges").map(|b| parse_badges(b)).unwrap_or_default();
            if tags.get("first-msg").map(|v| v == "1").unwrap_or(false)
                && !badges.contains(&ChatBadge::FirstTime)
            {
                badges.push(ChatBadge::FirstTime);
            }
            let text = match text
                .strip_prefix('\u{1}')
                .and_then(|t| t.strip_prefix("ACTION "))
            {
                Some(a) => format!("/me {}", a.trim_end_matches('\u{1}')),
                None => text.to_string(),
            };
            IrcMessage::PrivMsg { id, user_id, user, color, badges, text }
        }
        _ => IrcMessage::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privmsg_with_tags_badges_and_user_id() {
        let l = "@badges=broadcaster/1,subscriber/12,vip/1;color=#FF4500;display-name=Some\\sOne;id=abc-1;user-id=998877 :someone!someone@someone.tmi.twitch.tv PRIVMSG #chan :hello world";
        assert_eq!(
            parse_irc_line(l),
            IrcMessage::PrivMsg {
                id: "abc-1".into(),
                user_id: "998877".into(),
                user: "Some One".into(),
                color: Some("#FF4500".into()),
                badges: vec![ChatBadge::Broadcaster, ChatBadge::Subscriber, ChatBadge::Vip],
                text: "hello world".into(),
            }
        );
        // Full Twitch badge tag parsing including mod, verified partner, sub-gifter, founder, staff
        let all_b = parse_badges("broadcaster/1,moderator/1,vip/1,partner/1,subscriber/12,sub-gifter/5,founder/0,staff/1");
        assert_eq!(
            all_b,
            vec![
                ChatBadge::Broadcaster,
                ChatBadge::Moderator,
                ChatBadge::Vip,
                ChatBadge::Verified,
                ChatBadge::Subscriber,
                ChatBadge::SubGifter,
                ChatBadge::OgFounder,
                ChatBadge::Staff,
            ]
        );
    }

    #[test]
    fn missing_color_and_name() {
        let l = "@color=;display-name= :bob!bob@bob.tmi.twitch.tv PRIVMSG #c :hi";
        match parse_irc_line(l) {
            IrcMessage::PrivMsg { user, color, badges, .. } => {
                assert_eq!(user, "bob");
                assert_eq!(color, None);
                assert!(badges.is_empty());
            }
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn action() {
        let l = ":a!a@a PRIVMSG #c :\u{1}ACTION waves\u{1}";
        match parse_irc_line(l) {
            IrcMessage::PrivMsg { text, .. } => assert_eq!(text, "/me waves"),
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn clearmsg_and_control_messages() {
        assert_eq!(
            parse_irc_line("@target-msg-id=msg-99 :tmi.twitch.tv CLEARMSG #c :bad"),
            IrcMessage::ClearMsg { target_msg_id: "msg-99".into() }
        );
        assert_eq!(parse_irc_line("PING :tmi.twitch.tv\r\n"), IrcMessage::Ping("tmi.twitch.tv".into()));
        assert_eq!(parse_irc_line(":tmi.twitch.tv RECONNECT"), IrcMessage::Reconnect);
        assert_eq!(
            parse_irc_line(":tmi.twitch.tv NOTICE * :Login authentication failed"),
            IrcMessage::Notice("Login authentication failed".into())
        );
        assert_eq!(parse_irc_line(":tmi.twitch.tv 001 x :Welcome"), IrcMessage::Other);
    }
}
