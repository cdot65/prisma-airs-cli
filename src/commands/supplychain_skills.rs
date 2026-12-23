//! `supplychain skills scan <zip>` (DESIGN §25.3): the archive is read and checked before
//! the tenant; then the group, an upload slot, one upload ([`crate::supplychain::upload`]),
//! one create that is never sent twice, and the wait for the verdict. The record is always
//! printed with a derived `verdict`; only ALLOWED (and BLOCKED, unless `--fail-on-block`)
//! exits 0.

use super::Invocation;
use super::modelsec_supply_chain::Noun;
use super::modelsec_write as mw;
use super::redteam::{page_value, value};
use super::redteam_scan::POLL_INTERVAL;
use super::write_common::{self as wc, Contexts};
use crate::cli::ScSkillScanArgs;
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::error::{CliError, Failure as Report, InterruptContext};
use crate::gateway::{views, withhold};
use crate::json::{OValue, number};
use crate::output::{Format, terminal_safe};
use crate::supplychain::upload::{Target, UploadError, checksum};
use crate::walk::{self, Page};
use crate::writes::{self, Change, Failure};
use scm::airs::model_security::models::data_plane::ArtifactScanCreateRequest;
use scm::airs::model_security::{ModelSecurityClient, SupplyChainGroupListOptions};
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

/// The service's archive limit (100 MB, read as MiB: the service has the last word).
const ARCHIVE_LIMIT: u64 = 100 * 1024 * 1024;
/// A ZIP archive with entries starts with a local file header.
const ZIP_MAGIC: &[u8] = b"PK\x03\x04";
const NAME_LIMIT: usize = 256;
const DEFAULT_TIMEOUT: u32 = 600;
const MAX_TIMEOUT: u32 = 3600;
/// How often, and how far apart, a create with an unknown outcome is looked up.
const LOOKUPS: u32 = 3;
const LOOKUP_INTERVAL: Duration = Duration::from_secs(2);
/// The groups an ambiguity error lists.
const LISTED_GROUPS: usize = 20;
const GROUP_PAGE: u32 = 100;

/// The reads in a row that may fail before the wait gives up.
const FAILED_READS: u32 = 3;
/// What a read that starts at the deadline gets.
const LAST_READ: Duration = Duration::from_secs(2);

const NO_SCAN: &str = "No scan was started.";

/// A validated `skills scan`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillScanPlan {
    zip: OsString,
    name: String,
    group: Option<String>,
    /// How long to wait for the verdict; `None`: `--no-wait`.
    timeout: Option<Duration>,
    dry_run: bool,
    fail_on_block: bool,
    format: Option<Format>,
}

/// What an interruption reports before the scan is created.
pub fn no_scan() -> InterruptContext {
    InterruptContext::Context("no scan was started".to_owned())
}

/// Check the flags (exit 2); the archive is read by [`scan`].
pub fn plan(args: &ScSkillScanArgs, format: Option<Format>) -> Result<SkillScanPlan, CliError> {
    if args.no_wait && (args.timeout.is_some() || args.fail_on_block) {
        return Err(CliError::usage(
            "--no-wait cannot be used with --timeout or --fail-on-block: there is no verdict to wait for",
        ));
    }
    if let Some(group) = &args.group {
        crate::modelsec::check_uuid("supply chain group uuid", group)?;
    }
    let name = match &args.name {
        Some(name) => name.clone(),
        None => {
            let file = Path::new(&args.zip)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            match file
                .len()
                .checked_sub(4)
                .and_then(|end| file.split_at_checked(end))
            {
                Some((stem, extension))
                    if !stem.is_empty() && extension.eq_ignore_ascii_case(".zip") =>
                {
                    stem.to_owned()
                }
                _ => file,
            }
        }
    };
    if args.name.is_some() && (name.trim().is_empty() || name.chars().count() > NAME_LIMIT) {
        return Err(CliError::usage(format!(
            "Invalid --name: expected 1-{NAME_LIMIT} characters"
        )));
    }
    let seconds = match args.timeout.as_deref() {
        None => DEFAULT_TIMEOUT,
        Some(text) => Some(text)
            .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|text| text.parse().ok())
            .filter(|seconds| (1..=MAX_TIMEOUT).contains(seconds))
            .ok_or_else(|| {
                CliError::usage(format!(
                    "Invalid --timeout: expected whole seconds from 1 to {MAX_TIMEOUT}"
                ))
            })?,
    };
    Ok(SkillScanPlan {
        zip: args.zip.clone(),
        name,
        group: args.group.clone(),
        timeout: (!args.no_wait).then(|| Duration::from_secs(u64::from(seconds))),
        dry_run: args.dry_run,
        fail_on_block: args.fail_on_block,
        format,
    })
}

