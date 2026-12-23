use crate::{Action, Tomate, chime::ChimeSound, preferences::Preferences, theme::ColorScheme};
use clap::{Parser, Subcommand};
use gpui::Context;
use std::io;

#[derive(Parser, Debug)]
#[command(
    name = "tomate",
    version,
    about = "Start Tomate or control the running timer",
    after_help = "\
Examples:
  tomate                                  Launch Tomate and show the timer window
  tomate -b                               Launch in the system tray without showing a window
  tomate toggle                           Start, pause, or resume the active timer
  tomate skip                             Advance immediately to the next session
  tomate config get                       Print current preferences as JSON
  tomate config set --focus 30 --chime true
                                          Update one or more saved preferences
  tomate config set --help                List all available configuration flags

Notes:
  Running a command while Tomate is already open controls the running instance.
  Use `tomate <COMMAND> --help` for details on any subcommand."
)]
pub struct Cli {
    /// Launch in the tray without showing the timer
    #[arg(short, long)]
    pub background: bool,
    /// Enable developer controls
    #[arg(long)]
    pub dev: bool,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Start or resume the timer
    Start,
    /// Pause a running timer
    Pause,
    /// Start, pause, or resume
    Toggle,
    /// Reset the current session
    Reset,
    /// Start the next session immediately
    Skip,
    /// Show the timer window
    Show,
    /// Hide the timer without quitting
    Hide,
    /// Open Preferences
    Preferences,
    /// Exit Tomate
    Quit,
    /// Turn developer controls on or off
    Dev {
        #[arg(value_enum)]
        state: Switch,
    },
    /// Read or change saved preferences
    #[command(subcommand)]
    Config(Config),
}

#[derive(Debug, clap::ValueEnum, Clone, Copy)]
pub enum Switch {
    On,
    Off,
}

#[derive(Debug, Subcommand)]
pub enum Config {
    /// Print preferences as JSON
    Get,
    /// Save the specified settings and leave other values unchanged
    Set(Patch),
}

#[derive(Debug, clap::Args)]
#[group(required = true, multiple = true)]
pub struct Patch {
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=99))]
    focus: Option<u8>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=99))]
    short_break: Option<u8>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=99))]
    long_break: Option<u8>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=12))]
    sessions: Option<u8>,
    #[arg(long)]
    background: Option<bool>,
    #[arg(long)]
    show_on_completion: Option<bool>,
    #[arg(long)]
    chime: Option<bool>,
    #[arg(long, value_enum)]
    chime_sound: Option<ChimeSound>,
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
    chime_volume: Option<u8>,
    #[arg(long)]
    notifications: Option<bool>,
    #[arg(long)]
    auto_transition: Option<bool>,
    #[arg(long)]
    persist_timer: Option<bool>,
    #[arg(long, value_enum)]
    color_scheme: Option<ColorScheme>,
}

impl Patch {
    pub fn apply(&self, prefs: &mut Preferences) {
        for (value, replacement) in
            prefs
                .minutes
                .iter_mut()
                .zip([self.focus, self.short_break, self.long_break])
        {
            if let Some(minutes) = replacement {
                *value = minutes;
            }
        }
        if let Some(value) = self.sessions {
            prefs.sessions_before_long_break = value;
        }
        if let Some(value) = self.background {
            prefs.keep_running_in_background = value;
        }
        if let Some(value) = self.show_on_completion {
            prefs.show_on_completion = value;
        }
        if let Some(value) = self.chime {
            prefs.chime = value;
        }
        if let Some(value) = self.chime_sound {
            prefs.chime_sound = value;
        }
        if let Some(value) = self.chime_volume {
            prefs.chime_volume = value;
        }
        if let Some(value) = self.notifications {
            prefs.notifications = value;
        }
        if let Some(value) = self.auto_transition {
            prefs.auto_transition = value;
        }
        if let Some(value) = self.persist_timer {
            prefs.persist_timer = value;
        }
        if let Some(value) = self.color_scheme {
            prefs.color_scheme = value;
        }
    }
}

