//! Secret-bearing parse error redaction (D91).

use super::{Cli, command};
use clap::CommandFactory;
use std::ffi::OsString;

/// The tenant subcommands whose arguments may hold a secret (D91).
const SECRET_BEARING: [&str; 3] = ["create", "set", "unset"];

/// The flags of [`SECRET_BEARING`] commands that take no value.
const VALUELESS_FLAGS: [&str; 2] = ["--stdin", "--client-secret-stdin"];

/// Whether `flag` (the part clap quotes, before any `=`) is a long option name of some
/// command, or a dropped TypeScript one (`--config`, D84): such a name is not a secret,
/// and clap's own message for it quotes nothing else.
fn known_option(flag: &str) -> bool {
    fn walk(command: &clap::Command, flag: &str) -> bool {
        command.get_arguments().any(|arg| {
            arg.get_long_and_visible_aliases()
                .into_iter()
                .flatten()
                .any(|long| flag.strip_prefix("--") == Some(long))
        }) || command.get_subcommands().any(|sub| walk(sub, flag))
    }
    matches!(flag, "--config" | "--help" | "--version") || walk(&command(), flag)
}

/// The `tenant` leaf a command line runs, when it is one of [`SECRET_BEARING`].
fn secret_bearing_leaf(args: &[OsString]) -> Option<&'static str> {
    let matches = Cli::command()
        .ignore_errors(true)
        .try_get_matches_from(args)
        .ok()?;
    let ("tenant", tenant) = matches.subcommand()? else {
        return None;
    };
    let name = tenant.subcommand_name()?;
    SECRET_BEARING.into_iter().find(|leaf| *leaf == name)
}

/// How many positional arguments `leaf` declares and how many the command line gave
/// (counted by re-parsing with a hidden catch-all for the excess).
fn positional_counts(args: &[OsString], leaf: &str) -> (usize, usize) {
    const EXCESS: &str = "__excess";
    let mut command = Cli::command();
    let declared: Vec<String> = command
        .find_subcommand_mut("tenant")
        .and_then(|tenant| tenant.find_subcommand_mut(leaf))
        .map(|leaf| {
            leaf.get_positionals()
                .map(|arg| arg.get_id().to_string())
                .collect()
        })
        .unwrap_or_default();
    let command = command.mut_subcommand("tenant", |tenant| {
        tenant.mut_subcommand(leaf, |leaf| {
            leaf.arg(
                clap::Arg::new(EXCESS)
                    .num_args(1..)
                    .action(clap::ArgAction::Append)
                    .hide(true),
            )
        })
    });
    let given = command
        .ignore_errors(true)
        .try_get_matches_from(args)
        .ok()
        .and_then(|matches| {
            let leaf_matches = matches
                .subcommand_matches("tenant")?
                .subcommand_matches(leaf)?;
            let count = |id: &str| {
                leaf_matches
                    .get_raw(id)
                    .map_or(0, std::iter::Iterator::count)
            };
            Some(declared.iter().map(|id| count(id)).sum::<usize>() + count(EXCESS))
        })
        .filter(|given| *given > declared.len())
        .unwrap_or(declared.len() + 1);
    (declared.len(), given)
}

/// A clap parse error of `tenant create|set|unset` rewritten so that no argument value
/// reaches stderr (D91): such a value is often a secret typed in the wrong place.
/// `None` keeps clap's own rendering (every other command and error kind).
///
/// - An excess positional: `too many arguments for '<leaf>'. Expected N argument(s) but got M.`
///   (the TypeScript text).
/// - `--stdin=<value>` or `--client-secret-stdin=<value>`: `option '<flag>' does not take a value`.
/// - Any other unknown argument that is not a known option name ([`known_option`]):
///   `unknown option for '<leaf>' (not shown, as it may be a secret); to pass a value that starts with '-', put '--' before it`.
///   A known name (`--config`, `--tsg-id=<value>` on `set`) keeps clap's message, which
///   quotes only the name.
///
/// The usage line and `For more information, try '--help'.` follow, as clap prints them.
pub fn redacted_parse_error(args: &[OsString], error: &clap::Error) -> Option<clap::Error> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    let kind = error.kind();
    if !matches!(kind, ErrorKind::UnknownArgument | ErrorKind::TooManyValues) {
        return None;
    }
    let leaf = secret_bearing_leaf(args)?;
    let invalid = match error.get(ContextKind::InvalidArg) {
        Some(ContextValue::String(text)) => text.clone(),
        _ => String::new(),
    };
    let flag = invalid
        .split(['=', ' '])
        .next()
        .and_then(|flag| VALUELESS_FLAGS.into_iter().find(|known| *known == flag));
    let message = match (kind, flag) {
        (ErrorKind::TooManyValues, Some(flag)) => {
            format!("option '{flag}' does not take a value")
        }
        (ErrorKind::UnknownArgument, _) if known_option(&invalid) => return None,
        (ErrorKind::UnknownArgument, _) if !invalid.is_empty() && !invalid.starts_with('-') => {
            let (expected, given) = positional_counts(args, leaf);
            format!(
                "too many arguments for '{leaf}'. Expected {expected} argument{} but got {given}.",
                if expected == 1 { "" } else { "s" }
            )
        }
        _ => format!(
            "unknown option for '{leaf}' (not shown, as it may be a secret); to pass a value that starts with '-', put '--' before it"
        ),
    };
    let mut root = command();
    let mut leaf_command = root
        .find_subcommand_mut("tenant")
        .and_then(|tenant| tenant.find_subcommand_mut(leaf))
        .map(std::mem::take)?;
    Some(clap::Error::raw(kind, message).format(&mut leaf_command))
}