fn text(value: &str) -> OValue {
    OValue::String(value.to_owned())
}

fn opt_text(value: Option<&str>) -> OValue {
    value.map_or(OValue::Null, text)
}

/// Read the whole archive once: what is checked is what is uploaded.
fn archive(path: &OsString) -> Result<Vec<u8>, CliError> {
    let bytes = crate::files::read_bytes(path, ARCHIVE_LIMIT)?;
    if !bytes.starts_with(ZIP_MAGIC) {
        return Err(CliError::operational(format!(
            "{} is not a ZIP archive with files in it",
            crate::files::shown(path)
        )));
    }
    Ok(bytes)
}

/// Run `skills scan`.
pub async fn scan(invocation: &mut Invocation, plan: SkillScanPlan) -> Result<(), CliError> {
    let archive = archive(&plan.zip)?;
    let checksum = checksum(&archive);
    if plan.dry_run {
        return dry_run(invocation, &plan, &archive, &checksum);
    }
    let before = Contexts {
        not_sent: no_scan(),
        sent: no_scan(),
    };
    invocation.interrupt = Some(no_scan());
    let (ms, format) = mw::connect(invocation, plan.format)
        .await
        .map_err(|error| before.before(error))?;
    let group = match &plan.group {
        Some(group) => group.clone(),
        None => active_group(invocation, &ms)
            .await
            .map_err(|error| before.before(error))?,
    };
    let slot = wc::send(
        invocation,
        Change::Words("upload slot", "created"),
        Some(NO_SCAN),
        &before,
        || async {
            let options = mw::options()?;
            ms.artifact_scans().create_upload_url(Some(&options)).await
        },
    )
    .await?;
    let id = slot.scan_uuid.clone();
    crate::modelsec::check_uuid("scan uuid", &id).map_err(|_| {
        CliError::operational("The service returned an upload slot without a usable scan ID")
    })?;
    let upload_failed = |error| upload_failed(error, &id);
    let loopback = ms.data_client().endpoint().url().scheme() == "http";
    let target = Target::new(
        &slot.upload_url,
        slot.upload_headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
        loopback,
        &invocation.secrets,
    )
    .map_err(upload_failed)?;
    invocation.output.status(&format!("Scan ID: {id}"));
    invocation.output.status(&format!(
        "Uploading {} ({} bytes)...",
        terminal_safe(&crate::files::shown(&plan.zip)),
        archive.len()
    ));
    target
        .put(&invocation.session, archive)
        .await
        .map_err(upload_failed)?;

    let scan = Scan {
        command: invocation.supply_chain_command(Noun::Scans, &["get", &id]),
        id,
    };
    let created = create(invocation, &ms, &scan, &plan.name, &group, &checksum).await?;
    // From here on an interruption leaves the scan running.
    invocation.interrupt = Some(scan.running());
    let Some(timeout) = plan.timeout else {
        return match print(invocation, &scan, created, format)? {
            Verdict::None => Err(scan.failure("ended without a verdict")),
            Verdict::Pending => {
                invocation.output.status(&format!(
                    "Read the verdict with '{}': 'eval_outcome' counts once 'status' is PARTIALLY_COMPLETED or COMPLETED.",
                    scan.command
                ));
                Ok(())
            }
            Verdict::Allowed | Verdict::Blocked => Ok(()),
        };
    };
    let mut last = created;
    if assess(&last) == Verdict::Pending {
        invocation.output.status("Waiting for the verdict...");
        match poll(invocation, &ms, &scan, timeout, &mut last).await {
            Waited::Terminal(record) => last = record,
            Waited::TimedOut(error) => {
                print(invocation, &scan, last, format)?;
                let seconds = timeout.as_secs();
                let unit = if seconds == 1 { "second" } else { "seconds" };
                let mut details = Vec::new();
                if let Some(error) = error {
                    let failure = invocation.management_error(&error, SINGLE_REQUEST_BUDGET);
                    details.push(format!("The last read failed: {}", failure.message()));
                }
                details.push(scan.check());
                return Err(CliError::Operational(Report {
                    message: format!("Scan {} has no verdict within {seconds} {unit}", scan.id),
                    status: None,
                    details,
                }));
            }
            Waited::Interrupted => return Err(CliError::Interrupted(scan.running())),
            Waited::Failed(error) => {
                let failure = invocation.management_error(&error, SINGLE_REQUEST_BUDGET);
                print(invocation, &scan, last, format)?;
                return Err(with_detail(failure, scan.check()));
            }
        }
    }
    let partial = failed_children(&last);
    let batch = last
        .get("batch_summary")
        .is_some_and(|b| *b != OValue::Null);
    let verdict = print(invocation, &scan, last, format)?;
    if partial && verdict != Verdict::None {
        return Err(scan.failure("is a batch in which some skills could not be scanned"));
    }
    match verdict {
        Verdict::Allowed => {
            invocation.output.success("Verdict: ALLOWED");
            Ok(())
        }
        Verdict::Blocked => {
            let next = if batch {
                invocation.supply_chain_command(Noun::Scans, &["list", "--parent-uuid", &scan.id])
            } else {
                invocation.supply_chain_command(Noun::Scans, &["violations", &scan.id])
            };
            if plan.fail_on_block {
                return Err(CliError::Operational(Report {
                    message: format!("Scan {} was BLOCKED (--fail-on-block)", scan.id),
                    status: None,
                    details: vec![format!("See '{next}'.")],
                }));
            }
            invocation
                .output
                .warning(&format!("⚠ Verdict: BLOCKED. See '{next}'."));
            Ok(())
        }
        Verdict::Pending | Verdict::None => Err(scan.failure("ended without a verdict")),
    }
}

