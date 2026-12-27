use serde::{Deserialize, Serialize};

pub const VERSION: u16 = 1;
pub const MAX_FRAME: usize = 384 * 1024;
pub const MAX_CHUNK: usize = 64 * 1024;
pub const MAX_CLIPBOARD: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationMode {
    Disabled,
    IconsOnly,
    #[default]
    AppAndTitle,
    Full,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    Lan,
    InternetP2p,
    Relay,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub version: u16,
    pub sequence: u64,
    pub message: Message,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Message {
    Hello {
        minimum: u16,
        maximum: u16,
        device_id: String,
    },
    Pairing {
        offer_id: String,
    },
    Authenticate {
        identity: String,
    },
    Negotiate {
        route: Route,
    },
    DeviceStatus {
        name: String,
        model: String,
        network: String,
        storage_free: Option<u64>,
        silent: Option<bool>,
        dnd: Option<bool>,
    },
    Battery {
        percent: u8,
        charging: bool,
    },
    Clipboard {
        id: String,
        text: String,
    },
    NotificationPolicy {
        mode: NotificationMode,
        excluded_apps: Vec<String>,
    },
    NotificationCounts {
        app_id: String,
        count: u32,
    },
    NotificationTitle {
        id: String,
        app_id: String,
        app_name: String,
        title: String,
    },
    NotificationFull {
        id: String,
        app_id: String,
        app_name: String,
        title: String,
        body: String,
    },
    DismissNotification {
        id: String,
    },
    FileOffer {
        id: String,
        name: String,
        size: u64,
    },
    FileAccept {
        id: String,
        offset: u64,
    },
    FileChunk {
        id: String,
        offset: u64,
        data: Vec<u8>,
    },
    FileProgress {
        id: String,
        received: u64,
    },
    FileCancel {
        id: String,
    },
    Error {
        code: String,
    },
    Disconnect {
        reason: String,
    },
    Reconnect {
        last_sequence: u64,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    Size,
    Encoding,
    Version,
    Payload,
}

fn bounded(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max
}
fn identifier(value: &str) -> bool {
    bounded(value, 128)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
}

impl Frame {
    pub fn decode(bytes: &[u8]) -> Result<Self, Invalid> {
        if bytes.len() > MAX_FRAME {
            return Err(Invalid::Size);
        }
        let frame: Self = serde_json::from_slice(bytes).map_err(|_| Invalid::Encoding)?;
        frame.validate()?;
        Ok(frame)
    }

    pub fn encode(&self) -> Result<Vec<u8>, Invalid> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|_| Invalid::Encoding)?;
        if bytes.len() > MAX_FRAME {
            return Err(Invalid::Size);
        }
        Ok(bytes)
    }

    fn validate(&self) -> Result<(), Invalid> {
        if self.version != VERSION {
            return Err(Invalid::Version);
        }
        use Message::*;
        let valid = match &self.message {
            Hello {
                minimum,
                maximum,
                device_id,
            } => *minimum <= VERSION && VERSION <= *maximum && identifier(device_id),
            Pairing { offer_id } => identifier(offer_id),
            Authenticate { identity } => identifier(identity),
            DeviceStatus {
                name,
                model,
                network,
                ..
            } => {
                bounded(name, 256)
                    && bounded(model, 256)
                    && ["wifi", "mobile", "offline", "unknown"].contains(&network.as_str())
            }
            Battery { percent, .. } => *percent <= 100 && percent % 10 == 0,
            Clipboard { id, text } => identifier(id) && text.len() <= MAX_CLIPBOARD,
            NotificationPolicy { excluded_apps, .. } => {
                excluded_apps.len() <= 256 && excluded_apps.iter().all(|app| identifier(app))
            }
            NotificationCounts { app_id, .. } => identifier(app_id),
            NotificationTitle {
                id,
                app_id,
                app_name,
                title,
            } => {
                identifier(id)
                    && identifier(app_id)
                    && bounded(app_name, 256)
                    && title.len() <= 1024
            }
            NotificationFull {
                id,
                app_id,
                app_name,
                title,
                body,
            } => {
                identifier(id)
                    && identifier(app_id)
                    && bounded(app_name, 256)
                    && title.len() <= 1024
                    && body.len() <= 8192
            }
            DismissNotification { id }
            | FileAccept { id, .. }
            | FileProgress { id, .. }
            | FileCancel { id } => identifier(id),
            FileOffer { id, name, .. } => {
                identifier(id)
                    && bounded(name, 255)
                    && !name.contains(['/', '\\', ':'])
                    && !name.chars().any(char::is_control)
                    && !matches!(name.as_str(), "." | "..")
            }
            FileChunk { id, offset, data } => {
                identifier(id)
                    && !data.is_empty()
                    && data.len() <= MAX_CHUNK
                    && offset.checked_add(data.len() as u64).is_some()
            }
            Error { code } => identifier(code),
            Disconnect { reason } => identifier(reason),
            Negotiate { .. } | Reconnect { .. } => true,
        };
        if valid {
            Ok(())
        } else {
            Err(Invalid::Payload)
        }
    }
}

/// Apply on the sending device before serialization.
pub fn notification_for_wire(
    mode: NotificationMode,
    excluded: bool,
    id: String,
    app_id: String,
    app_name: String,
    title: String,
    body: String,
    count: u32,
) -> Option<Message> {
    if excluded {
        return None;
    }
    match mode {
        NotificationMode::Disabled => None,
        NotificationMode::IconsOnly => Some(Message::NotificationCounts { app_id, count }),
        NotificationMode::AppAndTitle => Some(Message::NotificationTitle {
            id,
            app_id,
            app_name,
            title,
        }),
        NotificationMode::Full => Some(Message::NotificationFull {
            id,
            app_id,
            app_name,
            title,
            body,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_mode_omits_body_and_decoder_rejects_it() {
        let message = notification_for_wire(
            NotificationMode::default(),
            false,
            "n1".into(),
            "com.example".into(),
            "Messages".into(),
            "New message".into(),
            "secret".into(),
            1,
        )
        .unwrap();
        let bytes = Frame {
            version: VERSION,
            sequence: 1,
            message,
        }
        .encode()
        .unwrap();
        let json = String::from_utf8(bytes).unwrap();
        assert!(!json.contains("secret"));
        assert!(Frame::decode(json.as_bytes()).is_ok());
        let injected = json.replacen("\"title\":", "\"body\":\"secret\",\"title\":", 1);
        assert_eq!(
            Frame::decode(injected.as_bytes()).err().unwrap(),
            Invalid::Encoding
        );
    }

    #[test]
    fn frame_limits_and_version_are_enforced() {
        assert_eq!(
            Frame::decode(&vec![0; MAX_FRAME + 1]).err().unwrap(),
            Invalid::Size
        );
        let mut frame = Frame {
            version: 2,
            sequence: 0,
            message: Message::Battery {
                percent: 91,
                charging: true,
            },
        };
        assert_eq!(frame.encode(), Err(Invalid::Version));
        frame.version = VERSION;
        assert_eq!(frame.encode(), Err(Invalid::Payload));
    }
}
