//! 自持连接的数字人仓储。
//!
//! 组合根需要长期持有仓储，但它不允许直接依赖数据库驱动
//! （`kernel.md` §8.1 约束 5），因此由存储层提供这个入口：
//! 外部只看到 `vp_domain::ports::PersonRepository`，看不到 `rusqlite`。

use std::path::Path;

use rusqlite::Connection;
use vp_domain::ports::{PersonRepository, RepositoryError, VPerson};

use crate::error::StorageError;
use crate::repository::SqlitePersonRepository;

/// 自持连接的数字人仓储。
///
/// SQL 实现仍然只有一份：这里委托给 `SqlitePersonRepository`。
#[derive(Debug)]
pub struct OwnedPersonRepository {
    conn: Connection,
}

impl OwnedPersonRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl PersonRepository for OwnedPersonRepository {
    fn upsert_person(&self, person: &VPerson) -> Result<(), RepositoryError> {
        SqlitePersonRepository::new(&self.conn).upsert_person(person)
    }

    fn get_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError> {
        SqlitePersonRepository::new(&self.conn).get_person(person_id)
    }
}
