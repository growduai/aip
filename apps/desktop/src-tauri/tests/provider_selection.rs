//! 桌面端供应方选择的集成测试。
//!
//! 选哪个供应方，直接决定产物溯源里「用了哪个供应方」是不是真的
//! （`docs/kernel.md` §2.3.3），所以这几条要钉死：
//!
//! - 没有凭据 → 本地 mock，不联网
//! - 环境变量里有 → 真供应方
//! - 设置里的密钥引用 → 按引用读环境变量
//! - 密钥引用认不出来 → 退回本地，不拿猜的密钥去调远程

mod common;

use std::sync::Arc;

use v_people_desktop_lib::chat::{create_conversation_of, send_message_of};
use v_people_desktop_lib::credentials::凭据;
use v_people_desktop_lib::provider::{环境取值, 选文本供应方从, MINIMAX_PROVIDER_ID};
use vp_domain::ports::SettingsRepository;
use vp_domain::settings::{ProviderConfig, ProviderKind};

/// 一个带迁移的设置仓储。
fn 空仓储(root: &std::path::Path) -> vp_storage::repository::OwnedSettingsRepository {
    let 路径 = root.join("data").join("vpeople.sqlite");
    let conn = vp_storage::sqlite::open_database(&路径).expect("打开数据库");
    vp_storage::sqlite::apply_migrations(&conn).expect("执行迁移");
    drop(conn);
    vp_storage::repository::OwnedSettingsRepository::open(&路径).expect("开设置仓储")
}

/// 配一个 minimax 供应方。
fn 配供应方(
    仓储: &vp_storage::repository::OwnedSettingsRepository,
    endpoint: Option<&str>,
    api_key_ref: Option<&str>,
    enabled: bool,
) {
    let 配置 = ProviderConfig::new(MINIMAX_PROVIDER_ID, "MiniMax", ProviderKind::Llm)
        .expect("供应方配置应当合法");
    let mut 配置 = 配置;
    配置.endpoint = endpoint.map(|值| 值.to_string());
    配置.api_key_ref = api_key_ref.map(|值| 值.to_string());
    配置.enabled = enabled;
    仓储.save_provider(&配置).expect("保存供应方配置");
}

#[test]
fn 没有凭据时用本地mock() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let 环境 = 环境取值::default();

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(供应方.provider_id(), "local", "没凭据就用本地 mock");
}

#[test]
fn 环境变量里有凭据就用真供应方() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(供应方.provider_id(), "minimax", "有凭据就用真的");
}

#[test]
fn 只有密钥没有端点时退回本地() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        "local",
        "没端点就没有可去的地址，退回本地"
    );
}

#[test]
fn 设置里的密钥引用按环境变量取值() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配供应方(
        &仓储,
        Some("https://example.invalid/v1"),
        Some("env:VP_PROVIDER_KEY"),
        true,
    );
    let mut 环境 = 环境取值::default();
    环境.设("VP_PROVIDER_KEY", "sk-来自环境");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(供应方.provider_id(), "minimax", "引用能解析就该用真的");
}

#[test]
fn 认不出的密钥引用退回本地() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配供应方(
        &仓储,
        Some("https://example.invalid/v1"),
        Some("keychain:minimax"),
        true,
    );
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-别的变量");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        "local",
        "钥匙串还没实现，不能拿别的变量的密钥凑数"
    );
}

#[test]
fn 停用的供应方不启用() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配供应方(
        &仓储,
        Some("https://example.invalid/v1"),
        Some("env:VP_PROVIDER_KEY"),
        false,
    );
    let mut 环境 = 环境取值::default();
    环境.设("VP_PROVIDER_KEY", "sk-来自环境");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(供应方.provider_id(), "local", "停用的供应方不该被选中");
}

// ---- 真实供应方走完整对话链路 ----

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use vp_provider::minimax::MiniMaxProvider;

