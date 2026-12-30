//! 随程序交付，可按人物卸载。工作室状态只读，写入和配音材料访问受人物能力约束。
pub mod narration;
pub mod recording;
pub mod studio;
pub(super) mod workflows;

async fn require_voice(pool: &sqlx::SqlitePool, person: &str) -> crate::error::Result<()> {
    super::capability::ensure_person_feature(pool, person, "aip.narration").await
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{capability, open_workspace, person, workspace};
    #[tokio::test]
    async fn unloaded_voice_blocks_candidate_and_recording_before_reads() {
        let root = tempfile::tempdir().unwrap();
        workspace::init(root.path(), false).await.unwrap();
        let pool = open_workspace(root.path()).await.unwrap();
        person::create(&pool, &root.path().join("people"), "Alice", "")
            .await
            .unwrap();
        let pid = person::resolve(&pool, "Alice").await.unwrap().person_id;
        capability::set_person(&pool, &pid, "aip.narration", false)
            .await
            .unwrap();
        for e in [
            narration::list(&pool, &pid, "missing", None)
                .await
                .unwrap_err(),
            narration::show(&pool, &pid, "missing", "candidate")
                .await
                .unwrap_err(),
            recording::recording(&pool, root.path(), &pid, "missing", None, None)
                .await
                .unwrap_err(),
        ] {
            assert!(e.to_string().contains("未加载"), "{e}");
        }
        capability::set_person(&pool, &pid, "aip.narration", true)
            .await
            .unwrap();
        require_voice(&pool, &pid).await.unwrap();
    }
}

pub(super) mod generator;