/// How the wait for a verdict ended.
enum Waited {
    /// The record with a final verdict.
    Terminal(OValue),
    /// `--timeout` passed; the error of the last read when it failed.
    TimedOut(Option<scm::Error>),
    Interrupted,
    Failed(scm::Error),
}

/// Read the scan at once and every [`POLL_INTERVAL`] until its verdict is final or
/// `timeout` passed; one read decides at the deadline. Each read has only the time that is
/// left, its SDK retries included. `last` keeps the newest answer.
async fn poll(
    invocation: &mut Invocation,
    ms: &ModelSecurityClient,
    scan: &Scan,
    timeout: Duration,
    last: &mut OValue,
) -> Waited {
    let session = invocation.session.clone();
    let start = tokio::time::Instant::now();
    let mut shown = String::new();
    let mut failures = 0;
    loop {
        if session.is_cancelled() {
            return Waited::Interrupted;
        }
        let left = timeout.saturating_sub(start.elapsed());
        let budget = left.clamp(LAST_READ, SINGLE_REQUEST_BUDGET);
        let failed = match read(ms, &scan.id, budget).await {
            Ok(record) => {
                failures = 0;
                let status = member(&record, "status").to_owned();
                if status != shown {
                    invocation
                        .output
                        .status(&format!("Scan status: {}", terminal_safe(&status)));
                    shown = status;
                }
                if assess(&record) != Verdict::Pending {
                    return Waited::Terminal(record);
                }
                *last = record;
                None
            }
            Err(error) if error.kind() == scm::ErrorKind::Cancelled => {
                return Waited::Interrupted;
            }
            Err(error) => {
                if !passing(&error) {
                    return Waited::Failed(error);
                }
                failures += 1;
                Some(error)
            }
        };
        let elapsed = start.elapsed();
        if elapsed >= timeout {
            // The read that the deadline itself cut short adds nothing.
            return Waited::TimedOut(
                failed.filter(|error| error.kind() != scm::ErrorKind::Deadline),
            );
        }
        if let Some(error) = failed
            && failures > FAILED_READS
        {
            return Waited::Failed(error);
        }
        tokio::select! {
            () = tokio::time::sleep(POLL_INTERVAL.min(timeout - elapsed)) => {}
            () = session.cancelled() => return Waited::Interrupted,
        }
    }
}

/// Whether a failed read of a submitted scan may succeed later: a 5xx, a 429, a lost
/// connection, a timeout, or a 404 (the scan is not visible yet).
fn passing(error: &scm::Error) -> bool {
    match error.kind() {
        scm::ErrorKind::Transport | scm::ErrorKind::Deadline => true,
        _ => matches!(error.status(), Some(404 | 429 | 500..=599)),
    }
}

