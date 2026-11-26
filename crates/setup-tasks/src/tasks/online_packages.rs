//! Installs the CrownOS packages that the ISO does not carry and that the
//! install could not download, as listed in
//! [`ONLINE_PACKAGES_PATH`](crownos_config::system::ONLINE_PACKAGES_PATH).
//! Then enables for every user the user units of
//! [`ONLINE_USER_UNITS_PATH`] that those packages ship.

use std::path::Path;

use crownos_config::system::{ONLINE_PACKAGES_PATH, SetupConfig, SetupTask};

use super::{Context, SetupTaskRunner};
use crate::error::TaskError;
use crate::utils::{pacman, systemd};

/// The user units that the installer enables for every user, one on each
/// line. A unit whose package is not installed yet is enabled when the
/// package arrives.
pub const ONLINE_USER_UNITS_PATH: &str = "/etc/crownos/online-user-units";

pub struct OnlinePackagesTask;

/// The names in the list at `path`, one on each line. A missing file lists
/// nothing.
fn listed_names(context: &Context, path: &str) -> Result<Vec<String>, TaskError> {
    let listed = context
        .system
        .read_file(Path::new(path))?
        .unwrap_or_default();
    Ok(listed
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.starts_with('-'))
        .map(str::to_owned)
        .collect())
}

fn missing_packages(context: &Context) -> Result<Vec<String>, TaskError> {
    let mut packages = listed_names(context, ONLINE_PACKAGES_PATH)?;
    packages.retain(|name| !pacman::is_installed(context.system, name));
    Ok(packages)
}

/// The listed units that an installed package ships and that are not enabled.
fn units_to_enable(context: &Context) -> Result<Vec<String>, TaskError> {
    let mut units = listed_names(context, ONLINE_USER_UNITS_PATH)?;
    units.retain(|unit| {
        systemd::has_user_unit(context.system, unit)
            && !systemd::is_enabled_for_every_user(context.system, unit)
    });
    Ok(units)
}

impl SetupTaskRunner for OnlinePackagesTask {
    fn id(&self) -> SetupTask {
        SetupTask::OnlinePackages
    }

    fn wanted(&self, _config: &SetupConfig) -> bool {
        true
    }

    fn user_session_waits(&self) -> bool {
        false
    }

    fn needs_network(&self, context: &Context) -> bool {
        missing_packages(context).is_ok_and(|missing| !missing.is_empty())
    }

    fn is_done(&self, context: &Context) -> Result<bool, TaskError> {
        Ok(missing_packages(context)?.is_empty() && units_to_enable(context)?.is_empty())
    }

    fn run(&self, context: &Context) -> Result<(), TaskError> {
        let missing = missing_packages(context)?;
        if !missing.is_empty() {
            let names: Vec<&str> = missing.iter().map(String::as_str).collect();
            pacman::install(context.system, &names)?;
        }
        let units = units_to_enable(context)?;
        if units.is_empty() {
            return Ok(());
        }
        let names: Vec<&str> = units.iter().map(String::as_str).collect();
        systemd::enable_for_every_user(context.system, &names)
    }
}

#[cfg(test)]
mod tests {
    use crownos_config::system::SetupConfig;

    use super::*;
    use crate::context::fake::FakeSystem;

    #[test]
    fn only_the_listed_packages_that_are_missing_are_installed() {
        let system = FakeSystem::new()
            .with_file(ONLINE_PACKAGES_PATH, "crownos-voice\ncrownos-ai-cpu\n")
            .with_installed(&["crownos-voice"]);
        let context = Context::new(SetupConfig::default(), &system);

        assert!(!OnlinePackagesTask.is_done(&context).expect("readable"));
        OnlinePackagesTask.run(&context).expect("installs");
        assert!(
            system
                .commands()
                .iter()
                .any(|command| command == "pacman -Syu --needed --noconfirm -- crownos-ai-cpu"),
            "{:?}",
            system.commands()
        );
    }

    const VOICED_UNIT_FILE: &str = "/usr/lib/systemd/user/crown-voiced.service";
    const VOICED_IS_ENABLED: &str = "systemctl --global is-enabled --quiet -- crown-voiced.service";

    #[test]
    fn a_listed_user_unit_is_enabled_once_its_package_ships_it() {
        let system = FakeSystem::new()
            .with_program("systemctl")
            .with_file(
                ONLINE_USER_UNITS_PATH,
                "crown-voiced.service
sujad.service
",
            )
            .with_file(VOICED_UNIT_FILE, "[Unit]\n")
            .with_failure(VOICED_IS_ENABLED, "");
        let context = Context::new(SetupConfig::default(), &system);

        assert!(!OnlinePackagesTask.is_done(&context).expect("readable"));
        assert!(!OnlinePackagesTask.needs_network(&context));
        OnlinePackagesTask.run(&context).expect("enables");
        let commands = system.commands();
        assert!(
            commands.contains(&"systemctl --global enable -- crown-voiced.service".to_owned()),
            "only the unit that a package ships: {commands:?}"
        );
    }

    #[test]
    fn an_enabled_or_missing_user_unit_leaves_the_task_done() {
        let system = FakeSystem::new()
            .with_program("systemctl")
            .with_file(
                ONLINE_USER_UNITS_PATH,
                "crown-voiced.service
sujad.service
",
            )
            .with_file(VOICED_UNIT_FILE, "[Unit]\n");
        let context = Context::new(SetupConfig::default(), &system);
        assert!(OnlinePackagesTask.is_done(&context).expect("readable"));
    }

    #[test]
    fn a_system_without_the_list_has_nothing_to_do() {
        let system = FakeSystem::new();
        let context = Context::new(SetupConfig::default(), &system);
        assert!(OnlinePackagesTask.is_done(&context).expect("readable"));
        assert!(!OnlinePackagesTask.needs_network(&context));
    }
}
