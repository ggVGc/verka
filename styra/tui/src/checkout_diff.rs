//! An interaction’s checkout diffed against its saved comparison branch,
//! integration target, or first recorded snapshot.

use styra_diff::{CheckoutDiff, DiffTarget};
use styra_protocol::InteractionSummary;
use styra_server::Client;

/// Resolve the baseline when diff mode opens: the server's merge base with
/// the saved comparison branch or integration target, or else the first
/// snapshot, including any work that was uncommitted when it was recorded.
pub fn target(client: &Client, interaction: &InteractionSummary) -> anyhow::Result<DiffTarget> {
    let checkout = interaction
        .checkout
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("this interaction has no Git checkout to diff"))?;
    let base = client.diff_base(&interaction.id)?.ok_or_else(|| {
        anyhow::anyhow!("this interaction has no target branch or snapshot to diff against")
    })?;
    Ok(DiffTarget {
        worktree: checkout.worktree.clone(),
        branch: checkout.branch.clone(),
        branch_point: base.branch.is_some(),
        base_branch: Some(base.branch.unwrap_or_else(|| "first snapshot".into())),
        base: base.base,
    })
}

/// The diff of `target` to show as the view opens: `shown` read again where it
/// is of the same comparison, so that coming back to the view — after
/// following a marked line to the message it was sent with, say — finds it on
/// the same file, line and scroll; else a fresh read.
pub fn reopen(shown: Option<CheckoutDiff>, target: DiffTarget) -> CheckoutDiff {
    match shown {
        Some(mut diff) if diff.target() == Some(&target) => {
            diff.refresh();
            diff
        }
        _ => read(target),
    }
}

/// A fresh read of `target`, opened on its file list.
pub fn read(target: DiffTarget) -> CheckoutDiff {
    let mut diff = CheckoutDiff::read(target);
    diff.show_files();
    diff
}

/// The checkout a new interaction is about to start in — the Workspace's own,
/// or the linked one it is carried over from — diffed against where its
/// history left `base`, or with none against `HEAD`. Read on this host, there
/// being no Session yet for the server to resolve a baseline for.
pub fn new_interaction_target(
    directory: &std::path::Path,
    base: Option<&str>,
) -> anyhow::Result<DiffTarget> {
    styra_diff::git::target(directory, base).map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests;