/// 把请求整个读掉：先读到头尾，再按 Content-Length 读正文。
///
/// 只 read 一次是不够的：客户端可能把请求头和请求体分两段发过来，
/// Windows 上尤其如此。这时正文还在发送，服务端就写响应并关掉连接，
/// 客户端会收到 RST，报 os error 10054 / 10053。
fn 读完整个请求(流: &mut impl Read) {
    let mut 收到的: Vec<u8> = Vec::new();
    let mut 缓冲 = [0u8; 4096];
    let mut 头尾位置: Option<usize> = None;
    let mut 正文长度 = 0usize;

    loop {
        let 读到 = match 流.read(&mut 缓冲) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        收到的.extend_from_slice(&缓冲[..读到]);

        if 头尾位置.is_none() {
            if let Some(位置) = 收到的.windows(4).position(|窗口| 窗口 == b"\r\n\r\n") {
                头尾位置 = Some(位置);
                正文长度 = 收到的[..位置]
                    .split(|b| *b == b'\n')
                    .filter_map(|行| {
                        let 行 = String::from_utf8_lossy(行);
                        let (名字, 值) = 行.trim().split_once(':')?;
                        if 名字.trim().eq_ignore_ascii_case("content-length") {
                            值.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .next()
                    .unwrap_or(0);
            }
        }

        if let Some(位置) = 头尾位置 {
            if 收到的.len() >= 位置 + 4 + 正文长度 {
                break;
            }
        }
    }
}

/// 起一个假供应方服务器：回一句固定的话。
fn 假供应方(回复: &'static str) -> (String, thread::JoinHandle<()>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        for _ in 0..4 {
            let (mut 流, _) = match 监听.accept() {
                Ok(连接) => 连接,
                Err(_) => break,
            };
            读完整个请求(&mut 流);
            let 响应 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{回复}",
                回复.len()
            );
            let _ = 流.write_all(响应.as_bytes());
            let _ = 流.flush();
        }
    });
    (地址, 句柄)
}

#[test]
fn 真实供应方的回答会进对话与产物() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let mut state = common::状态(root.path());

    // 把文本供应方换成指向假服务器的「真」供应方。
    let (地址, _句柄) = 假供应方(
        r#"{"content":[{"type":"text","text":"这是真供应方的回答"}],"model":"MiniMax-M3.1-Flash",
             "usage":{"input_tokens":5,"output_tokens":9}}"#,
    );
    state.text_provider = Arc::new(
        MiniMaxProvider::new(&地址, "sk-test", "MiniMax-M3.1-Flash").expect("建供应方"),
    );

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "讲讲逻辑解码".into())
        .expect("发消息应当成功");

    let 文本 = format!("{:?}", 结局.assistant_message);
    assert!(
        文本.contains("这是真供应方的回答"),
        "回复要来自真实供应方：{文本}"
    );
}

#[test]
fn 选中的供应方标识会进诊断() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(供应方.provider_id(), MINIMAX_PROVIDER_ID);
    assert!(
        !format!("{供应方:?}").contains("sk-测试"),
        "诊断输出里不能有密钥"
    );
}

// ---- 协议形状：公开平台与 agent 网关不是一回事 ----

use v_people_desktop_lib::provider::{选嵌入端点, 选形状};
use vp_provider::minimax::协议形状;

#[test]
fn 公开平台端点走openai形状() {
    let 环境 = 环境取值::default();

    assert_eq!(
        选形状("https://api.minimax.io/v1", &环境),
        协议形状::OpenAi,
        "公开平台讲 OpenAI 形状"
    );
    assert_eq!(
        选形状("https://api.minimaxi.com/v1", &环境),
        协议形状::OpenAi,
        "国内站也是 OpenAI 形状"
    );
}

#[test]
fn agent网关端点走anthropic形状() {
    let 环境 = 环境取值::default();

    assert_eq!(
        选形状("https://agent.minimax.cn/mavis/api/v1/llm/v1", &环境),
        协议形状::Anthropic,
        "agent 网关讲 Anthropic 形状"
    );
}

