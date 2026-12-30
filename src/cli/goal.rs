use crate::{app::goal, error::Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
#[derive(Debug, clap::Subcommand)]
pub enum Command {
    Create {
        spec: PathBuf,
        source: PathBuf,
    },
    Plan {
        id: String,
    },
    Step {
        id: String,
    },
    Verify {
        id: String,
    },
    Run {
        id: String,
    },
    Schedule {
        id: String,
        #[arg(long)]
        every: i64,
        #[arg(long)]
        runs: u32,
    },
    Tick,
    Health,
    Worker {
        #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u64).range(1..=3600))]
        poll: u64,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(i64).range(1..=64))]
        batch: i64,
        #[arg(long)]
        also: Vec<String>,
    },
    Experience,
    List,
    Show {
        id: String,
    },
    History {
        id: String,
    },
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    Cancel {
        id: String,
    },
}
pub async fn run(root: &Path, person: &str, cmd: Command) -> Result<Value> {
    use crate::app::runtime_lock::{reserve, shared};
    if let Command::Worker { poll, batch, also } = cmd {
        let mut people = vec![person.to_owned()];
        people.extend(also);
        people.sort();
        people.dedup();
        let mut i = 0;

        loop {
            match shared(root) {
                Ok(_guard) => {
                    let pool = crate::app::open_workspace(root).await?;
                    let name = &people[i];
                    let run = async {
                        let pid = crate::app::person::resolve(&pool, name).await?.person_id;
                        let _lease = reserve(root, &pid)?;
                        goal::poll(&pool, root, &pid, batch).await
                    };
                    match run.await {
                        Ok(events) => {
                            for event in events {
                                eprintln!("{event}")
                            }
                        }
                        Err(e) => eprintln!("{}", json!({"person":name,"error":e.to_string()})),
                    }
                    i = (i + 1) % people.len();
                    pool.close().await;
                }
                Err(crate::error::AipError::Busy(_)) => {}
                Err(e) => return Err(e),
            }
            tokio::select! {
                _=tokio::time::sleep(std::time::Duration::from_secs(poll))=>{},
                signal=tokio::signal::ctrl_c()=>{signal?;return Ok(json!({"stopped":true}))}
            }
        }
    }
    let _guard = shared(root)?;
    let pool = crate::app::open_workspace(root).await?;
    let pid = crate::app::person::resolve(&pool, person).await?.person_id;
    let _lease = match &cmd {
        Command::List
        | Command::Show { .. }
        | Command::History { .. }
        | Command::Experience
        | Command::Health => None,
        _ => Some(reserve(root, &pid)?),
    };
    let person = pid.as_str();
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
        Command::Worker { .. } => unreachable!(),
        Command::Schedule { id, every, runs } => {
            let mut g = goal::load(&pool, person, id).await?;
            g.schedule(&pool, *every, *runs).await?;
            json!(g)
        }
        Command::Health => goal::health(&pool, person).await?,
        Command::Tick => json!(goal::tick(&pool, root, person).await?),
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