/// The plan of `--dry-run`; the tenant is not read and nothing is sent.
fn dry_run(
    invocation: &mut Invocation,
    plan: &SkillScanPlan,
    archive: &[u8],
    checksum: &str,
) -> Result<(), CliError> {
    let workspace = invocation
        .supply_chain
        .as_ref()
        .and_then(|scope| scope.workspace.as_deref());
    let doc = OValue::Object(vec![
        ("file".into(), text(&crate::files::shown(&plan.zip))),
        ("bytes".into(), page_number(archive.len())),
        ("checksum_crc32c".into(), text(checksum)),
        ("name".into(), text(&plan.name)),
        ("scsg_uuid".into(), opt_text(plan.group.as_deref())),
        ("workspace".into(), opt_text(workspace)),
    ]);
    views::render_detail(
        &mut invocation.output,
        &doc,
        plan.format.unwrap_or(Format::Pretty),
    )?;
    invocation.output.status("Dry run: nothing was sent.");
    if plan.group.is_none() {
        invocation
            .output
            .status("The scan would use the only active supply chain security group.");
    }
    Ok(())
}

fn page_number(value: usize) -> OValue {
    page_value(&value).unwrap_or(OValue::Null)
}

/// A submitted (or possibly submitted) scan and the command that reads it.
struct Scan {
    id: String,
    command: String,
}

impl Scan {
    fn check(&self) -> String {
        format!("Check it with '{}'.", self.command)
    }

    fn started(&self) -> String {
        format!(
            "scan {} was started and goes on without this command; check it with '{}'",
            self.id, self.command
        )
    }

    fn running(&self) -> InterruptContext {
        InterruptContext::Context(self.started())
    }

    fn failure(&self, what: &str) -> CliError {
        CliError::Operational(Report {
            message: format!("Scan {} {what}", self.id),
            status: None,
            details: vec![self.check()],
        })
    }
}

/// `error` of a scan that exists or may exist, followed by `detail`. The status is a detail
/// line, which brings no `Re-run with --debug` hint: the same command would scan again.
fn with_detail(error: CliError, detail: String) -> CliError {
    match error {
        CliError::Operational(mut failure) => {
            if let Some(status) = failure.status.take() {
                failure.details.insert(0, format!("HTTP {status}"));
            }
            failure.details.push(detail);
            CliError::Operational(failure)
        }
        other => other,
    }
}

/// What a failure between the upload slot and the scan says about scan `id`.
fn not_started(id: &str) -> String {
    format!("{NO_SCAN} The unused scan ID is {id}.")
}

fn upload_failed(error: UploadError, id: &str) -> CliError {
    if error == UploadError::Interrupted {
        return CliError::Interrupted(no_scan());
    }
    CliError::Operational(Report {
        message: format!("The skill archive was not uploaded: {}", error.message()),
        status: None,
        details: vec![not_started(id)],
    })
}

fn member<'a>(record: &'a OValue, key: &str) -> &'a str {
    record.get(key).and_then(OValue::as_str).unwrap_or_default()
}

/// The only active group with skill rules, from a full walk; none or several is an error that lists them.
async fn active_group(
    invocation: &mut Invocation,
    ms: &ModelSecurityClient,
) -> Result<String, CliError> {
    let options = super::walk_options()?.without_response_defaults();
    let walked = walk::walk(
        GROUP_PAGE,
        0,
        |skip, limit| {
            let mut query = SupplyChainGroupListOptions::default();
            query.skip = Some(skip);
            query.limit = Some(limit);
            let options = options.clone();
            async move {
                let answer = page_value(
                    &ms.supply_chain_security_groups()
                        .list(&query, Some(&options))
                        .await?,
                )?;
                Ok(Page::new(
                    answer
                        .get("supply_chain_security_groups")
                        .and_then(OValue::as_array)
                        .unwrap_or_default()
                        .to_vec(),
                    walk::total_of(
                        answer
                            .get("pagination")
                            .and_then(|pagination| number(pagination, "total_items")),
                    ),
                ))
            }
        },
        |row| crate::json::to_compact(row).map_or(0, |text| text.len()),
        |row| Some(member(row, "uuid").to_owned()).filter(|id| !id.is_empty()),
    )
    .await
    .map_err(|error| invocation.management_error(&error, WALK_BUDGET))?;
    let mut rows = walked.rows;
    // A group with model rules only cannot judge a skill.
    rows.retain(|row| {
        member(row, "state") == "ACTIVE"
            && row.get("is_tombstone") != Some(&OValue::Bool(true))
            && number(row, "total_skill_rule_count") != Some(0.0)
    });
    for row in &mut rows {
        withhold::apply(row, &withhold::PLAIN, &invocation.secrets);
    }
    let label = |row: &OValue| {
        format!(
            "{}  {}",
            terminal_safe(member(row, "uuid")),
            terminal_safe(member(row, "name"))
        )
    };
    let failure = |message: &str, details: Vec<String>| {
        CliError::Operational(Report {
            message: message.to_owned(),
            status: None,
            details,
        })
    };
    match rows.as_slice() {
        [] => Err(failure(
            "No active supply chain security group has skill rules; pass --group <uuid>",
            vec![format!(
                "List them with '{}'.",
                invocation.supply_chain_command(Noun::Groups, &["list"])
            )],
        )),
        [row] => {
            invocation
                .output
                .status(&format!("Supply chain security group: {}", label(row)));
            Ok(member(row, "uuid").to_owned())
        }
        rows => {
            let mut details: Vec<String> = rows.iter().take(LISTED_GROUPS).map(label).collect();
            if rows.len() > LISTED_GROUPS {
                details.push(format!("and {} more", rows.len() - LISTED_GROUPS));
            }
            Err(failure(
                "More than one active supply chain security group; pass --group <uuid>",
                details,
            ))
        }
    }
}

