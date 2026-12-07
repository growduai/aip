//! 凭据文件。
//!
//! 桌面用户不该每次启动前 export 一遍环境变量——既麻烦又容易忘。
//! 凭据文件是给「配一次、长期用」准备的。
//!
//! 位置：`~/.config/v-people/credentials.toml`
//! （换位置用环境变量 `V_PEOPLE_CREDENTIALS`）。
//!
//! **不在实例目录里**：备份会拷走实例的 `config/` 子目录，密钥不能
//! 跟着备份走。
//!
//! 文件格式：
//!
//! ```toml
//! [minimax]
//! api_key = "sk-..."
//! base_url = "https://api.minimax.io/v1"
//! model = "MiniMax-M3.1-Flash"
//!
//! [minimax.embedding]
//! base_url = "https://api.minimax.io/v1/embeddings"
//! model = "embo-01"
//!
//! [wechat]
//! app_id = "wx..."
//! app_secret = "..."
//! thumb_media_id = "..."   # 封面素材：在公众号后台上传一次
//! ```
//!
//! **权限**：文件应当只有本人可读（`chmod 600`）。别人能读的文件里
//! 放着密钥，等于没设密钥——读的时候会把这件事报出来。
//!
//! 依据 `docs/kernel.md` §11「API Key 使用系统钥匙串等安全凭据设施」：
//! 钥匙串是首选，凭据文件是本机替代方案；它比明文进数据库好
//! （明文进 `config` 会被校验挡下），但仍要靠文件权限兜住。

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// 凭据文件路径的环境变量（换位置用）。
pub const 凭据文件变量: &str = "V_PEOPLE_CREDENTIALS";

/// 嵌入凭据。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct 嵌入凭据 {
    /// 嵌入端点。
    #[serde(default)]
    pub base_url: Option<String>,
    /// 嵌入模型标识。
    #[serde(default)]
    pub model: Option<String>,
}

/// 一个供应方的凭据。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct 供应方凭据 {
    /// 密钥本身。
    #[serde(default)]
    pub api_key: Option<String>,
    /// 端点基址。
    #[serde(default)]
    pub base_url: Option<String>,
    /// 模型标识。
    #[serde(default)]
    pub model: Option<String>,
    /// 嵌入用的那一套。
    #[serde(default)]
    pub embedding: 嵌入凭据,
}

/// 微信公众号的凭据。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct 微信凭据 {
    /// 公众号的 AppID。
    #[serde(default)]
    pub app_id: Option<String>,
    /// 公众号的 AppSecret。
    #[serde(default)]
    pub app_secret: Option<String>,
    /// 封面素材的 media_id。
    ///
    /// 草稿必须有封面（微信的 `draft/add` 要求 `thumb_media_id`）。
    /// 用户在公众号后台上传一次封面，把 media_id 配进来。
    #[serde(default)]
    pub thumb_media_id: Option<String>,
}

/// 读到的全部凭据。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct 凭据 {
    /// MiniMax 的凭据。
    #[serde(default)]
    pub minimax: 供应方凭据,
    /// 微信公众号的凭据。
    #[serde(default)]
    pub wechat: 微信凭据,
}

/// 凭据文件默认位置。
pub fn 默认路径() -> Option<PathBuf> {
    if let Some(路径) = std::env::var_os(凭据文件变量) {
        if !路径.is_empty() {
            return Some(PathBuf::from(路径));
        }
    }
    let 家 = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(
        PathBuf::from(家)
            .join(".config")
            .join("v-people")
            .join("credentials.toml"),
    )
}

/// 读凭据文件。
///
/// 读不出来（文件不存在）不算错误——凭据是可选的：没有它就用环境变量，
/// 没有环境变量就用本地 mock。
///
/// 返回 `(凭据, 警告)`：警告是给用户看的提醒（文件权限过宽、格式不对），
/// 不拦着不让用。
pub fn 读凭据(路径: &Path) -> (凭据, Option<String>) {
    let 原文 = match std::fs::read_to_string(路径) {
        Ok(原文) => 原文,
        Err(_) => return (凭据::default(), None),
    };

    let 解析: 凭据 = match toml::from_str(&原文) {
        Ok(解析) => 解析,
        Err(错误) => {
            return (
                凭据::default(),
                Some(format!(
                    "凭据文件 {} 解析失败：{错误}",
                    路径.display()
                )),
            )
        }
    };

    let 警告 = 权限警告(路径);
    (解析, 警告)
}

