//! One entry of `packs:` in `fita.yaml`, such as `es@0.1`.

use semver::VersionReq;

use crate::load::SETTINGS_FILE;
use crate::rules::is_valid_name;
use crate::Issue;

pub(crate) struct PackEntry {
    /// The entry as written, for messages.
    pub text: String,
    pub name: String,
    pub version: VersionReq,
}

impl PackEntry {
    pub(crate) fn parse(text: &str) -> Result<Self, Issue> {
        let fail = |message: String| Issue::new(SETTINGS_FILE, message);
        let Some((name, version)) = text.split_once('@') else {
            return Err(fail(format!(
                "pack {text:?} needs a version, such as \"{text}@0.1\""
            )));
        };
        if !is_valid_name(name) {
            return Err(fail(format!("pack {text:?}: invalid name {name:?}")));
        }
        let version = VersionReq::parse(version)
            .map_err(|error| fail(format!("pack {text:?}: invalid version: {error}")))?;
        Ok(Self {
            text: text.to_string(),
            name: name.to_string(),
            version,
        })
    }
}
