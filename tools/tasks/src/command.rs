use std::{
    error::Error,
    ffi::OsStr,
    io::{self, Write},
    process::Command,
};

pub(crate) trait CommandExt {
    fn run(&mut self) -> Result<(), Box<dyn Error>>;
    fn run_quietly(&mut self) -> Result<(), Box<dyn Error>>;
    /// Runs the command and shows its output, on standard error, only if it fails.
    fn run_silently(&mut self) -> Result<(), Box<dyn Error>>;
}

impl CommandExt for Command {
    fn run(&mut self) -> Result<(), Box<dyn Error>> {
        eprintln!("{}", command_line(self));
        self.run_quietly()
    }

    fn run_quietly(&mut self) -> Result<(), Box<dyn Error>> {
        let status = self
            .status()
            .map_err(|error| format!("could not run {self:?}: {error}"))?;
        if !status.success() {
            return Err(format!("{self:?} failed with {status}").into());
        }
        Ok(())
    }

    fn run_silently(&mut self) -> Result<(), Box<dyn Error>> {
        let output = self
            .output()
            .map_err(|error| format!("could not run {self:?}: {error}"))?;
        if !output.status.success() {
            let mut stderr = io::stderr().lock();
            stderr.write_all(&output.stdout)?;
            stderr.write_all(&output.stderr)?;
            return Err(format!("{self:?} failed with {}", output.status).into());
        }
        Ok(())
    }
}

pub(crate) fn run_all(commands: impl IntoIterator<Item = Command>) -> Result<(), Box<dyn Error>> {
    for mut command in commands {
        command.run()?;
    }
    Ok(())
}

fn command_line(command: &Command) -> String {
    let mut line = String::new();
    for (key, value) in command
        .get_envs()
        .filter_map(|(key, value)| Some((key, value?)))
    {
        let key = key.to_string_lossy();
        if cfg!(windows) {
            let value = value.to_string_lossy().replace('\'', "''");
            line.push_str(&format!("$env:{key} = '{value}'; "));
        } else {
            line.push_str(&format!("{key}={} ", command_word(value)));
        }
    }
    let program = command_word(command.get_program());
    if cfg!(windows) && program.starts_with('\'') {
        line.push_str("& ");
    }
    line.push_str(&program);
    for arg in command.get_args() {
        line.push(' ');
        line.push_str(&command_word(arg));
    }
    line
}

fn command_word(word: &OsStr) -> String {
    let word = word.to_string_lossy();
    if !word.is_empty()
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_/.:=".contains(&byte))
    {
        return word.into_owned();
    }
    let escape = if cfg!(windows) { "''" } else { "'\\''" };
    format!("'{}'", word.replace('\'', escape))
}
