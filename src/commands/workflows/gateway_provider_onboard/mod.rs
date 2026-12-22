//! `airs workflows gateway-provider-onboard` (visible alias `gateway-model-onboard`,
//! issue #8): onboard an AI Gateway provider integration and expose raw upstream models in
//! one or more workspaces, the manual sequence of `docs-site/docs/commands/gateway.md`
//! ("Onboarding a provider integration and model") as one guided command.
//!
//! Steps, each a [`StepReceipt`](super::StepReceipt):
//! 1. resolve the workspaces (admin-plane list: UUID, slug or unique display name) and the
//!    provider catalog entry (`--ai-provider` slug or name, `openai` also matching
//!    `open-ai`; or `--ai-provider-id`);
//! 2. add the `--base-url` hostname to the egress allowlist when it is absent;
//! 3. create the integration (credential from `--key-file`, `--key-stdin` or the hidden
//!    prompt, never argv) or reuse `--existing-integration`;
//! 4. enable the `--model` ids; unless `--keep-catalog-models`, set `allow_all_models:
//!    false` and disable every other enabled model (`PUT /integrations/{id}/models` only
//!    changes the slugs it lists);
//! 5. bind the workspaces, preserving other bindings, with a default provider named after
//!    the integration; global access (the integration is enabled for every workspace
//!    created in the future) is off for a new integration and kept, limits included, for
//!    a reused one, unless `--global-access` says otherwise;
//! 6. verify that each workspace's data plane lists the provider: a row with the slug, of
//!    this integration and not archived; a truncated list leaves the step `unknown`,
//!    never `failed` as missing.
//!
//! Everything that needs no tenant is checked during planning (exit 2, nothing sent).
//! The run reads first, asks one confirmation that summarises every planned change
//! (unless `--force`; `--dry-run` stops after the reads), then writes once each without
//! retries. A stop after the first write prints the receipt with `resumeCommands`.
//!
//! The offline checks ([`plan()`]) live in `plan.rs`, the receipt and the commands it
//! prints in `render.rs`, the stored global access in `global_access.rs`, and the run
//! itself in `exec.rs`.

mod exec;
mod global_access;
mod plan;
mod render;

pub use exec::run;
pub use plan::{GatewayProviderOnboardPlan, plan};

#[cfg(test)]
mod tests;
