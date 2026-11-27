//! 表达运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：表达运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use vp_domain::artifact::{Artifact, Provenance};
use vp_domain::ports::{ArtifactRepository, RepositoryError};

/// 内存产物仓储。
#[derive(Default)]
pub struct 假产物仓储 {
    产物: RefCell<BTreeMap<String, Artifact>>,
    溯源: RefCell<BTreeMap<String, Provenance>>,
}

impl 假产物仓储 {
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回产物。
    pub fn 产物(&self, artifact_id: &str) -> Option<Artifact> {
        self.产物.borrow().get(artifact_id).cloned()
    }

    /// 读回溯源。
    pub fn 溯源(&self, artifact_id: &str) -> Option<Provenance> {
        self.溯源.borrow().get(artifact_id).cloned()
    }

    /// 已入库的产物数量。
    pub fn 列表长度(&self) -> usize {
        self.产物.borrow().len()
    }
}

impl ArtifactRepository for 假产物仓储 {
    fn save_artifact(&self, artifact: &Artifact) -> Result<(), RepositoryError> {
        self.产物
            .borrow_mut()
            .insert(artifact.artifact_id.clone(), artifact.clone());
        Ok(())
    }

    fn load_artifact(&self, artifact_id: &str) -> Result<Option<Artifact>, RepositoryError> {
        Ok(self.产物.borrow().get(artifact_id).cloned())
    }

    fn list_artifacts(
        &self,
        person_id: &str,
        task_id: Option<&str>,
    ) -> Result<Vec<Artifact>, RepositoryError> {
        Ok(self
            .产物
            .borrow()
            .values()
            .filter(|a| a.person_id == person_id)
            .filter(|a| task_id.is_none() || a.task_id.as_deref() == task_id)
            .cloned()
            .collect())
    }

    fn save_provenance(&self, provenance: &Provenance) -> Result<(), RepositoryError> {
        self.溯源
            .borrow_mut()
            .insert(provenance.artifact_id.clone(), provenance.clone());
        Ok(())
    }

    fn load_provenance(&self, artifact_id: &str) -> Result<Option<Provenance>, RepositoryError> {
        Ok(self.溯源.borrow().get(artifact_id).cloned())
    }

    fn list_provenance(&self, person_id: &str) -> Result<Vec<Provenance>, RepositoryError> {
        let 产物表 = self.产物.borrow();
        Ok(self
            .溯源
            .borrow()
            .values()
            .filter(|p| {
                产物表
                    .get(&p.artifact_id)
                    .map(|a| a.person_id == person_id)
                    .unwrap_or(false)
            })
            .cloned()
            .collect())
    }
}
