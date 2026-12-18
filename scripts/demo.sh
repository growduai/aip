#!/usr/bin/env bash
# 一键演示：会议记录 → 带来源纪要草稿（J2 全程）
# 用法：scripts/demo.sh [chat-profile]
#   不带参数 = mock（离线零成本）；带 profile 名 = 真实模型（需已 configure + test）
# 前置：工作区目录不存在（脚本创建临时工作区）；MiniMax/GLM Key 已按 README 配好
set -euo pipefail
cd "$(dirname "$0")/.."
AIP="target/debug/aip"
[ -x "$AIP" ] || { echo "先 cargo build"; exit 1; }

WS="${TMPDIR:-/tmp}/aip-demo-$(date +%s)"
PROFILE="${1:-mock}"

echo "════ aip 演示：会议记录 → 带来源纪要 ════"
echo "工作区：$WS    模型：$PROFILE"
echo

echo "── 1. 初始化工作区 ──"
$AIP --workspace "$WS" workspace init

echo "── 2. 创建数字人 Alice ──"
$AIP --workspace "$WS" person create --name Alice --bio "文档协作数字人"

echo "── 3. 授权会议记录目录并导入 ──"
CORPUS="$WS-corpus"
mkdir -p "$CORPUS"
cat > "$CORPUS/meeting.md" <<'EOF'
# 产品发布决策会议

时间：2026-12-15

## 会议内容

经过讨论，团队确认新版本发布日期定在 12 月 24 日。

市场部提出需要提前一周开始预热宣传。

## 决策事项

1. 发布日期：12 月 24 日（由技术负责人王强确认）。
2. 预热宣传从 12 月 17 日开始，由市场部李娜负责。
3. 客服团队需要在发布前准备好 FAQ 文档。

## 遗留问题

预算审批结果尚未下来，等待财务部周五回复。
EOF
$AIP --workspace "$WS" document workspace add "$CORPUS" --access read
$AIP --workspace "$WS" document add "$CORPUS/meeting.md" --person Alice

echo "── 4. 提交基线版本（时间线） ──"
$AIP --workspace "$WS" person commit Alice -m "导入会议记录"

echo "── 5. 对话：带来源起草纪要 ──"
$AIP --workspace "$WS" chat Alice --model "$PROFILE" \
    --message '根据已授权的会议记录起草决策纪要。分「决策」「行动项」「待确认」三节；每条事实标注（来源：<document_id>@rev<revision> span <起>-<止>）；不编造，缺失放待确认。完成后报告草稿 ID。'

echo
echo "── 演示完成 ──"
echo "后续可试："
echo "  $AIP --workspace $WS document list --person Alice"
echo "  $AIP --workspace $WS document show <草稿id> --person Alice"
echo "  $AIP --workspace $WS chat Alice --conversation <会话id>   # 会话恢复"
echo "  $AIP --workspace $WS workspace backup                    # 备份"
echo "清理：rm -rf $WS $CORPUS"
