//! 本地模型链路的集成测试。
//!
//! 盯的是「真的发请求」这一条：
//!
//! - **模型列表是从本机推理服务读出来的**，不是库里存的、也不是编的。
//! - **状态检查真的去连了**：连不上就说连不上。
//! - **地址是用户填的**：填进去存下来，存下来读得回来。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use vp_application::commands::settings::设置命令;
use vp_storage::repository::{OwnedMaintenanceRepository, OwnedSettingsRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个配置仓储。
fn 仓储() -> (tempfile::TempDir, OwnedSettingsRepository, OwnedMaintenanceRepository) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let db_path = dir.path().join("vpeople.sqlite");
    {
        let conn = open_database(&db_path).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
    }
    let settings = OwnedSettingsRepository::open(&db_path).expect("打开配置仓储");
    let maintenance = OwnedMaintenanceRepository::new(dir.path());
    (dir, settings, maintenance)
}

/// 起一个假服务器：只回模型清单。
fn 假服务器(正文: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}", 监听.local_addr().expect("读地址"));
    let 收到的 = Arc::new(Mutex::new(Vec::new()));
    let 记录 = Arc::clone(&收到的);

    thread::spawn(move || {
        for 连接 in 监听.incoming() {
            let mut 流 = match 连接 {
                Ok(流) => 流,
                Err(_) => break,
            };
            let 请求 = 读完整请求(&mut 流);
            记录.lock().expect("锁住请求记录").push(请求);
            let 响应 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{正文}",
                正文.len()
            );
            let _ = 流.write_all(响应.as_bytes());
            let _ = 流.flush();
        }
    });

    (地址, 收到的)
}

/// 读完整请求：先读到头，再按 content-length 补齐正文。
fn 读完整请求(流: &mut TcpStream) -> String {
    let mut 全部: Vec<u8> = Vec::new();
    let mut 缓冲 = [0u8; 4096];
    loop {
        let 读到的 = match 流.read(&mut 缓冲) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        全部.extend_from_slice(&缓冲[..读到的]);

        let 文本 = String::from_utf8_lossy(&全部).to_string();
        if let Some(头尾) = 文本.find("\r\n\r\n") {
            let 需要 = 文本[..头尾]
                .lines()
                .find(|行| 行.to_ascii_lowercase().starts_with("content-length:"))
                .and_then(|行| 行.split(':').nth(1))
                .and_then(|值| 值.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if 文本.len() - 头尾 - 4 >= 需要 {
                break;
            }
        }
    }
    String::from_utf8_lossy(&全部).to_string()
}

#[test]
fn 地址填进去存得下来读得回来() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);

    命令
        .保存本地模型地址("http://127.0.0.1:11434/v1")
        .expect("保存地址应当成功");

    assert_eq!(
        命令.本地模型地址().expect("读地址应当成功"),
        "http://127.0.0.1:11434/v1"
    );
}

#[test]
fn 模型列表是真的发请求读出来的() {
    let (地址, 收到的) = 假服务器(
        r#"{"object":"list","data":[{"id":"qwen2.5:7b"},{"id":"llama3:8b"}]}"#,
    );
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令.保存本地模型地址(&地址).expect("保存地址应当成功");

    let 列表 = 命令.本地模型列表().expect("模型列表应当读得出来");

    assert_eq!(列表, vec!["qwen2.5:7b".to_string(), "llama3:8b".to_string()]);
    let 请求列表 = 收到的.lock().expect("锁住请求记录").clone();
    assert!(
        请求列表.iter().any(|行| 行.contains("GET /models")),
        "模型列表要走 models 这个入口：{请求列表:?}"
    );
}

#[test]
fn 端点不通时如实报错不静默() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令
        .保存本地模型地址("http://127.0.0.1:1/v1")
        .expect("保存地址应当成功");

    let 错误 = 命令
        .本地模型列表()
        .expect_err("连不上就该报错");

    let 文本 = 错误.to_string();
    assert!(
        文本.contains("127.0.0.1:1"),
        "错误信息里要说得清是哪个地址连不上：{文本}"
    );
    assert!(
        !文本.contains("mock"),
        "不能悄悄退回本地 mock：{文本}"
    );
}

#[test]
fn 状态检查说清楚连上了没有() {
    let (地址, _收到的) = 假服务器(r#"{"object":"list","data":[{"id":"qwen2.5:7b"}]}"#);
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令.保存本地模型地址(&地址).expect("保存地址应当成功");

    let 状态 = 命令.本地模型状态().expect("状态检查应当有结论");

    assert!(状态.reachable, "连上了就该说连上了：{状态:?}");
    assert_eq!(状态.model_count, 1, "模型个数是数出来的");
    assert!(状态.detail.contains("连上"), "要说清是怎么连上的：{状态:?}");
}

#[test]
fn 连不上时状态检查说不通() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令
        .保存本地模型地址("http://127.0.0.1:1/v1")
        .expect("保存地址应当成功");

    let 状态 = 命令.本地模型状态().expect("状态检查应当有结论");

    assert!(!状态.reachable, "连不上就该说连不上：{状态:?}");
    assert_eq!(状态.model_count, 0, "连不上就没有模型");
    assert!(
        状态.detail.contains("连不上"),
        "要说清是连不上，不是别的话：{状态:?}"
    );
}

#[test]
fn 没配地址就说没配() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);

    assert_eq!(
        命令.本地模型地址().expect("读地址应当成功"),
        "",
        "没配就是空字符串，不是一个猜的地址"
    );
    let 错误 = 命令
        .本地模型列表()
        .expect_err("没配地址就答不了");
    assert!(
        错误.to_string().contains("地址"),
        "要说清是地址没配：{错误}"
    );
}

#[test]
fn 选了模型就存成本地供应方的模型档案() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令
        .保存本地模型地址("http://127.0.0.1:11434/v1")
        .expect("保存地址应当成功");

    let 档案 = 命令
        .选用本地模型("qwen2.5:7b")
        .expect("选用模型应当成功");

    // **档案归本地供应方**：归错了供应方，后端读档案时读不到。
    assert_eq!(档案.provider_id, "local-openai");
    assert_eq!(档案.model_id, "qwen2.5:7b");
    assert_eq!(
        档案.model_profile_id, "local-openai-qwen2.5:7b",
        "档案标识跟着模型走：同一个模型重复选就是改同一条档案"
    );

    let 列表 = 命令
        .模型档案列表(Some("local-openai"))
        .expect("列档案应当成功");
    assert_eq!(列表.len(), 1, "档案存下来了：{列表:?}");
    assert_eq!(列表[0].model_id, "qwen2.5:7b");
}

#[test]
fn 没选模型就存不下档案() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令
        .保存本地模型地址("http://127.0.0.1:11434/v1")
        .expect("保存地址应当成功");

    let 错误 = 命令.选用本地模型("  ").expect_err("空模型名存不下");

    assert!(
        错误.contains("模型"),
        "要说清是哪个字段不对：{错误}"
    );
    let 列表 = 命令
        .模型档案列表(Some("local-openai"))
        .expect("列档案应当成功");
    assert!(列表.is_empty(), "存不下就一条都别留：{列表:?}");
}

#[test]
fn 没配地址就选不了模型() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);

    let 错误 = 命令
        .选用本地模型("qwen2.5:7b")
        .expect_err("没配地址就存不下档案");

    assert!(
        错误.contains("地址"),
        "要说清是地址没配：{错误}"
    );
    let 列表 = 命令
        .模型档案列表(Some("local-openai"))
        .expect("列档案应当成功");
    assert!(列表.is_empty(), "存不下就一条都别留：{列表:?}");
}
