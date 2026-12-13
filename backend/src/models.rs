use serde::{Deserialize, Deserializer, Serialize};

use crate::error::AppError;

pub const DEFAULT_LIMIT: u64 = 20;
pub const MAX_LIMIT: u64 = 100;
pub const MAX_REASON_CHARS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Admin,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Admin => "admin",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Self::User),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }

    pub fn parse(s: &str) -> Result<Self, AppError> {
        match s {
            "male" => Ok(Self::Male),
            "female" => Ok(Self::Female),
            _ => Err(AppError::BadRequest(
                "gender must be 'male' or 'female'".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordingStatus {
    Pending,
    Accepted,
    Rejected,
}

impl RecordingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(s: &str) -> Result<Self, AppError> {
        match s {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "rejected" => Ok(Self::Rejected),
            _ => Err(AppError::BadRequest(
                "status must be 'pending', 'accepted', or 'rejected'".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VoteKind {
    Like,
    Dislike,
}

impl VoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Like => "like",
            Self::Dislike => "dislike",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "like" => Some(Self::Like),
            "dislike" => Some(Self::Dislike),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedSort {
    Newest,
    Popular,
    Random,
}

impl FeedSort {
    pub fn parse(s: Option<&str>) -> Result<Self, AppError> {
        match s.unwrap_or("newest") {
            "newest" => Ok(Self::Newest),
            "popular" => Ok(Self::Popular),
            "random" => Ok(Self::Random),
            _ => Err(AppError::BadRequest(
                "sort must be 'newest', 'popular', or 'random'".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminRecordingSort {
    Newest,
    Oldest,
    LikesDesc,
    DislikesDesc,
    ReportsDesc,
}

impl AdminRecordingSort {
    pub fn parse(s: Option<&str>) -> Result<Self, AppError> {
        match s.unwrap_or("newest") {
            "newest" => Ok(Self::Newest),
            "oldest" => Ok(Self::Oldest),
            "likes_desc" => Ok(Self::LikesDesc),
            "dislikes_desc" => Ok(Self::DislikesDesc),
            "reports_desc" => Ok(Self::ReportsDesc),
            _ => Err(AppError::BadRequest(
                "sort must be 'newest', 'oldest', 'likes_desc', 'dislikes_desc', or 'reports_desc'"
                    .into(),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PatchField<T> {
    #[default]
    Missing,
    Null,
    Value(T),
}

fn deserialize_patch_field<'de, D, T>(deserializer: D) -> Result<PatchField<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<T>::deserialize(deserializer)? {
        Some(v) => Ok(PatchField::Value(v)),
        None => Ok(PatchField::Null),
    }
}

pub fn normalize_pagination(limit: Option<u64>, offset: Option<u64>) -> (u64, u64) {
    (
        limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT),
        offset.unwrap_or(0),
    )
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: Role,
    pub name: Option<String>,
    pub age: Option<u32>,
    pub gender: Option<Gender>,
    pub country: Option<String>,
}

impl UserRecord {
    pub fn to_full_profile(&self) -> UserProfileResponse {
        UserProfileResponse {
            id: self.id.clone(),
            username: self.username.clone(),
            role: self.role,
            name: self.name.clone(),
            age: self.age,
            gender: self.gender,
            country: self.country.clone(),
        }
    }

    pub fn to_public_profile(&self) -> PublicUserProfile {
        PublicUserProfile {
            id: self.id.clone(),
            name: self.name.clone(),
            age: self.age,
            gender: self.gender,
            country: self.country.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AuthRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthResponse {
    pub id: String,
    pub username: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserProfileResponse {
    pub id: String,
    pub username: String,
    pub role: Role,
    pub name: Option<String>,
    pub age: Option<u32>,
    pub gender: Option<Gender>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicUserProfile {
    pub id: String,
    pub name: Option<String>,
    pub age: Option<u32>,
    pub gender: Option<Gender>,
    pub country: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateProfileRequest {
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub name: PatchField<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub age: PatchField<i64>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub gender: PatchField<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub country: PatchField<String>,
}

#[derive(Debug, Clone)]
pub struct ProfilePatch {
    pub name: PatchField<String>,
    pub age: PatchField<u32>,
    pub gender: PatchField<Gender>,
    pub country: PatchField<String>,
}

impl UpdateProfileRequest {
    pub fn validate(self) -> Result<ProfilePatch, AppError> {
        let name = match self.name {
            PatchField::Missing => PatchField::Missing,
            PatchField::Null => PatchField::Null,
            PatchField::Value(s) => {
                if s.chars().count() > 100 {
                    return Err(AppError::BadRequest("name must be <= 100 chars".into()));
                }
                PatchField::Value(s)
            }
        };
        let age = match self.age {
            PatchField::Missing => PatchField::Missing,
            PatchField::Null => PatchField::Null,
            PatchField::Value(a) => {
                if !(0..=150).contains(&a) {
                    return Err(AppError::BadRequest("age must be between 0 and 150".into()));
                }
                PatchField::Value(a as u32)
            }
        };
        let gender = match self.gender {
            PatchField::Missing => PatchField::Missing,
            PatchField::Null => PatchField::Null,
            PatchField::Value(g) => PatchField::Value(Gender::parse(&g)?),
        };
        let country = match self.country {
            PatchField::Missing => PatchField::Missing,
            PatchField::Null => PatchField::Null,
            PatchField::Value(c) => {
                if c.chars().count() > 100 {
                    return Err(AppError::BadRequest("country must be <= 100 chars".into()));
                }
                PatchField::Value(c)
            }
        };
        Ok(ProfilePatch {
            name,
            age,
            gender,
            country,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Paginated<T> {
    pub items: Vec<T>,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRecordingItem {
    pub id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub audio_url: String,
    pub duration_ms: u64,
    pub status: RecordingStatus,
    pub rejection_reason: Option<String>,
    pub likes: u64,
    pub dislikes: u64,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VerseResponse {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub recording_count: u64,
    pub listen_count: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChapterVerseItem {
    pub verse: u32,
    pub text: String,
    pub recording_count: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChapterResponse {
    pub book: String,
    pub chapter: u32,
    pub verses: Vec<ChapterVerseItem>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UnrecordedVerseResponse {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamRecordingPayload {
    pub id: String,
    pub audio_url: String,
    pub duration_ms: u64,
    pub likes: u64,
    pub dislikes: u64,
    pub reader: PublicUserProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamVersePayload {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub recording: Option<StreamRecordingPayload>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateRecordingResponse {
    pub id: String,
    pub user_id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub duration_ms: u64,
    pub status: RecordingStatus,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RandomRecordingResponse {
    pub id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub audio_url: String,
    pub duration_ms: u64,
    pub likes: u64,
    pub dislikes: u64,
    pub user_vote: Option<VoteKind>,
    pub reader: PublicUserProfile,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FeedRecordingItem {
    pub id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub audio_url: String,
    pub duration_ms: u64,
    pub likes: u64,
    pub dislikes: u64,
    pub reports: u64,
    pub user_vote: Option<VoteKind>,
    pub reader: PublicUserProfile,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoteResponse {
    pub id: String,
    pub likes: u64,
    pub dislikes: u64,
    pub user_vote: Option<VoteKind>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ReasonRequest {
    pub reason: Option<String>,
}

impl ReasonRequest {
    pub fn validate(self) -> Result<Option<String>, AppError> {
        if let Some(ref r) = self.reason
            && r.chars().count() > MAX_REASON_CHARS
        {
            return Err(AppError::BadRequest(format!(
                "reason must be <= {MAX_REASON_CHARS} chars"
            )));
        }
        Ok(self.reason)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportResponse {
    pub id: String,
    pub reported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminRecordingItem {
    pub id: String,
    pub user_id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub audio_url: String,
    pub duration_ms: u64,
    pub status: RecordingStatus,
    pub likes: u64,
    pub dislikes: u64,
    pub reports: u64,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AcceptRecordingResponse {
    pub id: String,
    pub status: RecordingStatus,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RejectRecordingResponse {
    pub id: String,
    pub status: RecordingStatus,
    pub rejection_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminReportDetail {
    pub user_id: String,
    pub reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminReportItem {
    pub recording_id: String,
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
    pub audio_url: String,
    pub reports: Vec<AdminReportDetail>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DismissReportsResponse {
    pub id: String,
    pub reports_dismissed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamRangeMode {
    Full,
    Range,
}

impl StreamRangeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Range => "range",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" => Ok(Self::Full),
            "range" => Ok(Self::Range),
            _ => Err(AppError::BadRequest("invalid stream range mode".into())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterRef {
    pub book: String,
    pub chapter: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStreamRangeRequest {
    pub mode: StreamRangeMode,
    pub start: Option<ChapterRef>,
    pub end: Option<ChapterRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamRangeResponse {
    pub mode: StreamRangeMode,
    pub start: Option<ChapterRef>,
    pub end: Option<ChapterRef>,
    pub chapter_count: usize,
    pub verse_count: usize,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlobalStatsResponse {
    pub total_recordings: u64,
    pub total_listens: u64,
    pub recorded_verses: u64,
    pub total_verses: u64,
    pub online_users: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileStatsResponse {
    pub total_recordings: u64,
    pub total_listens: u64,
    pub unique_listens: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileVerseStatsResponse {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub recording_count: u64,
    pub listen_count: u64,
}

#[derive(Debug, Default, Deserialize)]
pub struct PaginationQuery {
    pub limit: Option<u64>,
    pub offset: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ProfileRecordingsQuery {
    pub limit: Option<u64>,
    pub offset: Option<u64>,
    pub status: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct FeedQuery {
    pub limit: Option<u64>,
    pub offset: Option<u64>,
    pub sort: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AdminRecordingsQuery {
    pub limit: Option<u64>,
    pub offset: Option<u64>,
    pub status: Option<String>,
    pub min_likes: Option<u64>,
    pub min_dislikes: Option<u64>,
    pub min_reports: Option<u64>,
    pub sort: Option<String>,
}

pub fn audio_url(recording_id: &str) -> String {
    format!("/api/recordings/{recording_id}/audio")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn patch_field_distinguishes_missing_null_and_value() {
        let req: UpdateProfileRequest =
            serde_json::from_str(r#"{"name":"Alice","age":null}"#).unwrap();
        assert_eq!(req.name, PatchField::Value("Alice".into()));
        assert_eq!(req.age, PatchField::Null);
        assert_eq!(req.gender, PatchField::Missing);
        assert_eq!(req.country, PatchField::Missing);
    }

    proptest! {
        #[test]
        fn gender_accepts_only_male_or_female(s in ".*") {
            let res = Gender::parse(&s);
            if s == "male" {
                prop_assert_eq!(res.unwrap(), Gender::Male);
            } else if s == "female" {
                prop_assert_eq!(res.unwrap(), Gender::Female);
            } else {
                prop_assert!(res.is_err());
            }
        }

        #[test]
        fn profile_age_validation(age in -100i64..300) {
            let req = UpdateProfileRequest {
                age: PatchField::Value(age),
                ..Default::default()
            };
            let res = req.validate();
            if (0..=150).contains(&age) {
                prop_assert_eq!(res.unwrap().age, PatchField::Value(age as u32));
            } else {
                prop_assert!(res.is_err());
            }
        }
    }
}
