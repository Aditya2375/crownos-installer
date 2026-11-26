//! The systemd calls of the setup tasks, for the user units that packages
//! install.

use std::path::Path;

use crate::context::System;
use crate::error::TaskError;

/// Where packages install their user units.
const USER_UNIT_DIRECTORY: &str = "/usr/lib/systemd/user";

/// Whether an installed package ships the user unit `unit`.
pub fn has_user_unit(system: &dyn System, unit: &str) -> bool {
    system.exists(&Path::new(USER_UNIT_DIRECTORY).join(unit))
}

/// Whether `unit` starts for every user.
pub fn is_enabled_for_every_user(system: &dyn System, unit: &str) -> bool {
    system
        .run(
            "systemctl",
            &["--global", "is-enabled", "--quiet", "--", unit],
        )
        .is_ok_and(|output| output.succeeded())
}

/// Enables `units` for every user. The users that are signed in get them at
/// their next sign-in.
pub fn enable_for_every_user(system: &dyn System, units: &[&str]) -> Result<(), TaskError> {
    let args = [["--global", "enable", "--"].as_slice(), units].concat();
    system
        .run("systemctl", &args)?
        .check("systemctl --global enable")
        .map(drop)
}
