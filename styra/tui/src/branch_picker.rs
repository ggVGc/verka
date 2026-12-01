//! Fuzzy branch pickers: the branch a new interaction's checkout starts
//! from, the branch an existing one is retargeted onto, and the branch a
//! checkout is diffed against.
//!
//! Without a base, a new checkout starts from the linked checkout carried
//! over with `n`, or else from the Workspace's own. Choosing a base branch
//! instead makes the launch a fresh checkout of its own, branched from that
//! branch's tip and integrating back into it.
//!
//! Retargeting lists the branches the interaction worked on before first,
//! choosing one of which returns to it, then every other local branch,
//! choosing one of which rebases onto it.
//!
//! Branches are listed newest commit first, the order the work being picked
//! from was done in, as [`styra_diff::git::branches`] reads them.

use crossterm::event::{KeyCode, KeyEvent};
use styra_ui::fuzzy_list::FuzzyList;
use styra_ui::query::Edit;

/// A list of branches typed at, newest commit first. Each row stands for a
/// branch, or for none at all where a picker offers a way back to no choice.
pub struct BranchPicker {
    pub rows: Vec<String>,
    branches: Vec<Option<String>>,
    purpose: Purpose,
    pub list: FuzzyList,
}

enum Purpose {
    Base,
    /// Which rows name a branch the interaction worked on before, returned
    /// to rather than retargeted onto.
    Retarget(Vec<bool>),
    /// The interaction whose comparison branch is chosen; empty for the new
    /// interaction not yet started.
    Compare(String),
}

pub enum BranchChoice {
    Stay,
    Cancel,
    /// A row of [`BranchPicker::base`]: `None` is its first row, starting
    /// where the launch would without a base.
    Base(Option<String>),
    /// A row of [`BranchPicker::retarget`] naming a branch to rebase onto.
    Retarget(String),
    /// A row of [`BranchPicker::retarget`] naming a previous branch.
    Restore(String),
    /// A row of [`BranchPicker::compare`] for the interaction `id`: `None`
    /// is its first row, the automatic baseline, or for a new interaction
    /// `HEAD` alone.
    Compare {
        id: String,
        branch: Option<String>,
    },
}

impl BranchPicker {
    /// The base of a new interaction's checkout. `default` names where the
    /// launch starts without a choice, when known. The list opens on
    /// `chosen`, the base already picked, if it is listed. `workspace`, the
    /// branch the Workspace's own checkout is on, is listed right below the
    /// first row, ahead of the newest commits.
    pub fn base(
        default: Option<&str>,
        workspace: Option<&str>,
        branches: Vec<String>,
        chosen: Option<&str>,
    ) -> Self {
        let first = match default {
            Some(branch) => format!("Default ({branch})"),
            None => "Default".to_owned(),
        };
        let (rows, values) = first_row_then(first, workspace, branches);
        let row = chosen
            .and_then(|chosen| values.iter().position(|v| v.as_deref() == Some(chosen)))
            .unwrap_or(0);
        Self::new(rows, values, Purpose::Base, row)
    }

    /// The branch to move an interaction to. `previous` is its branch
    /// history, oldest first, and is listed first, most recent first;
    /// `branches` follow it, newest commit first. `current`, the branch it
    /// is on, is neither.
    pub fn retarget(previous: &[String], branches: Vec<String>, current: Option<&str>) -> Self {
        let mut rows = Vec::new();
        let mut values = Vec::new();
        let mut flags = Vec::new();
        for branch in previous.iter().rev() {
            if Some(branch.as_str()) == current || values.contains(&Some(branch.clone())) {
                continue;
            }
            rows.push(format!("{branch} · previous branch"));
            values.push(Some(branch.clone()));
            flags.push(true);
        }
        for branch in branches {
            if Some(branch.as_str()) == current || values.contains(&Some(branch.clone())) {
                continue;
            }
            rows.push(branch.clone());
            values.push(Some(branch));
            flags.push(false);
        }
        Self::new(rows, values, Purpose::Retarget(flags), 0)
    }

    /// A comparison preference belonging to the interaction `id`,
    /// independent of its integration target. The first row restores the
    /// automatic baseline, and `workspace` is listed right below it as for a
    /// base.
    ///
    /// With an empty `id` it is instead a choice for the new interaction not
    /// yet started, kept only by the diff it opens; its first row is then
    /// `HEAD`.
    pub fn compare(id: String, workspace: Option<&str>, branches: Vec<String>) -> Self {
        let first = if id.is_empty() {
            "HEAD (uncommitted changes only)"
        } else {
            "Automatic (integration target or first snapshot)"
        };
        let (rows, values) = first_row_then(first.to_owned(), workspace, branches);
        Self::new(rows, values, Purpose::Compare(id), 0)
    }

    fn new(rows: Vec<String>, branches: Vec<Option<String>>, purpose: Purpose, row: usize) -> Self {
        Self {
            list: FuzzyList::at(&rows, row).keeping_order(),
            rows,
            branches,
            purpose,
        }
    }

    /// What the list is for, said in its border.
    pub fn title(&self) -> &'static str {
        match self.purpose {
            Purpose::Base => " Base branch · newest commits first ",
            Purpose::Retarget(_) => {
                " Retarget onto branch · previous branches, then newest commits "
            }
            Purpose::Compare(_) => " Comparison branch · newest commits first ",
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> BranchChoice {
        match key.code {
            KeyCode::Esc => return BranchChoice::Cancel,
            KeyCode::Enter => {
                if let Some(index) = self.list.selected_row(&self.rows) {
                    let branch = self.branches[index].clone();
                    return match (&self.purpose, branch) {
                        (Purpose::Base, branch) => BranchChoice::Base(branch),
                        (Purpose::Compare(id), branch) => BranchChoice::Compare {
                            id: id.clone(),
                            branch,
                        },
                        (Purpose::Retarget(previous), Some(branch)) if previous[index] => {
                            BranchChoice::Restore(branch)
                        }
                        (Purpose::Retarget(_), Some(branch)) => BranchChoice::Retarget(branch),
                        (Purpose::Retarget(_), None) => BranchChoice::Stay,
                    };
                }
            }
            KeyCode::Down => self.list.next(&self.rows),
            KeyCode::Up => self.list.prev(&self.rows),
            KeyCode::PageDown => self.list.page_down(&self.rows),
            KeyCode::PageUp => self.list.page_up(&self.rows),
            _ => {
                if let Some(edit) = Edit::from_key(key) {
                    self.list.edit(edit);
                }
            }
        }
        BranchChoice::Stay
    }
}

/// A first row standing for no branch, then `branches`, with `workspace`,
/// the branch the Workspace's own checkout is on, moved to the top of them.
fn first_row_then(
    first: String,
    workspace: Option<&str>,
    mut branches: Vec<String>,
) -> (Vec<String>, Vec<Option<String>>) {
    if let Some(index) = workspace.and_then(|w| branches.iter().position(|b| b == w)) {
        let branch = branches.remove(index);
        branches.insert(0, branch);
    }
    let mut rows = vec![first];
    rows.extend(branches.iter().cloned());
    let mut values = vec![None];
    values.extend(branches.into_iter().map(Some));
    (rows, values)
}

#[cfg(test)]
mod tests;
