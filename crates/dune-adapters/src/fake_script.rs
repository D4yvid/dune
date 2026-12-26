//! What the fake agent does for a prompt text; see the keywords in `fake.rs`.

const MAX_FLOOD_MIB: usize = 1024;

pub(crate) enum Script {
    Echo(String),
    Sleep(u64),
    Crash,
    Flood(usize),
    Ask,
    Instructions,
    Pwd,
}

impl Script {
    pub(crate) fn parse(text: &str) -> Self {
        let text = text.trim();
        let number = |prefix: &str| text.strip_prefix(prefix)?.trim().parse::<u64>().ok();

        if text == "crash" {
            Self::Crash
        } else if text == "ask" {
            Self::Ask
        } else if text == "instructions" {
            Self::Instructions
        } else if text == "pwd" {
            Self::Pwd
        } else if let Some(secs) = number("sleep ") {
            Self::Sleep(secs)
        } else if let Some(mib) = number("flood ") {
            Self::Flood(usize::try_from(mib).map_or(MAX_FLOOD_MIB, |mib| mib.min(MAX_FLOOD_MIB)))
        } else {
            Self::Echo(text.to_owned())
        }
    }
}
