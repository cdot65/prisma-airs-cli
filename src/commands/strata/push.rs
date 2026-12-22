//! The candidate push that `airs strata commit` and `airs workflows strata-deploy --commit`
//! share: its local checks, the push and the wait for its job as two calls (so the job ID
//! is known as soon as the push is accepted), and the recovery commands both print.

use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::error::{CliError, InterruptContext, Operation};
use crate::modelsec::uv::shell_word;
use crate::output::terminal_safe;
use crate::store::PROGRAM;
use crate::strata::{map_error, read_options};
use crate::tenant::config::js_trim;
use crate::writes::{Failure, classify};
use scm::strata::operations::models::candidate_push::{
    CandidatePushRequestModel, CandidatePushResponseModel,
};
use scm::strata::operations::models::jobs::JobStatusResponse;
use scm::strata::{JobPollOptions, StrataClient};
use std::time::Duration;

// ---------------------------------------------------------------------------
// Local checks
// ---------------------------------------------------------------------------

/// The commit description the service accepts (exit 2 otherwise).
pub fn check_description(description: &str) -> Result<(), CliError> {
    if description.trim().is_empty()
        || description.chars().count() > 255
        || description.chars().any(char::is_control)
    {
        return Err(CliError::usage(
            "Invalid --description: commit description must be 1-255 characters without control characters",
        ));
    }
    Ok(())
}

/// The admins of `--admin` (exit 2 for a control character).
pub fn parse_admins(raw: &[String]) -> Result<Vec<String>, CliError> {
    let admins = parse_names(raw);
    if admins.iter().any(|a| a.chars().any(char::is_control)) {
        return Err(CliError::usage(
            "Invalid --admin: admin principal must be non-empty without control characters",
        ));
    }
    Ok(admins)
}