#[test]
fn 形状可以用环境变量显式指定() {
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_SHAPE", "openai");

    assert_eq!(
        选形状("https://custom.invalid/v1", &环境),
        协议形状::OpenAi,
        "显式指定说了算"
    );

    环境.设("MINIMAX_API_SHAPE", "anthropic");
    assert_eq!(
        选形状("https://api.minimax.io/v1", &环境),
        协议形状::Anthropic,
        "显式指定能覆盖端点的推断"
    );
}

#[test]
fn 公开平台的嵌入端点能自动派生() {
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_BASE_URL", "https://api.minimax.io/v1");

    assert_eq!(
        选嵌入端点(&环境, &凭据::default()).as_deref(),
        Some("https://api.minimax.io/v1/embeddings"),
        "公开平台的嵌入端点是基址加 /embeddings"
    );
}

#[test]
fn agent网关不派生嵌入端点() {
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_BASE_URL", "https://agent.minimax.cn/mavis/api/v1/llm/v1");

    assert_eq!(
        选嵌入端点(&环境, &凭据::default()),
        None,
        "网关没有嵌入路由，派生出来的只会 503"
    );
}

#[test]
fn 显式给的嵌入端点说了算() {
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_BASE_URL", "https://api.minimax.io/v1");
    环境.设("MINIMAX_EMBEDDING_BASE_URL", "https://别的机器/v1/embeddings");

    assert_eq!(
        选嵌入端点(&环境, &凭据::default()).as_deref(),
        Some("https://别的机器/v1/embeddings"),
        "显式指定的端点不被派生覆盖"
    );
}

#[test]
fn openai形状的回答也会进对话() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let mut state = common::状态(root.path());

    // 假服务器回 OpenAI 形状的响应。
    let (地址, _句柄) = 假供应方(
        r#"{"model":"MiniMax-M3.1-Flash",
             "choices":[{"index":0,"message":{"role":"assistant","content":"公开平台形状的回答"},"finish_reason":"stop"}],
             "usage":{"prompt_tokens":8,"completion_tokens":4}}"#,
    );
    state.text_provider = Arc::new(
        MiniMaxProvider::with_shape(
            &地址,
            "sk-test",
            "MiniMax-M3.1-Flash",
            协议形状::OpenAi,
        )
        .expect("建供应方"),
    );

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "讲讲逻辑解码".into())
        .expect("发消息应当成功");

    let 文本 = format!("{:?}", 结局.assistant_message);
    assert!(
        文本.contains("公开平台形状的回答"),
        "回复要来自 OpenAI 形状的供应方：{文本}"
    );
}

#[test]
fn 凭据文件能提供密钥() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let 环境 = 环境取值::default();

    // 桌面用户的常规方式：凭据文件里写好，不用每次 export。
    let mut 文件凭据 = 凭据::default();
    文件凭据.minimax.api_key = Some("sk-来自文件".into());
    文件凭据.minimax.base_url = Some("https://api.minimax.io/v1".into());

    let 供应方 = 选文本供应方从(&仓储, &环境, &文件凭据);

    assert_eq!(供应方.provider_id(), "minimax", "凭据文件里有关键就该用真的");
}

#[test]
fn 环境变量压过凭据文件() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-来自环境");
    环境.设("MINIMAX_BASE_URL", "https://api.minimax.io/v1");

    let mut 文件凭据 = 凭据::default();
    文件凭据.minimax.api_key = Some("sk-来自文件".into());

    // 两者都有时，环境变量赢（它是临时的、一次性的覆盖）。
    // 这一点看不出来会白找半天：改了文件却没生效。
    let 供应方 = 选文本供应方从(&仓储, &环境, &文件凭据);

    assert_eq!(供应方.provider_id(), "minimax");
}