/// `GET /v1/artifact-scans/<id>`; an answer about another scan is refused as unreadable.
async fn read(ms: &ModelSecurityClient, id: &str, budget: Duration) -> scm::Result<OValue> {
    let options = scm::RequestOptions::with_timeout(budget)?.without_response_defaults();
    let record = page_value(&ms.artifact_scans().get(id, Some(&options)).await?)?;
    if member(&record, "uuid").eq_ignore_ascii_case(id) {
        Ok(record)
    } else {
        Err(scm::Error::new(scm::ErrorKind::Decode))
    }
}

/// Create the scan with one request (its single 401 replay aside: a 401 processed
/// nothing). An unknown or unreadable outcome is settled by reading the scan ID.
async fn create(
    invocation: &mut Invocation,
    ms: &ModelSecurityClient,
    scan: &Scan,
    name: &str,
    group: &str,
    checksum: &str,
) -> Result<OValue, CliError> {
    let body = wc::body(
        serde_json::json!({
            "name": name,
            "artifact_type": "SKILL",
            "channel": "API",
            "scsg_uuid": group,
            "upload": {"scan_uuid": scan.id, "checksum_crc32c": checksum},
        }),
        "POST",
        "/v1/artifact-scans",
        ArtifactScanCreateRequest::parse,
    )
    .map_err(|error| with_detail(error, not_started(&scan.id)))?;
    let maybe = InterruptContext::Context(format!(
        "scan {} may have been started; check it with '{}'",
        scan.id, scan.command
    ));
    invocation.interrupt = Some(maybe.clone());
    let answer = writes::attempt(|| async {
        let options = mw::options()?;
        ms.artifact_scans().create(&body, Some(&options)).await
    })
    .await;
    let error = match answer {
        Ok(record) => {
            let record = value(&record)?;
            if member(&record, "uuid").eq_ignore_ascii_case(&scan.id) {
                return Ok(record);
            }
            return Err(scan.failure("was answered with another scan's record"));
        }
        Err(error) => error,
    };
    let lines = writes::Hinted(Change::Words("scan", "started"), None);
    let failure = writes::in_contexts(
        writes::describe(&error, lines, &invocation.secrets),
        &no_scan(),
        &maybe,
    );
    if !matches!(
        writes::classify(&error),
        Failure::Unknown | Failure::Unreadable
    ) {
        return Err(match failure {
            CliError::Operational(mut failure) => {
                failure.details.push(not_started(&scan.id));
                CliError::Operational(failure)
            }
            other => other,
        });
    }
    invocation.output.status(&format!(
        "The answer to the scan request was lost; looking up scan {}...",
        scan.id
    ));
    let session = invocation.session.clone();
    for attempt in 0..LOOKUPS {
        if attempt > 0 {
            tokio::select! {
                () = tokio::time::sleep(LOOKUP_INTERVAL) => {}
                () = session.cancelled() => return Err(CliError::Interrupted(maybe)),
            }
        }
        match read(ms, &scan.id, SINGLE_REQUEST_BUDGET).await {
            Ok(record) => return Ok(record),
            Err(error) if error.kind() == scm::ErrorKind::Cancelled => {
                return Err(CliError::Interrupted(maybe));
            }
            Err(_) => {}
        }
    }
    Err(with_detail(
        failure,
        format!("{} Do so before scanning again.", scan.check()),
    ))
}

