//! The credentials of a push, read from the places the user decided and never written.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::settings::Kind;
use crate::http::Auth;

/// The variable that holds the account.
pub const USER_VARIABLE: &str = "DKT_CONFLUENCE_USER";
/// The variable that holds the token.
pub const TOKEN_VARIABLE: &str = "DKT_CONFLUENCE_TOKEN";

#[derive(Clone)]
pub struct Credentials {
    pub user: Option<String>,
    pub token: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Credentials({:?}, ***)", self.user)
    }
}

/// The value of an environment variable.
pub type Env = Box<dyn Fn(&str) -> Option<String>>;

/// Where the credentials are looked for, in order.
pub struct Sources {
    /// A file whose first line is the token.
    pub token_file: Option<PathBuf>,
    /// The host the credentials are for.
    pub host: String,
    pub env: Env,
    /// The file of `netrc` format, when there is one.
    pub netrc: Option<PathBuf>,
    /// Whether a person can be asked.
    pub interactive: bool,
}

impl Sources {
    /// The sources of the process: its environment, the `netrc` of the user and its terminal.
    pub fn of_process(token_file: Option<PathBuf>, host: &str) -> Sources {
        let netrc = std::env::var_os("NETRC")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".netrc")));
        Sources {
            token_file,
            host: host.to_string(),
            env: Box::new(|name| std::env::var(name).ok().filter(|v| !v.is_empty())),
            netrc,
            interactive: std::io::stdin().is_terminal(),
        }
    }
}

/// The login and the password that a `netrc` text gives for a host, or for `default`.
pub fn netrc_entry(text: &str, host: &str) -> Option<(String, String)> {
    let mut words = text.split_whitespace();
    let mut found: Option<(Option<String>, Option<String>)> = None;
    let mut default: Option<(Option<String>, Option<String>)> = None;
    let mut current: Option<&mut (Option<String>, Option<String>)> = None;
    while let Some(word) = words.next() {
        match word {
            "machine" => {
                let name = words.next()?;
                current = None;
                if name == host && found.is_none() {
                    found = Some((None, None));
                    current = found.as_mut();
                }
            }
            "default" => {
                current = None;
                if default.is_none() {
                    default = Some((None, None));
                    current = default.as_mut();
                }
            }
            "login" => {
                let value = words.next()?.to_string();
                if let Some(entry) = current.as_deref_mut() {
                    entry.0 = Some(value);
                }
            }
            "password" => {
                let value = words.next()?.to_string();
                if let Some(entry) = current.as_deref_mut() {
                    entry.1 = Some(value);
                }
            }
            _ => {}
        }
    }
    let (login, password) = found.or(default)?;
    Some((login?, password?))
}

/// The token that the first line of a file holds.
pub fn token_from_file(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read the token file {}", path.display()))?;
    let token = text.lines().next().unwrap_or_default().trim().to_string();
    if token.is_empty() {
        bail!("the token file {} is empty", path.display());
    }
    Ok(token)
}

/// Reads a line from the terminal, without showing it when `hidden`.
fn ask(prompt: &str, hidden: bool) -> Result<String> {
    let mut err = std::io::stderr();
    write!(err, "{prompt}")?;
    err.flush()?;
    if hidden {
        let _ = std::process::Command::new("stty").arg("-echo").status();
    }
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    if hidden {
        let _ = std::process::Command::new("stty").arg("echo").status();
        writeln!(err)?;
    }
    read.context("cannot read the answer")?;
    Ok(line.trim().to_string())
}

