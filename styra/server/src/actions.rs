//! Durable action auditing. All requests pass through one exhaustive scope
//! classification before dispatch. Adding a request therefore requires an
//! explicit decision about its action history; its payload is serialized whole.

use crate::protocol::Request;
pub(crate) enum Scope<'a> {
    Read,
    Store,
    Session(&'a str),
    Workspace(&'a str),
    All,
}

/// Intentionally no wildcard: new operations cannot silently evade auditing.
pub(crate) fn scope(request: &Request) -> Scope<'_> {
    match request {
        Request::Health
        | Request::ListWorkspaces
        | Request::ListDeletedWorkspaces
        | Request::Workspace { .. }
        | Request::WorkspaceForPath { .. }
        | Request::WorkspaceLaunch { .. }
        | Request::PlanSession(_)
        | Request::ListTemplates { .. }
        | Request::ListModels
        | Request::ListWorktrees { .. }
        | Request::ListTags
        | Request::SessionComposer { .. }
        | Request::Updates { .. }
        | Request::ListInteractions(_)
        | Request::ListSessions { .. }
        | Request::StoredSession { .. }
        | Request::ProviderRaw { .. }
        | Request::TurnAnswer { .. }
        | Request::QuotaLog
        | Request::GenerateIntegrationMessage { .. }
        | Request::GenerateSessionName { .. }
        // A description of the checkout kept beside the Session, regenerable
        // at will, rather than a change to it; and its payload is the whole
        // diff, which the ledger would otherwise copy.
        | Request::GenerateEditReport { .. }
        | Request::EditReport { .. }
        | Request::SessionBranchHistory { .. }
        | Request::SessionRebaseStatus { .. }
        | Request::SessionIntegrationResult { .. }
        | Request::InteractionActions { .. }
        | Request::InteractionProcesses { .. }
        | Request::InteractionDriva { .. }
        | Request::DiffBranches { .. }
        | Request::DiffBase { .. }
        | Request::SnapshotTurnDiff { .. } => Scope::Read,
        Request::CreateSession(request) => match request.checkout_from.as_deref() {
            Some(id) => Scope::Session(id),
            None => Scope::Store,
        },
        Request::ResumeSession(request) => Scope::Session(&request.id),
        Request::DeleteWorkspace { id } | Request::RestoreWorkspace { id } => Scope::Workspace(id),
        Request::RenameWorkspace(request) => Scope::Workspace(&request.id),
        Request::SetWorkspaceGitRepository { workspace_id, .. }
        | Request::SetWorkspaceHostPath { workspace_id, .. }
        | Request::ChangeWorkspaceLaunch { workspace_id, .. } => Scope::Workspace(workspace_id),
        Request::RenameSession(request) => Scope::Session(&request.id),
        Request::SetSessionTags(request) => Scope::Session(&request.id),
        Request::CreateSessionWorktree { id }
        | Request::SetDiffBranch { id, .. }
        | Request::RetargetSession { id, .. }
        | Request::RestoreSessionBranch { id, .. }
        | Request::RebaseSession { id }
        | Request::IntegrateSession { id, .. }
        | Request::ConvertSessionProvider { id }
        | Request::BranchSession { id, .. }
        | Request::SetSessionComposer { id, .. }
        | Request::SendMessage { id, .. }
        | Request::SetSessionSelection { id, .. }
        | Request::SetInteractionWorkingDirectory { id, .. }
        | Request::SetInteractionAutoRetry { id, .. }
        | Request::SetInteractionAutoCommit { id, .. }
        | Request::QueueMessage { id, .. }
        | Request::SendQueuedMessage { id }
        | Request::ClearQueuedMessages { id }
        | Request::InterruptInteraction { id }
        | Request::StopInteraction { id }
        | Request::SetSessionCompleted { id, .. }
        | Request::CloseInteraction { id }
        | Request::LoadInteraction { id }
        | Request::Shell { id }
        | Request::StartProjectAction { id, .. } => Scope::Session(id),
        Request::CleanWorktrees {
            workspace_id: Some(id),
        } => Scope::Workspace(id),
        Request::CleanWorktrees { workspace_id: None } | Request::Shutdown => Scope::All,
        Request::RememberModel { .. }
        | Request::CreateWorkspace(_)
        | Request::TranscribeAudio { .. }
        | Request::AudioRecordingStarted
        | Request::AudioRecordingStopped
        | Request::AudioTranscriptionError { .. } => Scope::Store,
    }
}