/// The answer to "may this skill be used?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Allowed,
    Blocked,
    /// Not final yet.
    Pending,
    /// The scan ended without an answer.
    None,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Allowed => "ALLOWED",
            Self::Blocked => "BLOCKED",
            Self::Pending => "PENDING",
            Self::None => "NONE",
        }
    }
}

/// The verdict of a scan record: final from `PARTIALLY_COMPLETED` on. A batch is BLOCKED
/// when one of its skills is, and ALLOWED only when every one is.
fn assess(record: &OValue) -> Verdict {
    let complete = match member(record, "status") {
        "COMPLETED" => true,
        "PARTIALLY_COMPLETED" => false,
        "FAILED" => return Verdict::None,
        _ => return Verdict::Pending,
    };
    let outcome = member(record, "eval_outcome");
    let undecided = if complete {
        Verdict::None
    } else {
        Verdict::Pending
    };
    if let Some(batch) = record
        .get("batch_summary")
        .filter(|batch| **batch != OValue::Null)
    {
        let count = |key| number(batch, key);
        let total = count("total").filter(|total| *total > 0.0);
        return match (count("blocked"), outcome) {
            (Some(blocked), _) if blocked > 0.0 => Verdict::Blocked,
            (_, "BLOCKED") => Verdict::Blocked,
            (Some(_), "" | "ALLOWED" | "PENDING")
                if total.is_some() && count("allowed") == total && count("failed") == Some(0.0) =>
            {
                Verdict::Allowed
            }
            _ => undecided,
        };
    }
    match outcome {
        "ALLOWED" => Verdict::Allowed,
        "BLOCKED" => Verdict::Blocked,
        _ => undecided,
    }
}

/// Whether some skills of a batch failed.
fn failed_children(record: &OValue) -> bool {
    record
        .get("batch_summary")
        .and_then(|batch| number(batch, "failed"))
        .is_some_and(|failed| failed > 0.0)
}

/// The record with its `verdict` first, written before any failure is reported.
fn print(
    invocation: &mut Invocation,
    scan: &Scan,
    mut record: OValue,
    format: Format,
) -> Result<Verdict, CliError> {
    let verdict = assess(&record);
    withhold::apply(&mut record, &withhold::PLAIN, &invocation.secrets);
    if let OValue::Object(members) = &mut record {
        members.retain(|(key, _)| key != "verdict");
        members.insert(0, ("verdict".into(), text(verdict.as_str())));
    }
    views::render_detail(&mut invocation.output, &record, format)?;
    // A write failure or a signal during the write names the scan.
    if let Some(signals) = invocation.output.signals() {
        signals.set_output_note(scan.started());
    }
    invocation.output.commit_data()?;
    Ok(verdict)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(text: &str) -> Verdict {
        assess(&crate::json::parse(text).unwrap())
    }

    #[test]
    fn a_verdict_is_final_only_with_a_final_status() {
        for (text, expected) in [
            (
                r#"{"status":"ANALYZING","eval_outcome":"ALLOWED"}"#,
                Verdict::Pending,
            ),
            (
                r#"{"status":"NEW_STATUS","eval_outcome":"ALLOWED"}"#,
                Verdict::Pending,
            ),
            (r#"{"eval_outcome":"ALLOWED"}"#, Verdict::Pending),
            (r#"{"status":"PARTIALLY_COMPLETED"}"#, Verdict::Pending),
            (
                r#"{"status":"PARTIALLY_COMPLETED","eval_outcome":"BLOCKED"}"#,
                Verdict::Blocked,
            ),
            (
                r#"{"status":"PARTIALLY_COMPLETED","eval_outcome":"ERROR"}"#,
                Verdict::Pending,
            ),
            (
                r#"{"status":"COMPLETED","eval_outcome":"ERROR"}"#,
                Verdict::None,
            ),
            (
                r#"{"status":"COMPLETED","eval_outcome":"ALLOWED"}"#,
                Verdict::Allowed,
            ),
            (
                r#"{"status":"COMPLETED","eval_outcome":"PENDING"}"#,
                Verdict::None,
            ),
            (
                r#"{"status":"FAILED","eval_outcome":"BLOCKED"}"#,
                Verdict::None,
            ),
            // A batch summary that says nothing usable is not a pass.
            (
                r#"{"status":"COMPLETED","eval_outcome":"ALLOWED","batch_summary":{}}"#,
                Verdict::None,
            ),
        ] {
            assert_eq!(verdict(text), expected, "{text}");
        }
    }
}
