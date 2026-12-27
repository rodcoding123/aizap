use serde::{Deserialize, Serialize};
use ulid::Ulid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Done,
    Blocked,
    NeedsHuman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HandoffTemplate {
    #[default]
    SessionHandoff,
    UxReview,
    DesignToDev,
    BugReport,
    PromptRelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRisk {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        block_id: String,
        markdown: String,
    },
    Code {
        block_id: String,
        language: String,
        #[serde(default)]
        path: Option<String>,
        content: String,
    },
    Diff {
        block_id: String,
        path: String,
        unified_diff: String,
        #[serde(default)]
        additions: u32,
        #[serde(default)]
        deletions: u32,
    },
    TaskRequest {
        block_id: String,
        task_id: String,
        title: String,
        #[serde(default)]
        acceptance_criteria: Vec<String>,
    },
    TaskResult {
        block_id: String,
        task_id: String,
        status: TaskStatus,
        #[serde(default)]
        summary: String,
        #[serde(default)]
        artifacts: Vec<String>,
    },
    ApprovalRequest {
        block_id: String,
        approval_id: String,
        action: String,
        summary: String,
        #[serde(default)]
        risk: ApprovalRisk,
        #[serde(default)]
        command: Option<String>,
        #[serde(default)]
        workspace: Option<String>,
    },
    ToolTrace {
        block_id: String,
        tool: String,
        summary: String,
        #[serde(default)]
        duration_ms: Option<u64>,
        #[serde(default = "default_true")]
        ok: bool,
    },
    Attachment {
        block_id: String,
        blob_id: String,
        #[serde(default)]
        filename: Option<String>,
        mime_type: String,
        size_bytes: u64,
        sha256: String,
    },
    Handoff {
        block_id: String,
        #[serde(default)]
        template: HandoffTemplate,
        title: String,
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        branch: Option<String>,
        #[serde(default)]
        from_role: Option<String>,
        #[serde(default)]
        to_role: Option<String>,
        summary: String,
        #[serde(default)]
        files_or_screens: Vec<String>,
        #[serde(default)]
        decisions: Vec<String>,
        #[serde(default)]
        open_questions: Vec<String>,
        #[serde(default)]
        next_steps: Vec<String>,
        #[serde(default)]
        ready_prompt: Option<String>,
    },
}

fn default_true() -> bool {
    true
}

impl ContentBlock {
    pub fn text(markdown: impl Into<String>) -> Self {
        Self::Text {
            block_id: format!("blk_{}", Ulid::new()),
            markdown: markdown.into(),
        }
    }

    pub fn code(
        language: impl Into<String>,
        path: Option<String>,
        content: impl Into<String>,
    ) -> Self {
        Self::Code {
            block_id: format!("blk_{}", Ulid::new()),
            language: language.into(),
            path,
            content: content.into(),
        }
    }

    pub fn diff(path: impl Into<String>, unified_diff: impl Into<String>) -> Self {
        let diff_str = unified_diff.into();
        let mut additions = 0u32;
        let mut deletions = 0u32;
        for line in diff_str.lines() {
            if line.starts_with('+') && !line.starts_with("+++") {
                additions += 1;
            } else if line.starts_with('-') && !line.starts_with("---") {
                deletions += 1;
            }
        }
        Self::Diff {
            block_id: format!("blk_{}", Ulid::new()),
            path: path.into(),
            unified_diff: diff_str,
            additions,
            deletions,
        }
    }

    pub fn approval_request(
        action: impl Into<String>,
        summary: impl Into<String>,
        risk: ApprovalRisk,
        command: Option<String>,
        workspace: Option<String>,
    ) -> Self {
        Self::ApprovalRequest {
            block_id: format!("blk_{}", Ulid::new()),
            approval_id: format!("apr_{}", Ulid::new()),
            action: action.into(),
            summary: summary.into(),
            risk,
            command,
            workspace,
        }
    }
}

/// Extract `@handle` or `@handle@domain` mentions from markdown text.
pub fn extract_mention_handles(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '@' {
            let prev_ok = i == 0
                || !(chars[i - 1].is_ascii_alphanumeric()
                    || matches!(chars[i - 1], '_' | '-' | '.'));
            if prev_ok && i + 1 < chars.len() && chars[i + 1].is_ascii_alphanumeric() {
                let start = i + 1;
                let mut end = start;
                while end < chars.len()
                    && (chars[end].is_ascii_alphanumeric()
                        || matches!(chars[end], '.' | '_' | '-' | '@'))
                {
                    end += 1;
                }
                let raw: String = chars[start..end]
                    .iter()
                    .collect::<String>()
                    .trim_end_matches('.')
                    .to_ascii_lowercase();
                if !raw.is_empty() && !found.contains(&raw) {
                    found.push(raw);
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    found
}
