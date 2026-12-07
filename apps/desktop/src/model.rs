//! What the server sends and receives, mirroring `packages/shared/src/{api,planning}.ts`.
//! Dates stay as the server's ISO strings; screens parse them where they need a time.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub app: String,
    pub needs_setup: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub level: String,
    pub field: String,
    pub subjects: Vec<String>,
    pub goals: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub profile: Option<Profile>,
    /// The server's owner: invite codes and accounts. Older servers don't send it.
    #[serde(default)]
    pub is_admin: bool,
}

/// A new invite code, shown once to the admin.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub expires_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    pub id: String,
    pub name: String,
    pub email: String,
    pub is_admin: bool,
    pub image_bytes: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUsers {
    pub users: Vec<AdminUser>,
    pub max_users: u32,
    pub image_quota_bytes: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Session {
    pub token: String,
    pub user: User,
}

// ── Notes ───────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    #[serde(
        rename = "imageLayout",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub image_layout: Option<ImageLayout>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ImageLayout {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<ImageCrop>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImageCrop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
}

/// Every note and the [[links]] between them (`/api/notes/graph`).
#[derive(Clone, Debug, Deserialize)]
pub struct NoteGraph {
    pub notes: Vec<GraphNote>,
    pub links: Vec<NoteLink>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GraphNote {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteLink {
    pub source_id: String,
    pub target_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub id: String,
    pub title: String,
    pub folder_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FolderContent {
    pub folder: Option<Folder>,
    pub notes: Vec<NoteSummary>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedNote {
    pub id: String,
    pub title: String,
    pub preview: String,
}

// ── Planning ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    pub title: String,
    pub description: String,
    pub target_date: Option<String>,
    pub done: bool,
    pub tasks_total: u32,
    pub tasks_done: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub due: Option<String>,
    pub goal_id: Option<String>,
    pub done: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeblock {
    pub id: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub task_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalendarSub {
    pub id: String,
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub calendar_id: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    pub calendar_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CalendarEvents {
    pub events: Vec<CalendarEvent>,
    pub failed: Vec<Failed>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FeedUrl {
    pub url: String,
}