/// Folder or admin names from repeated flags. A comma separates names; `\,` is a comma
/// inside a name and `\\` a backslash. Every other character, quotes and a backslash before
/// anything else included, is itself. Names are trimmed and empty ones dropped.
/// [`escape_name`] is the inverse.
pub fn parse_names(raw: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for entry in raw {
        let mut name = String::new();
        let mut chars = entry.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' => name.push(chars.next_if(|n| matches!(n, ',' | '\\')).unwrap_or('\\')),
                ',' => names.push(std::mem::take(&mut name)),
                c => name.push(c),
            }
        }
        names.push(name);
    }
    names
        .iter()
        .map(|name| js_trim(name).to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// `name` as one value of a flag that [`parse_names`] reads.
fn escape_name(name: &str) -> String {
    name.replace('\\', "\\\\").replace(',', "\\,")
}

// ---------------------------------------------------------------------------
// Recovery commands
// ---------------------------------------------------------------------------

/// `flag value` as two words, or `flag=value` as one when the value starts with `-` (clap
/// would take a separate `-…` word for a flag).
pub fn push_option(words: &mut Vec<String>, flag: &str, value: &str) {
    if value.starts_with('-') {
        words.push(format!("{flag}={value}"));
    } else {
        words.push(flag.to_owned());
        words.push(value.to_owned());
    }
}

/// One `flag` per folder or admin name, escaped for [`parse_names`].
pub fn push_names(words: &mut Vec<String>, flag: &str, names: &[String]) {
    for name in names {
        push_option(words, flag, &escape_name(name));
    }
}

/// The first words of every recovery or hint command: `airs`, then `--tenant <name>` when
/// the run's tenant is known (the resolved tenant once it is loaded, else an explicit
/// `--tenant`). A command pasted later must reach the tenant this run used, whatever tenant
/// `airs tenant switch` has made active since.
pub fn program_words(tenant: Option<&str>) -> Vec<String> {
    let mut words = vec![PROGRAM.to_owned()];
    if let Some(name) = tenant {
        push_option(&mut words, "--tenant", name);
    }
    words
}

/// `words` as one POSIX shell command line (each word quoted when it needs to be).
pub fn command_line(words: &[String]) -> String {
    words
        .iter()
        .map(|word| shell_word(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `airs --tenant <name> strata jobs <args>`.
fn jobs_words(tenant: &str, args: &[&str]) -> Vec<String> {
    let mut words = program_words(Some(tenant));
    words.extend(["strata", "jobs"].map(str::to_owned));
    words.extend(args.iter().map(|&arg| arg.to_owned()));
    words
}

/// The command that waits for `job_id`, with the bounds of `wait` when the run had them.
pub fn wait_command(tenant: &str, job_id: &str, wait: Option<JobWait>) -> String {
    let mut words = jobs_words(tenant, &["wait", job_id]);
    if let Some(wait) = wait {
        let seconds = |bound: Duration| bound.as_secs().to_string();
        push_option(&mut words, "--timeout", &seconds(wait.timeout));
        push_option(&mut words, "--poll-interval", &seconds(wait.poll_interval));
    }
    command_line(&words)
}

// ---------------------------------------------------------------------------
// Push and wait
// ---------------------------------------------------------------------------

/// The bounds of `--wait`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobWait {
    pub timeout: Duration,
    pub poll_interval: Duration,
}

/// A push that failed, or whose job was not seen to succeed.
pub struct PushFailure {
    /// The failure to report. Unless nothing was pushed, it says what became of the push
    /// and names `recovery`.
    pub error: CliError,
    /// The job, once the push was accepted.
    pub job_id: Option<String>,
    /// The command to run next, which never pushes. `None`: nothing was pushed, so the
    /// push itself can be repeated.
    pub recovery: Option<String>,
}

impl PushFailure {
    fn nothing_pushed(error: CliError) -> Self {
        Self {
            error,
            job_id: None,
            recovery: None,
        }
    }

    /// `error` followed by `The push<rest>`, or an interruption that reads `the push<rest>`.
    fn pushed(
        invocation: &mut Invocation,
        error: CliError,
        rest: &str,
        job_id: Option<String>,
        recovery: String,
    ) -> Self {
        let context = record(invocation, rest);
        let error = match error {
            CliError::Interrupted(_) => CliError::Interrupted(context),
            CliError::Operational(mut failure) => {
                // As a detail line the status brings no `Re-run with --debug` hint: running
                // the same command again would push again.
                if let Some(status) = failure.status.take() {
                    failure.details.insert(0, format!("HTTP {status}"));
                }
                failure.details.push(format!("The push{rest}"));
                CliError::Operational(failure)
            }
            other => other,
        };
        Self {
            error,
            job_id,
            recovery: Some(recovery),
        }
    }
}

/// From now on an interruption of the run, and a failure to write its output, say `the
/// push<rest>`. Returns that interruption.
fn record(invocation: &mut Invocation, rest: &str) -> InterruptContext {
    // A job ID is server text, and an interruption is printed as it is.
    let text = terminal_safe(&format!("the push{rest}")).into_owned();
    if let Some(signals) = invocation.output.signals() {
        signals.set_output_note(text.clone());
    }
    let context = InterruptContext::Context(text);
    invocation.interrupt = Some(context.clone());
    context
}

/// Fail closed: a finished job is a success only when its result is `OK`. `what` starts the
/// message (`Job`, `Commit job`).
pub fn check_result(
    invocation: &Invocation,
    what: &str,
    job_id: &str,
    job: &JobStatusResponse,
) -> Result<(), CliError> {
    match job.data.first() {
        Some(entry) if !entry.result_str.trim().eq_ignore_ascii_case("OK") => {
            let result = invocation.secrets.scrub(&entry.result_str);
            Err(CliError::operational(format!(
                "{what} {job_id} finished with result '{result}'"
            )))
        }
        _ => Ok(()),
    }
}

/// Push the candidate configuration once and, with `wait`, wait for its job: the SDK's
/// `commit_and_wait` as its two calls, so that every failure after the push names the job.
/// From the moment the push is accepted, an interruption of the run and a failure to write
/// its output name it too.
pub async fn push(
    invocation: &mut Invocation,
    strata: &StrataClient,
    request: &CandidatePushRequestModel,
    wait: Option<JobWait>,
    tenant: &str,
) -> Result<(CandidatePushResponseModel, Option<JobStatusResponse>), PushFailure> {
    let opts = read_options().map_err(PushFailure::nothing_pushed)?;
    let list = command_line(&jobs_words(tenant, &["list"]));
    let look = format!("Look for its job with `{list}` before pushing again.");

    let response = strata.commit(request, Some(&opts)).await.map_err(|e| {
        let error = map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET);
        let outcome = match classify(&e) {
            Failure::Rejected(_) | Failure::Local | Failure::Interrupted { sent: false } => {
                return PushFailure::nothing_pushed(error);
            }
            Failure::Unknown | Failure::Interrupted { sent: true } => {
                "may have been accepted (outcome unknown)"
            }
            Failure::Unreadable => "was accepted, but its job ID could not be read",
        };
        PushFailure::pushed(
            invocation,
            error,
            &format!(" {outcome}. {look}"),
            None,
            list.clone(),
        )
    })?;
    if !response.success {
        let message = invocation.secrets.scrub(&response.message).to_owned();
        return Err(PushFailure::pushed(
            invocation,
            CliError::operational(format!("Strata did not accept the push: {message}")),
            &format!(" was answered with success=false. {look}"),
            None,
            list,
        ));
    }
    let job_id = invocation.secrets.scrub(&response.job_id).to_owned();
    if job_id.trim().is_empty() {
        return Err(PushFailure::pushed(
            invocation,
            CliError::operational("Strata returned no job ID for the push"),
            &format!(" was accepted. {look}"),
            None,
            list,
        ));
    }

    let follow = wait_command(tenant, &job_id, wait);
    let accepted = format!(
        " was accepted as commit job {job_id}; do not push again. Wait for it with `{follow}`."
    );
    record(invocation, &accepted);
    let Some(bounds) = wait else {
        return Ok((response, None));
    };
    let poll = JobPollOptions::new()
        .timeout(bounds.timeout)
        .poll_interval(bounds.poll_interval);
    let job = match strata
        .wait_for_job(&response.job_id, &poll, Some(&opts))
        .await
    {
        Ok(job) => job,
        Err(e) => {
            let error = map_error(invocation, &e, Operation::Read, bounds.timeout);
            return Err(PushFailure::pushed(
                invocation,
                error,
                &accepted,
                Some(job_id),
                follow,
            ));
        }
    };
    if let Err(error) = check_result(invocation, "Commit job", &job_id, &job) {
        let inspect = command_line(&jobs_words(tenant, &["get", &job_id]));
        return Err(PushFailure::pushed(
            invocation,
            error,
            &format!(
                " was accepted, but its job did not succeed; waiting again does not help. See the job with `{inspect}`, and correct the cause before pushing again."
            ),
            Some(job_id),
            inspect,
        ));
    }
    Ok((response, Some(job)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_comma_separates_names_unless_it_is_escaped() {
        for (raw, expected) in [
            (r"Texas, Prisma Access", vec!["Texas", "Prisma Access"]),
            (r"Austin\, TX,Dallas", vec!["Austin, TX", "Dallas"]),
            (r"CORP\ops", vec![r"CORP\ops"]),
            (r"a\\,b", vec![r"a\", "b"]),
            (r"end\", vec![r"end\"]),
            // Quotes and brackets do not hide a comma.
            ("O'Brien,[x,y]", vec!["O'Brien", "[x", "y]"]),
            (" , ", vec![]),
        ] {
            assert_eq!(parse_names(&names(&[raw])), names(&expected), "{raw}");
        }
    }

    #[test]
    fn escaped_names_parse_back() {
        for name in [
            "Texas",
            "Austin, TX",
            r"a\,b",
            r"a\\,,b\",
            r"CORP\ops",
            "O'Brien, \"Q\" [x",
        ] {
            assert_eq!(parse_names(&[escape_name(name)]), names(&[name]));
        }
    }

    #[test]
    fn a_description_is_1_to_255_characters_without_control_characters() {
        for good in ["x", &"é".repeat(255)] {
            assert!(check_description(good).is_ok(), "{good}");
        }
        for bad in ["", "  ", "a\nb", &"x".repeat(256)] {
            assert!(
                matches!(check_description(bad), Err(CliError::Usage(_))),
                "{bad:?}"
            );
        }
    }

    /// A signal after the push was answered, but before the output is written, reaches no SDK
    /// call: the run then reports `Invocation::interrupt`.
    #[tokio::test]
    async fn an_accepted_push_is_recorded_for_a_later_interruption() {
        use crate::clients::StrataClients;
        use crate::tenant::config::{ConfigValue, TenantConfig};
        use axum::{Json, Router, routing::post};

        let app = Router::new().route(
            "/config/operations/v1/config-versions/candidate:push",
            post(|| async {
                Json(serde_json::json!({"success": true, "job_id": "77", "message": "queued"}))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });

        let (output, _, _) = crate::output::testing::capture(false);
        let mut invocation = Invocation::new(output, None);
        let signals = std::sync::Arc::new(crate::signals::SignalState::default());
        invocation.output.attach_signals(signals.clone());
        let config = TenantConfig::from_values([
            ("strataEndpoint", ConfigValue::Text(base)),
            (
                "strataBearerToken",
                ConfigValue::Text("FAKE-BEARER-77".into()),
            ),
        ]);
        let clients = StrataClients::build(
            &config,
            None,
            &invocation.session,
            &invocation.secrets,
            None,
        )
        .ok()
        .unwrap();
        let request = CandidatePushRequestModel::builder()
            .folders(names(&["Texas"]))
            .description("d".to_owned())
            .admin(names(&["all"]))
            .build()
            .unwrap();
        let pushed = push(&mut invocation, &clients.strata, &request, None, "prod").await;
        assert!(pushed.is_ok());
        let text = "the push was accepted as commit job 77; do not push again. Wait for it with `airs --tenant prod strata jobs wait 77`.";
        assert_eq!(
            invocation.interrupt,
            Some(InterruptContext::Context(text.to_owned()))
        );
        assert_eq!(signals.output_note().as_deref(), Some(text));
    }
}
