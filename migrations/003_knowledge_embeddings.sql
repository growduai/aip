-- 知识切片的向量。
--
-- 关键词检索（BM25）只能找到「用词一样」的片段；向量检索能找到
-- 「说法不同、意思相近」的片段。向量挂在切片上，不另起一张表——
-- 切片是检索的最小单位，31 张核心表的清单不该因为多一个索引就变。
--
-- 维度与模型标识一起记：换了嵌入模型维度就变了，
-- 老向量不能和新向量混着比。
ALTER TABLE knowledge_chunks ADD COLUMN embedding BLOB;
ALTER TABLE knowledge_chunks ADD COLUMN embedding_provider TEXT;
ALTER TABLE knowledge_chunks ADD COLUMN embedding_model TEXT;
ALTER TABLE knowledge_chunks ADD COLUMN embedding_dim INTEGER;