impl Cli {
    pub fn needs_app(&self) -> bool {
        !matches!(
            self.command,
            Some(
                Command::Pause
                    | Command::Reset
                    | Command::Quit
                    | Command::Hide
                    | Command::Dev { state: Switch::Off }
                    | Command::Config(_)
            )
        )
    }

    pub fn offline(&self) -> io::Result<String> {
        match &self.command {
            Some(Command::Config(config)) => {
                let mut prefs = Preferences::try_load()?;
                config.execute(&mut prefs)
            }
            _ => Ok(String::new()),
        }
    }
}

impl Config {
    fn execute(&self, prefs: &mut Preferences) -> io::Result<String> {
        match self {
            Self::Get => Ok(serde_json::to_string_pretty(prefs)?),
            Self::Set(patch) => {
                patch.apply(prefs);
                prefs.save()?;
                Ok(String::new())
            }
        }
    }
}

impl Tomate {
    pub fn set_dev_mode(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.dev_mode = enabled;
        if !enabled {
            self.act(Action::ResetSpeed, cx);
        }
        cx.notify();
    }

    pub fn invoke(&mut self, cli: &Cli, cx: &mut Context<Self>) -> io::Result<String> {
        use Command::*;
        if cli.dev {
            self.set_dev_mode(true, cx);
        }
        match &cli.command {
            None if cli.background => {}
            None | Some(Show) => self.tray_command(crate::tray::Command::Show, cx),
            Some(Hide) => {
                self.return_to_background = false;
                if let Some(handle) = self.main_window {
                    self.hiding = true;
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, w, _| w.remove_window());
                    });
                }
            }
            Some(Preferences) => self.open_preferences(cx),
            Some(Quit) => cx.quit(),
            Some(Dev { state }) => self.set_dev_mode(matches!(state, Switch::On), cx),
            Some(Config(config)) => {
                let mut prefs = self.preferences.clone();
                let output = config.execute(&mut prefs)?;
                if let self::Config::Set(patch) = config {
                    self.apply_preferences(prefs, cx);
                    self.patch_editor(patch, cx);
                }
                return Ok(output);
            }
            Some(Pause) if !self.timer.running() => {}
            Some(Start) if self.timer.running() => {}
            Some(Start | Toggle | Skip) if self.timer.complete() => self.act(Action::Confirm, cx),
            Some(Start | Pause | Toggle) => self.act(Action::Toggle, cx),
            Some(Reset) => self.act(Action::Reset, cx),
            Some(Skip) => self.act(Action::Skip, cx),
        }
        Ok(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_set_changes_only_the_given_values() {
        let cli = Cli::try_parse_from([
            "tomate", "config", "set", "--focus", "30", "--chime", "false",
        ])
        .unwrap();
        let Some(Command::Config(Config::Set(patch))) = cli.command else {
            panic!()
        };
        let mut prefs = Preferences::default();
        let before = prefs.clone();
        patch.apply(&mut prefs);
        assert_eq!(prefs.minutes, [30, before.minutes[1], before.minutes[2]]);
        assert!(!prefs.chime);
        assert_eq!(prefs.color_scheme, before.color_scheme);
    }

    #[test]
    fn invalid_durations_and_empty_config_set_are_rejected() {
        assert!(Cli::try_parse_from(["tomate", "config", "set", "--focus", "100"]).is_err());
        assert!(Cli::try_parse_from(["tomate", "config", "set"]).is_err());
    }

    #[test]
    fn background_has_a_short_flag() {
        assert!(Cli::try_parse_from(["tomate", "-b"]).unwrap().background);
    }

    #[test]
    fn only_state_changing_commands_launch_the_app() {
        assert!(!Cli::try_parse_from(["tomate", "quit"]).unwrap().needs_app());
        assert!(
            Cli::try_parse_from(["tomate", "start"])
                .unwrap()
                .needs_app()
        );
        assert!(Cli::try_parse_from(["tomate"]).unwrap().needs_app());
    }
}
