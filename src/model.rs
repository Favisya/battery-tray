/// One battery reading of one device.
#[derive(Clone, Debug)]
pub struct Reading {
    pub name: String,
    /// 0..=100
    pub level: u8,
    /// `Some(true)` when the device reports that it is charging.
    pub charging: Option<bool>,
    /// Short name of the source that produced the reading (for the tooltip/README).
    pub source: &'static str,
}

impl Reading {
    pub fn new(name: impl Into<String>, level: u8, charging: Option<bool>, source: &'static str) -> Self {
        Reading {
            name: name.into().trim().to_string(),
            level: level.min(100),
            charging,
            source,
        }
    }

    pub fn label(&self) -> String {
        let chg = if self.charging == Some(true) { " ⚡" } else { "" };
        format!("{}: {}%{}", self.name, self.level, chg)
    }
}
