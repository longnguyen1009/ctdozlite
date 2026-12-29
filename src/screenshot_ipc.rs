//! Newline command and result framing for the on-demand screenshot helper process.

pub const HELPER_FLAG: &str = "--screenshot-helper";
/// Maximum PNG payload accepted from the helper. A cropped selection is far
/// below this in practice; anything larger makes the helper fail its write and
/// the caller falls back to the in-process overlay instead of allocating an
/// unbounded buffer over IPC.
pub const MAX_HELPER_IMAGE_BYTES: usize = 64 * 1024 * 1024;
const MIN_HELPER_ZOOM: f32 = 0.25;
const MAX_HELPER_ZOOM: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HelperCommand {
    Show { zoom: f32 },
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperResultKind {
    Copy,
    Attach,
    Cancel,
    Error,
}

impl HelperResultKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Copy => "COPY",
            Self::Attach => "ATTACH",
            Self::Cancel => "CANCEL",
            Self::Error => "ERROR",
        }
    }

    pub fn carries_png(self) -> bool {
        matches!(self, Self::Copy | Self::Attach)
    }
}

fn valid_zoom(zoom: f32) -> bool {
    zoom.is_finite() && (MIN_HELPER_ZOOM..=MAX_HELPER_ZOOM).contains(&zoom)
}

pub fn encode_show(zoom: f32) -> Option<String> {
    valid_zoom(zoom).then(|| format!("SHOW {zoom:.4}\n"))
}

pub fn parse_command(line: &str) -> Option<HelperCommand> {
    let line = line.trim();
    if line == "QUIT" {
        return Some(HelperCommand::Quit);
    }
    let zoom = line.strip_prefix("SHOW ")?.trim().parse::<f32>().ok()?;
    valid_zoom(zoom).then_some(HelperCommand::Show { zoom })
}

pub fn encode_result(kind: HelperResultKind, len: usize) -> Option<String> {
    if kind.carries_png() {
        if len == 0 || len > MAX_HELPER_IMAGE_BYTES {
            return None;
        }
    } else if len != 0 {
        return None;
    }
    Some(format!("RESULT {} {len}\n", kind.as_str()))
}

pub fn parse_result(line: &str) -> Option<(HelperResultKind, usize)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "RESULT" {
        return None;
    }
    let kind = match parts.next()? {
        "COPY" => HelperResultKind::Copy,
        "ATTACH" => HelperResultKind::Attach,
        "CANCEL" => HelperResultKind::Cancel,
        "ERROR" => HelperResultKind::Error,
        _ => return None,
    };
    let len = parts.next()?.parse::<usize>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if kind.carries_png() {
        if len == 0 || len > MAX_HELPER_IMAGE_BYTES {
            return None;
        }
    } else if len != 0 {
        return None;
    }
    Some((kind, len))
}
