//! What a running enrichment is doing, for the people waiting on it.
//!
//! The worker writes `jobs.progress` for whoever has to debug a run: tool
//! calls, paths, the agent's own note. A member of a traject gets this
//! instead: the step and how far the law is, and nothing else from that JSON.
//!
//! It knows no provider. The step comes from the last call the worker started, and
//! the counts from the law file, so a run reads the same whichever agent it
//! runs on. What differs per agent belongs in its dialect ([`crate::agent`]).
//! The agent's own note is left out on purpose: it is the model's account of
//! its work, and can be wrong or out of date.

use serde::Serialize;
use serde_json::Value;

/// The step an enrichment is in. The wording is the editor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStep {
    /// Writing the model of the law.
    Draft,
    /// Repairing what the schema rejects.
    Schema,
    /// Repairing what the engine's type check rejects.
    Types,
    /// Answering the findings of the checks.
    Checks,
    /// Going over what the model marks as not worked out.
    Markings,
    /// Connecting references, or repairing one to nothing.
    References,
}

impl RunStep {
    /// The step of an agent call, by the label the worker gave that call.
    /// `None` for a label this version does not know, which a job claimed by
    /// another version of the worker can carry.
    #[must_use]
    pub fn from_call(label: &str) -> Option<Self> {
        match label {
            "translate" => Some(Self::Draft),
            "schema" => Some(Self::Schema),
            "types" => Some(Self::Types),
            "checks" => Some(Self::Checks),
            "marking" => Some(Self::Markings),
            "reconcile" | "binding" => Some(Self::References),
            _ => None,
        }
    }
}

/// What a run is doing. Every field is empty for a run that reports no
/// progress: one in the queue, one that just started, a conversion, a harvest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RunActivity {
    pub step: Option<RunStep>,
    /// Articles in the law, and those with a `machine_readable` section so
    /// far, the ones from before this run included. A count of the law and not
    /// of the run: it can be complete while the checks still run.
    pub articles_total: Option<u64>,
    pub articles_with_machine_readable: Option<u64>,
}

impl From<Option<Value>> for RunActivity {
    /// Read `jobs.progress`, as `progress_value` in the worker writes it.
    fn from(progress: Option<Value>) -> Self {
        let Some(worker) = progress.as_ref().and_then(|p| p.get("worker")) else {
            return Self::default();
        };
        let count = |key: &str| worker.get(key).and_then(Value::as_u64);
        Self {
            step: worker
                .get("last_call")
                .and_then(Value::as_str)
                .and_then(RunStep::from_call),
            articles_total: count("articles"),
            articles_with_machine_readable: count("articles_with_machine_readable"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_step_and_the_counts_leave_the_progress_json() {
        let activity = RunActivity::from(Some(json!({
            "phase": "note of the agent",
            "worker": {
                "call": null,
                "last_call": "checks",
                "model": "some-model",
                "articles": 9,
                "articles_with_machine_readable": 4,
                "last_tool": "Read /tmp/work/law.yaml",
                "recent_tools": ["Read /tmp/work/law.yaml"],
            },
        })));
        assert_eq!(
            serde_json::to_value(&activity).unwrap(),
            json!({
                "step": "checks",
                "articles_total": 9,
                "articles_with_machine_readable": 4,
            })
        );
    }

    #[test]
    fn progress_without_a_known_call_has_no_step() {
        for progress in [
            None,
            Some(json!("text")),
            Some(json!({ "phase": "note of the agent" })),
            Some(json!({ "worker": { "last_call": null } })),
            Some(json!({ "worker": { "last_call": "from-a-newer-worker" } })),
        ] {
            assert_eq!(RunActivity::from(progress), RunActivity::default());
        }
    }
}
