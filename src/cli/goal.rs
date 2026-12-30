use crate::{app::goal, error::Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
#[derive(Debug, clap::Subcommand)]
pub enum Command {
    Create { spec: PathBuf, source: PathBuf },
    Plan { id: String },
    Step { id: String },
    Verify { id: String },
    Run { id: String },
    Experience,
    List,
    Show { id: String },
    History { id: String },
    Pause { id: String },
    Resume { id: String },
    Cancel { id: String },
}
pub async fn run(root: &Path, person: &str, cmd: Command) -> Result<Value> {
    let pool = crate::app::open_workspace(root).await?;
    let result = match &cmd {
        Command::Create { spec, source } => json!(
            goal::create(
                &pool,
                person,
                serde_json::from_slice(&std::fs::read(spec)?)?,
                source
            )
            .await?
        ),
        Command::Plan { id } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.plan(&pool).await?;
            json!(g)
        }
        Command::Step { id } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.step(&pool, root).await?;
            json!(g)
        }
        Command::Verify { id } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.verify(&pool, root).await?;
            json!(g)
        }
        Command::Run { id } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.run(&pool, root).await?;
            json!(g)
        }
        Command::Experience => json!(goal::experience(&pool, person).await?),
        Command::List => json!(goal::list(&pool, person).await?),
        Command::Show { id } => json!(goal::load(&pool, person, id).await?),
        Command::History { id } => json!(goal::load(&pool, person, id).await?.events(&pool).await?),
        Command::Pause { id } | Command::Resume { id } | Command::Cancel { id } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.control(
                &pool,
                match cmd {
                    Command::Pause { .. } => "pause",
                    Command::Resume { .. } => "resume",
                    _ => "cancel",
                },
            )
            .await?;
            json!(g)
        }
    };
    Ok(result)
}