#[test]
fn 钥匙串形式的引用在系统没有那条记录时认不出来() {
    // 认不出来就退回本地：不能拿一个猜的密钥去调远程。
    let 认不出 = v_people_desktop_lib::provider::解析密钥(
        "keychain:v-people-测试不存在的服务",
        &环境取值::default(),
    );
    assert!(认不出.is_none(), "钥匙串里没有这条记录就该认不出来");
}

#[test]
fn 认不出的引用一律不认() {
    let 环境 = 环境取值::default();

    assert!(v_people_desktop_lib::provider::解析密钥("明文密钥", &环境).is_none());
    assert!(v_people_desktop_lib::provider::解析密钥("keychain:", &环境).is_none());
}

#[test]
fn 嵌入的密钥也要能从凭据文件取() {
    // 忘了从凭据文件取密钥，配置了嵌入端点也会悄悄退回本地向量：
    // 看着「能用」，其实语义检索根本没生效。
    let mut 文件凭据 = 凭据::default();
    文件凭据.minimax.api_key = Some("sk-来自文件".into());
    文件凭据.minimax.embedding.base_url = Some("https://api.minimaxi.com/v1/embeddings".into());
    文件凭据.minimax.embedding.model = Some("embo-01".into());

    let 嵌入 = v_people_desktop_lib::provider::选嵌入模型(&环境取值::default(), &文件凭据);

    assert_eq!(
        嵌入.provider_id(),
        "minimax",
        "凭据文件里有密钥就该用真的嵌入模型"
    );
    assert_eq!(嵌入.model_id(), "embo-01");
}

// ---- 重排器：默认不开，开了才选 ----

#[test]
fn 没开开关就没有重排器() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");

    let 重排 = v_people_desktop_lib::provider::选重排器(&仓储, &环境, &凭据::default());

    assert!(
        重排.is_none(),
        "重排要调模型，默认不开：不能每次检索都白掏一次钱"
    );
}

#[test]
fn 开了开关且有凭据就有重排器() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");
    环境.设("MINIMAX_RERANK", "1");

    let 重排 = v_people_desktop_lib::provider::选重排器(&仓储, &环境, &凭据::default())
        .expect("开了开关就该有重排器");

    assert_eq!(重排.provider_id(), MINIMAX_PROVIDER_ID, "用的是同一家的供应方");
    assert_eq!(重排.model_id(), "MiniMax-M3.1-Flash", "默认用文本模型重排");
}

#[test]
fn 设了重排模型就用那个模型() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-测试");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");
    环境.设("MINIMAX_RERANK_MODEL", "MiniMax-M3");

    let 重排 = v_people_desktop_lib::provider::选重排器(&仓储, &环境, &凭据::default())
        .expect("设了重排模型就等于开了");

    assert_eq!(重排.model_id(), "MiniMax-M3", "用指定的模型重排");
}

#[test]
fn 开了开关但没凭据就没有重排器() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_RERANK", "1");

    let 重排 = v_people_desktop_lib::provider::选重排器(&仓储, &环境, &凭据::default());

    assert!(
        重排.is_none(),
        "没有端点与密钥就不重排：不能拿猜的密钥去调远程"
    );
}

#[test]
fn 重排器的诊断输出里不能有密钥() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    let mut 环境 = 环境取值::default();
    环境.设("MINIMAX_API_KEY", "sk-不能漏出去");
    环境.设("MINIMAX_BASE_URL", "https://example.invalid/v1");
    环境.设("MINIMAX_RERANK", "1");

    let 重排 = v_people_desktop_lib::provider::选重排器(&仓储, &环境, &凭据::default())
        .expect("开了开关就该有重排器");

    assert!(
        !format!("{重排:?}").contains("sk-不能漏出去"),
        "诊断输出里不能有密钥"
    );
}

// ---- 本地供应方：不借密钥 ----

use vp_application::services::settings::{本地模型档案标识, SettingsService};
use vp_domain::settings::ModelProfile;
use vp_provider::openai::LOCAL_PROVIDER_ID;

