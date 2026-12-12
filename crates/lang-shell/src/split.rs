//! Shell text as a list of simple commands, for shell code that is not a file of its own,
//! such as the commands of a Dockerfile's RUN instruction, and for rules that compare the
//! words of commands rather than their positions.

/// A simple command of a shell script, its words without quotes, and how it is joined to
/// the next: by `|` or otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub words: Vec<String>,
    pub piped_into_next: bool,
}

impl Command {
    /// The program, past `sudo`, `env A=b` and similar prefixes.
    #[must_use]
    pub fn program(&self) -> Option<&str> {
        self.args_from_program().first().map(String::as_str)
    }

    /// The words from the program on.
    #[must_use]
    pub fn args_from_program(&self) -> &[String] {
        let mut i = 0;
        while i < self.words.len() {
            let w = self.words[i].as_str();
            if matches!(
                w,
                "sudo" | "env" | "exec" | "nohup" | "time" | "command" | "then" | "do" | "else" | "!"
            ) || (w.contains('=') && !w.starts_with('-') && i < self.words.len() - 1)
            {
                i += 1;
            } else {
                break;
            }
        }
        &self.words[i..]
    }

    #[must_use]
    pub fn has(&self, word: &str) -> bool {
        self.words.iter().any(|w| w == word)
    }

    /// Whether some option of the command is `long`, or a group of short options has `short`.
    #[must_use]
    pub fn has_option(&self, long: &[&str], short: char) -> bool {
        self.words.iter().any(|w| {
            long.contains(&w.as_str())
                || (w.starts_with('-')
                    && !w.starts_with("--")
                    && w.len() > 1
                    && w[1..].chars().all(|c| c.is_ascii_alphabetic())
                    && w.contains(short))
        })
    }
}

/// The simple commands of a shell script, split at `&&`, `||`, `;`, `|`, `&` and line
/// breaks outside quotes. Subshell parentheses and braces are dropped.
#[must_use]
pub fn commands(script: &str) -> Vec<Command> {
    let mut commands = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = script.chars().peekable();
    let finish = |words: &mut Vec<String>,
                  word: &mut String,
                  in_word: &mut bool,
                  piped: bool,
                  commands: &mut Vec<Command>| {
        if *in_word {
            words.push(std::mem::take(word));
            *in_word = false;
        }
        if !words.is_empty() {
            commands.push(Command { words: std::mem::take(words), piped_into_next: piped });
        }
    };
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                in_word = true;
            }
            '\\' => {
                if let Some(next) = chars.next()
                    && next != '\n'
                {
                    word.push(next);
                    in_word = true;
                }
            }
            ' ' | '\t' => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            '|' => {
                let double = chars.peek() == Some(&'|');
                if double {
                    chars.next();
                }
                finish(&mut words, &mut word, &mut in_word, !double, &mut commands);
            }
            '&' if chars.peek() == Some(&'&') => {
                chars.next();
                finish(&mut words, &mut word, &mut in_word, false, &mut commands);
            }
            ';' | '\n' | '&' => finish(&mut words, &mut word, &mut in_word, false, &mut commands),
            '(' | ')' | '{' | '}' if !in_word => {}
            '#' if !in_word => {
                // A comment to the end of the line.
                while chars.peek().is_some_and(|&c| c != '\n') {
                    chars.next();
                }
            }
            _ => {
                word.push(c);
                in_word = true;
            }
        }
    }
    finish(&mut words, &mut word, &mut in_word, false, &mut commands);
    commands
}

/// A word without the quotes around it or its parts.
#[must_use]
pub fn unquote(word: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (q, '\\') if q != Some('\'') => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Programs that run the script they read on standard input.
pub const SHELLS: &[&str] =
    &["sh", "bash", "zsh", "dash", "ash", "ksh", "python", "python3", "perl", "ruby", "node"];

/// The program of a command without its directory: `bash` for `/bin/bash`.
#[must_use]
pub fn program_name(command: &Command) -> Option<&str> {
    command.program().map(|p| p.rsplit('/').next().unwrap_or(p))
}

/// The first download in `commands` piped straight into a shell, as the position of the
/// download and the name of the shell: `curl -fsSL https://x | bash`.
#[must_use]
pub fn download_into_shell(commands: &[Command]) -> Option<(usize, &str)> {
    commands.windows(2).enumerate().find_map(|(i, pair)| Some((i, piped_download(&pair[0], &pair[1])?)))
}

/// The name of the shell, when `first` downloads with curl or wget and is piped into
/// `second`, which is a shell.
#[must_use]
pub fn piped_download<'a>(first: &Command, second: &'a Command) -> Option<&'a str> {
    let downloads = matches!(program_name(first), Some("curl" | "wget"));
    let shell = program_name(second).filter(|p| SHELLS.contains(p))?;
    (downloads && first.piped_into_next).then_some(shell)
}

#[cfg(test)]
mod tests {
    use super::{commands, download_into_shell};

    #[test]
    fn scripts_split_into_commands() {
        let found = commands("apt-get update && apt-get install -y \"a b\" | tee x; cd /; echo $(x) || true");
        let words: Vec<Vec<String>> = found.iter().map(|c| c.words.clone()).collect();
        assert_eq!(words[0], ["apt-get", "update"]);
        assert_eq!(words[1], ["apt-get", "install", "-y", "a b"]);
        assert!(found[1].piped_into_next);
        assert_eq!(words[2], ["tee", "x"]);
        assert_eq!(words.len(), 6);
    }

    #[test]
    fn downloads_into_shells() {
        assert_eq!(download_into_shell(&commands("curl -fsSL https://x | sudo bash")), Some((0, "bash")));
        assert_eq!(download_into_shell(&commands("cd /; wget -qO- x | /bin/sh -s")), Some((1, "sh")));
        assert_eq!(download_into_shell(&commands("curl x | gpg --dearmor; sh y")), None);
        assert_eq!(download_into_shell(&commands("curl x || bash y")), None);
    }
}
