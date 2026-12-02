//! 用户手册命令的集成测试。
//!
//! 手册要**随应用走**：打包后资源目录里有 `user-guide.md`，
//! 开发与测试环境里那份可能不在——这时候用编译期内嵌的副本兜底。
//! 两条路都得给出同一份手册，界面上看到的手册才与仓库里的一致。

use std::fs;
use std::path::PathBuf;

use v_people_desktop_lib::help::read_user_guide_of;

/// 建一个临时目录。
fn 临时目录(名字: &str) -> PathBuf {
    let 路径 = std::env::temp_dir().join(format!("v-people-help-{名字}"));
    let _ = fs::remove_dir_all(&路径);
    fs::create_dir_all(&路径).expect("建临时目录");
    路径
}

#[test]
fn 手册标题取自正文首行() {
    let 手册 = read_user_guide_of(None).expect("读用户手册");
    assert_eq!(手册.title, "v-people 用户手册");
}

#[test]
fn 手册正文就是仓库里那一份() {
    let 手册 = read_user_guide_of(None).expect("读用户手册");
    let 仓库正文 = fs::read_to_string("../../../docs/user-guide.md").expect("读仓库里的手册");
    assert_eq!(
        手册.markdown, 仓库正文,
        "内嵌的手册必须与 docs/user-guide.md 一致"
    );
}

#[test]
fn 手册覆盖安装到限制的七节() {
    let 手册 = read_user_guide_of(None).expect("读用户手册");
    for 节 in [
        "# 1. 安装",
        "# 2. 配置",
        "# 3. 使用",
        "# 4. 隐私",
        "# 5. 备份、恢复与迁移",
        "# 6. 故障排查",
        "# 7. 当前已知限制",
    ] {
        assert!(手册.markdown.contains(节), "手册缺少「{节}」");
    }
}

#[test]
fn 资源目录里有手册就读资源目录那份() {
    let 目录 = 临时目录("打包");
    fs::write(目录.join("user-guide.md"), "# 打包后的手册\n\n正文\n").expect("写手册");

    let 手册 = read_user_guide_of(Some(目录.as_path())).expect("读用户手册");

    assert_eq!(手册.markdown, "# 打包后的手册\n\n正文\n");
    assert!(
        手册.source.contains("user-guide.md"),
        "来源要说得清是哪个文件：{}",
        手册.source
    );
}

#[test]
fn 资源目录里没有手册就用内嵌那份() {
    let 目录 = 临时目录("缺文件");

    let 手册 = read_user_guide_of(Some(目录.as_path())).expect("读用户手册");

    assert!(手册.markdown.contains("# v-people 用户手册"));
    assert!(
        手册.source.contains("内嵌"),
        "兜底的时候要说清是内嵌副本：{}",
        手册.source
    );
}
