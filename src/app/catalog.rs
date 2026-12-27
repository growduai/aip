//! 内置能力目录：AIP 自带、随主程序分发的能力。与外部安装的能力一样按人物选择加载。
//! `core` 的两项（对话、人格）是数字人的基本定义，不能卸下。
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Builtin {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub core: bool,
}

pub const BUILTINS: &[Builtin] = &[
    Builtin {
        id: "aip.chat",
        title: "对话",
        description: "与人物对话，使用已发布的人格和已审核记忆。",
        core: true,
    },
    Builtin {
        id: "aip.persona",
        title: "人格",
        description: "编辑和发布人格设定，形成人物提交。",
        core: true,
    },
    Builtin {
        id: "aip.document",
        title: "文档与知识",
        description: "授权目录、导入文档、检索片段、修订提案。",
        core: false,
    },
    Builtin {
        id: "aip.memory",
        title: "记忆",
        description: "从对话沉淀事实与偏好，经审核后进入上下文。",
        core: false,
    },
    Builtin {
        id: "aip.learning",
        title: "示范学习",
        description: "通过示范和纠正教规则，用新题评估掌握程度。",
        core: false,
    },
    Builtin {
        id: "aip.studio",
        title: "素材工作室",
        description: "声音、形象、品牌名、标识、片头、片尾六项素材的制作与确认。",
        core: false,
    },
    Builtin {
        id: "aip.narration",
        title: "口播与录音",
        description: "生成口播候选、试听、绑定录音。",
        core: false,
    },
    Builtin {
        id: "aip.production",
        title: "制作流程",
        description: "把文档变成讲稿、分镜和成片的任务编排与人工审核门。",
        core: false,
    },
    Builtin {
        id: "aip.bundle",
        title: "素材包导出",
        description: "按人物提交导出交换包与已确认素材。",
        core: false,
    },
];

pub fn find(id: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.id == id)
}
