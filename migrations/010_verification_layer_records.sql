-- 核验逐层明细：每条知识、每一层核验，各留一行。
--
-- 依据 `kernel.md` §2.7.5：核验分四层（L0 确定性 → L1 结构 → L2 语义 → L3 人工），
-- `knowledge_items.verification_layers` 存的是**摘要串**
-- （形如 `L0:pass,L1:pass,L2:skip,L3:n/a`），答的是「结论是什么」。
--
-- **摘要答不了「为什么」**：L0 没过的时候，判据逐条结果（解析失败？
-- 编码异常？内容为空？）没有落库，用户问「为什么这条没过」就答不上来；
-- L3 的人工裁决也一样——谁裁的、什么时候裁的，摘要串里根本没有位置。
--
-- 所以逐层明细单独一张表：
-- knowledge_id ← 哪一条知识
-- layer        ← 哪一层（L0 / L1 / L2 / L3）
-- outcome      ← 这一层的结论（pass / fail / skip / pending / n/a）
-- note         ← 这一层的说明：判据逐条结果、模型判词、裁决理由
-- verifier     ← 这一层是谁核的：deterministic / model / human:<editor_id>
-- verified_at  ← 这一层核完的时间
--
-- **没跑过的层没有核验人**：被跳过的层没被人看过，
-- 给它挂一个核验人等于说「有人核过这一层」——那是假话。
--
-- **加表**：表数 35 → 36（守卫盯着）。
CREATE TABLE verification_layer_records (
    knowledge_id  TEXT NOT NULL REFERENCES knowledge_items(knowledge_id) ON DELETE CASCADE,
    layer         TEXT NOT NULL CHECK (layer IN ('L0', 'L1', 'L2', 'L3')),
    outcome       TEXT NOT NULL CHECK (outcome IN ('pass', 'fail', 'skip', 'pending', 'n/a')),
    note          TEXT,
    verifier      TEXT,
    verified_at   TEXT,
    PRIMARY KEY (knowledge_id, layer)
);

CREATE INDEX idx_verification_layer_records_verifier
    ON verification_layer_records (verifier);
