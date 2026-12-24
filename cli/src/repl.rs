//! Interactive mode.

use std::env;
use std::io;
use std::path::PathBuf;

use common::client::Client;
use common::commands::{Command, Word};
use common::config::{DEFAULT_HOST, Port};
use common::protocol::Reply;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use crate::output;
use crate::words;

const HISTORY_FILE: &str = ".rcache_history";
const QUIT_COMMANDS: [&str; 2] = ["quit", "exit"];

#[derive(Debug)]
pub(crate) struct Repl {
    client: Client,
    editor: DefaultEditor,
    prompt: String,
}

impl Repl {
    pub(crate) fn connect(port: Port) -> io::Result<Self> {
        let client = Client::connect(port)?;
        let editor = DefaultEditor::new().map_err(io::Error::other)?;
        let prompt = format!("{DEFAULT_HOST}:{port}> ");
        Ok(Self {
            client,
            editor,
            prompt,
        })
    }

    /// Runs commands until the user quits or the connection fails.
    pub(crate) fn run(mut self) -> io::Result<()> {
        self.load_history();
        let result = self.run_commands();
        self.save_history();
        result
    }

    fn run_commands(&mut self) -> io::Result<()> {
        while let Some(line) = self.read_line()? {
            let Some(words) = words::split_words(&line) else {
                println!("(error) Unbalanced quotes");
                continue;
            };
            if words.is_empty() {
                continue;
            }
            if is_quit(&words) {
                break;
            }
            let reply = self.run_command(words)?;
            println!("{}", output::format_reply(&reply));
        }
        Ok(())
    }

    /// Returns `None` when the user ends the session with Ctrl-D or Ctrl-C.
    fn read_line(&mut self) -> io::Result<Option<String>> {
        let line = match self.editor.readline(&self.prompt) {
            Ok(line) => line,
            Err(ReadlineError::Eof | ReadlineError::Interrupted) => return Ok(None),
            Err(error) => return Err(io::Error::other(error)),
        };
        self.editor
            .add_history_entry(&line)
            .map_err(io::Error::other)?;
        Ok(Some(line))
    }

    /// Sends the command only if it is valid. An invalid one gives an error reply.
    fn run_command(&mut self, words: Vec<String>) -> io::Result<Reply> {
        let words = words.into_iter().map(Word::from).collect();
        match Command::parse(words) {
            Ok(command) => self.client.send(&command),
            Err(error) => Ok(error.into()),
        }
    }

    fn load_history(&mut self) {
        let Some(path) = history_path().filter(|path| path.exists()) else {
            return;
        };
        if let Err(error) = self.editor.load_history(&path) {
            eprintln!("Could not load history from {}: {error}", path.display());
        }
    }

    fn save_history(&mut self) {
        let Some(path) = history_path() else {
            return;
        };
        if let Err(error) = self.editor.save_history(&path) {
            eprintln!("Could not save history to {}: {error}", path.display());
        }
    }
}

fn is_quit(words: &[String]) -> bool {
    let [word] = words else {
        return false;
    };
    QUIT_COMMANDS
        .iter()
        .any(|quit| word.eq_ignore_ascii_case(quit))
}

fn history_path() -> Option<PathBuf> {
    let home = env::home_dir()?;
    Some(home.join(HISTORY_FILE))
}
