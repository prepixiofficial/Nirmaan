use crate::cli::Mode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Read,
    Search,
    Write,
    Move,
    Delete,
    RunCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandRisk {
    Routine,
    HighRisk,
    PrivilegeEscalation,
}

pub fn decision(mode: Mode, action: Action) -> Decision {
    match mode {
        Mode::Plan => match action {
            Action::Read | Action::Search => Decision::Allow,
            Action::Write | Action::Move | Action::Delete | Action::RunCommand => Decision::Deny,
        },
        Mode::Interactive => match action {
            Action::Read | Action::Search => Decision::Allow,
            Action::Write | Action::Move | Action::RunCommand => Decision::Ask,
            Action::Delete => Decision::Deny,
        },
        Mode::Autonomous => match action {
            Action::Read | Action::Search => Decision::Allow,
            Action::Write | Action::Move => Decision::Allow,
            Action::Delete | Action::RunCommand => Decision::Ask,
        },
    }
}

pub fn classify_command(command: &str) -> CommandRisk {
    let lowered = command.to_ascii_lowercase();
    let privilege = [
        "sudo ",
        " su ",
        "runas ",
        "psexec",
        "powershell -enc",
        "powershell.exe -enc",
    ];
    if privilege.iter().any(|needle| lowered.contains(needle)) {
        return CommandRisk::PrivilegeEscalation;
    }

    let dangerous = [
        "rm -rf",
        "rm --recursive",
        "rmdir /s",
        "del /f /s",
        "format ",
        "mkfs",
        "dd if=",
        "shutdown ",
        "reboot ",
        "diskpart",
        "git push --force",
        "git push -f",
    ];
    if dangerous.iter().any(|needle| lowered.contains(needle)) {
        return CommandRisk::HighRisk;
    }
    CommandRisk::Routine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_mode_blocks_changes() {
        assert_eq!(decision(Mode::Plan, Action::Read), Decision::Allow);
        assert_eq!(decision(Mode::Plan, Action::Search), Decision::Allow);
        assert_eq!(decision(Mode::Plan, Action::Write), Decision::Deny);
        assert_eq!(decision(Mode::Plan, Action::Move), Decision::Deny);
        assert_eq!(decision(Mode::Plan, Action::RunCommand), Decision::Deny);
    }

    #[test]
    fn interactive_mode_asks_before_writes() {
        assert_eq!(decision(Mode::Interactive, Action::Write), Decision::Ask);
        assert_eq!(decision(Mode::Interactive, Action::Delete), Decision::Deny);
    }

    #[test]
    fn dangerous_commands_are_classified() {
        assert_eq!(classify_command("rm -rf /tmp/test"), CommandRisk::HighRisk);
        assert_eq!(
            classify_command("sudo apt update"),
            CommandRisk::PrivilegeEscalation
        );
        assert_eq!(classify_command("cargo test"), CommandRisk::Routine);
    }
}