/// 配一个本地供应方。
///
/// `模型`给了就顺带建一个模型档案——本地供应方靠档案知道自己跑哪个模型。
/// 档案由应用层建：界面上点「用它」走的就是这一条路，
/// 测试自己拼一份就绕开了真正的规矩。
fn 配本地供应方(
    仓储: &vp_storage::repository::OwnedSettingsRepository,
    endpoint: Option<&str>,
    enabled: bool,
    模型: Option<&str>,
) {
    let mut 配置 = ProviderConfig::new(LOCAL_PROVIDER_ID, "本地模型", ProviderKind::Llm)
        .expect("本地供应方配置应当合法");
    配置.endpoint = endpoint.map(|值| 值.to_string());
    配置.enabled = enabled;
    配置
        .config
        .insert("local".to_string(), "true".to_string());
    仓储.save_provider(&配置).expect("保存本地供应方配置");

    if let Some(模型) = 模型 {
        SettingsService::new(仓储)
            .选用本地模型(模型)
            .expect("存本地供应方的模型档案");
    }
}

#[test]
fn 本地供应方启用时优先用本地() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配本地供应方(
        &仓储,
        Some("http://127.0.0.1:11434/v1"),
        true,
        Some("qwen2.5:7b"),
    );
    let mut 环境 = 环境取值::default();
    // 远程的凭据也在：本地优先，不代表远程不能配。
    环境.设("MINIMAX_API_KEY", "sk-测试");

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        LOCAL_PROVIDER_ID,
        "本地供应方启用时优先用本地"
    );
}

#[test]
fn 本地供应方不借密钥() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配本地供应方(
        &仓储,
        Some("http://127.0.0.1:11434/v1"),
        true,
        Some("qwen2.5:7b"),
    );
    let 环境 = 环境取值::default();

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        LOCAL_PROVIDER_ID,
        "本机推理服务默认没有密钥，不能因为没密钥就退回 mock"
    );
}

#[test]
fn 本地供应方没选模型就不启用() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    // 配了地址，但没选模型。
    配本地供应方(&仓储, Some("http://127.0.0.1:11434/v1"), true, None);
    let 环境 = 环境取值::default();

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        "local",
        "没选模型就不能启用本地供应方：不能拿一个猜的模型名去调"
    );
}

#[test]
fn 本地供应方停用时不用它() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配本地供应方(
        &仓储,
        Some("http://127.0.0.1:11434/v1"),
        false,
        Some("qwen2.5:7b"),
    );
    let 环境 = 环境取值::default();

    let 供应方 = 选文本供应方从(&仓储, &环境, &凭据::default());

    assert_eq!(
        供应方.provider_id(),
        "local",
        "停用的本地供应方不该被选中"
    );
}

#[test]
fn 后选的模型压过先选的() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 空仓储(root.path());
    配本地供应方(&仓储, Some("http://127.0.0.1:11434/v1"), true, None);

    // 两条档案：先选的那条在**标识排序**上排在后面。
    // 按标识排序取第一个会拿到错的——所以要按「最近动过」取。
    let mut 先选的 = ModelProfile::new(
        本地模型档案标识("先选的"),
        LOCAL_PROVIDER_ID,
        "先选的",
    )
    .expect("模型档案应当合法");
    先选的.updated_at = chrono::Utc::now() - chrono::Duration::minutes(5);
    仓储.save_model_profile(&先选的).expect("保存模型档案");

    let mut 后选的 = ModelProfile::new(
        本地模型档案标识("后选的"),
        LOCAL_PROVIDER_ID,
        "后选的",
    )
    .expect("模型档案应当合法");
    后选的.updated_at = chrono::Utc::now();
    仓储.save_model_profile(&后选的).expect("保存模型档案");

    let 供应方 = 选文本供应方从(&仓储, &环境取值::default(), &凭据::default());

    let 模型 = 供应方
        .models()
        .first()
        .map(|条目| 条目.model_id.clone())
        .unwrap_or_default();
    assert_eq!(模型, "后选的", "后选的模型压过先选的");
}