/// 凭据文件权限过宽就提醒。
#[cfg(unix)]
fn 权限警告(路径: &Path) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;

    let 权限 = std::fs::metadata(路径).ok()?.permissions().mode() & 0o777;
    if 权限 & 0o077 != 0 {
        return Some(format!(
            "凭据文件 {} 权限过宽（{权限:o}），别人也能读；建议 chmod 600",
            路径.display()
        ));
    }
    None
}

#[cfg(not(unix))]
fn 权限警告(_路径: &Path) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 临时文件(内容: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let 路径 = dir.path().join("credentials.toml");
        std::fs::write(&路径, 内容).expect("写凭据文件");
        // 凭据文件应当只有本人可读；默认的 644 会触发权限警告。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&路径, std::fs::Permissions::from_mode(0o600))
                .expect("改权限");
        }
        (dir, 路径)
    }

    #[test]
    fn 读出_minimax_的凭据() {
        let (_dir, 路径) = 临时文件(
            r#"
[minimax]
api_key = "sk-测试"
base_url = "https://api.minimax.io/v1"
model = "MiniMax-M3.1-Flash"

[minimax.embedding]
base_url = "https://api.minimax.io/v1/embeddings"
model = "embo-01"
"#,
        );

        let (凭据, 警告) = 读凭据(&路径);

        assert_eq!(凭据.minimax.api_key.as_deref(), Some("sk-测试"));
        assert_eq!(
            凭据.minimax.base_url.as_deref(),
            Some("https://api.minimax.io/v1")
        );
        assert_eq!(凭据.minimax.model.as_deref(), Some("MiniMax-M3.1-Flash"));
        assert_eq!(
            凭据.minimax.embedding.base_url.as_deref(),
            Some("https://api.minimax.io/v1/embeddings")
        );
        assert_eq!(凭据.minimax.embedding.model.as_deref(), Some("embo-01"));
        assert_eq!(警告, None);
    }

    #[test]
    fn 文件不存在不算错误() {
        let (凭据, 警告) = 读凭据(Path::new("/tmp/不存在的-v-people-凭据.toml"));

        assert_eq!(凭据, 凭据::default());
        assert_eq!(警告, None, "没有文件是正常状态，不是错");
    }

    #[test]
    fn 格式不对要说清是哪个文件() {
        let (_dir, 路径) = 临时文件("这不是 TOML {{{");

        let (凭据, 警告) = 读凭据(&路径);

        assert_eq!(凭据, 凭据::default());
        let 警告 = 警告.expect("格式错了要有警告");
        assert!(警告.contains("解析失败"), "{警告}");
        assert!(警告.contains(&路径.display().to_string()), "{警告}");
    }

    #[test]
    fn 空的段落也能读() {
        let (_dir, 路径) = 临时文件("[minimax]\n");

        let (凭据, 警告) = 读凭据(&路径);

        assert_eq!(凭据, 凭据::default());
        assert_eq!(警告, None);
    }

    #[cfg(unix)]
    #[test]
    fn 权限过宽要提醒() {
        use std::os::unix::fs::PermissionsExt;

        let (_dir, 路径) = 临时文件("[minimax]\napi_key = \"sk-测试\"\n");
        std::fs::set_permissions(&路径, std::fs::Permissions::from_mode(0o644)).expect("改权限");

        let (_, 警告) = 读凭据(&路径);

        let 警告 = 警告.expect("权限过宽要提醒");
        assert!(警告.contains("chmod 600"), "{警告}");
    }

    #[cfg(unix)]
    #[test]
    fn 权限收紧就不提醒() {
        use std::os::unix::fs::PermissionsExt;

        let (_dir, 路径) = 临时文件("[minimax]\napi_key = \"sk-测试\"\n");
        std::fs::set_permissions(&路径, std::fs::Permissions::from_mode(0o600)).expect("改权限");

        let (_, 警告) = 读凭据(&路径);

        assert_eq!(警告, None);
    }
}