/// The credentials from the first source that has them.
/// The token file gives the token, the environment gives the account and the token.
/// The `netrc` gives both, and a person is asked for what is still missing.
pub fn resolve(kind: Kind, sources: &Sources) -> Result<Credentials> {
    let mut user = (sources.env)(USER_VARIABLE);
    let mut token = match &sources.token_file {
        Some(path) => Some(token_from_file(path)?),
        None => (sources.env)(TOKEN_VARIABLE),
    };
    if token.is_none()
        && let Some(path) = &sources.netrc
        && let Ok(text) = std::fs::read_to_string(path)
        && let Some((login, password)) = netrc_entry(&text, &sources.host)
    {
        user = user.or(Some(login));
        token = Some(password);
    }
    if token.is_none() && sources.interactive {
        if kind == Kind::Cloud && user.is_none() {
            user = Some(ask(&format!("Account for {}: ", sources.host), false)?);
        }
        token =
            Some(ask(&format!("Token for {}: ", sources.host), true)?).filter(|t| !t.is_empty());
    }
    let Some(token) = token else {
        bail!(
            "no token: set {TOKEN_VARIABLE}, give --token-file, or add the host to the netrc file"
        );
    };
    if kind == Kind::Cloud && user.is_none() {
        bail!("no account: set {USER_VARIABLE}");
    }
    Ok(Credentials { user, token })
}

impl Credentials {
    /// How the client proves who it is: an account and a token for Cloud, a token for Data Center.
    pub fn auth(&self, kind: Kind) -> Auth {
        match (kind, &self.user) {
            (Kind::Cloud, Some(user)) => Auth::Basic {
                user: user.clone(),
                token: self.token.clone(),
            },
            _ => Auth::Bearer(self.token.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sources(env: &[(&str, &str)]) -> Sources {
        let map: HashMap<String, String> = env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Sources {
            token_file: None,
            host: "wiki.example.org".into(),
            env: Box::new(move |name| map.get(name).cloned()),
            netrc: None,
            interactive: false,
        }
    }

    fn file(name: &str, text: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("dkt-cred-{}-{name}", std::process::id()));
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn the_environment_gives_the_account_and_the_token() {
        let s = sources(&[(USER_VARIABLE, "me"), (TOKEN_VARIABLE, "t")]);
        let c = resolve(Kind::Cloud, &s).unwrap();
        assert_eq!(c.user.as_deref(), Some("me"));
        assert_eq!(c.token, "t");
    }

    #[test]
    fn a_token_file_wins_over_the_environment() {
        let mut s = sources(&[(USER_VARIABLE, "me"), (TOKEN_VARIABLE, "env")]);
        s.token_file = Some(file("token", "from-file\nsecond line\n"));
        assert_eq!(resolve(Kind::Cloud, &s).unwrap().token, "from-file");
        s.token_file = Some(file("empty", "\n"));
        assert!(resolve(Kind::Cloud, &s).is_err());
    }

    #[test]
    fn the_netrc_gives_both_for_the_host() {
        let mut s = sources(&[]);
        s.netrc = Some(file(
            "netrc",
            "machine other.org login a password b\nmachine wiki.example.org\n  login me\n  password pw\n",
        ));
        let c = resolve(Kind::Cloud, &s).unwrap();
        assert_eq!((c.user.as_deref(), c.token.as_str()), (Some("me"), "pw"));
    }

    #[test]
    fn the_netrc_falls_back_to_default() {
        let text = "machine a login x password y\ndefault login d password p\n";
        assert_eq!(netrc_entry(text, "z"), Some(("d".into(), "p".into())));
        assert_eq!(netrc_entry(text, "a"), Some(("x".into(), "y".into())));
        assert_eq!(netrc_entry("machine a login x\n", "a"), None);
    }

    #[test]
    fn a_missing_token_or_account_is_an_error_that_names_the_way_out() {
        let e = resolve(Kind::Cloud, &sources(&[])).unwrap_err().to_string();
        assert!(e.contains(TOKEN_VARIABLE));
        let e = resolve(Kind::Cloud, &sources(&[(TOKEN_VARIABLE, "t")]))
            .unwrap_err()
            .to_string();
        assert!(e.contains(USER_VARIABLE));
        assert!(resolve(Kind::Datacenter, &sources(&[(TOKEN_VARIABLE, "t")])).is_ok());
    }

    #[test]
    fn a_kind_picks_the_way_to_prove() {
        let c = Credentials {
            user: Some("me".into()),
            token: "t".into(),
        };
        assert!(matches!(c.auth(Kind::Cloud), Auth::Basic { .. }));
        assert!(matches!(c.auth(Kind::Datacenter), Auth::Bearer(_)));
        assert_eq!(format!("{c:?}"), "Credentials(Some(\"me\"), ***)");
    }
}
