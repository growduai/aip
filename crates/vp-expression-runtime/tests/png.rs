//! PNG 编码器的行为测试。
//!
//! 图片模态要产出**真的 PNG 文件**，所以这里不比对整份字节快照——
//! 快照只能证明「没变过」，证不明「是对的」。这里按 PNG 规范把容器
//! 拆开逐项验：文件头签名、chunk 顺序与长度字段、每个 chunk 的 CRC32、
//! IHDR 里的宽高与位深颜色类型，以及 IDAT 里 zlib 流解开后的像素
//! 是否与原图逐字节一致。
//!
//! 解码用的 zlib / deflate stored / CRC32 / adler32 都在本文件里
//! **独立写了一遍**，不复用实现侧的代码：两条独立实现算出同一个数，
//! 这个数才可信。解码器只支持 deflate 的 stored 块，因为图片模态
//! 就是用 stored 块写的；遇到别的块型直接判定为不合格。

// 测试名里必然带 PNG / IHDR / CRC32 这类缩写，rustc 的 snake_case
// 规则会把它们当成驼峰误报；中文命名是这个仓库的既定风格，豁免掉。
#![allow(non_snake_case)]

use vp_expression_runtime::png::{位图, 编码png, PngError};

/// PNG 文件头：固定的 8 字节签名。
const 签名: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// 解析出来的一个 chunk。
struct 分块<'a> {
    /// chunk 类型，4 字节 ASCII。
    类型: [u8; 4],
    /// chunk 数据。
    数据: &'a [u8],
    /// chunk 里记录下来的 CRC32。
    记录的校验: u32,
}

impl 分块<'_> {
    /// chunk 类型转成可读字符串，断言失败时好看些。
    fn 类型名(&self) -> String {
        String::from_utf8_lossy(&self.类型).to_string()
    }
}

/// 按 PNG 规范把字节流拆成 chunk 列表。
fn 拆分chunk(字节: &[u8]) -> Vec<分块<'_>> {
    assert!(字节.len() >= 8, "文件连签名都不够");
    let mut 结果 = Vec::new();
    let mut 位置 = 8; // 跳过文件头
    while 位置 < 字节.len() {
        assert!(位置 + 8 <= 字节.len(), "chunk 头被截断");
        let 长度 = u32::from_be_bytes(字节[位置..位置 + 4].try_into().unwrap()) as usize;
        let 类型 = <[u8; 4]>::try_from(&字节[位置 + 4..位置 + 8]).unwrap();
        let 起点 = 位置 + 8;
        let 终点 = 起点 + 长度;
        assert!(终点 + 4 <= 字节.len(), "chunk 数据被截断");
        let 记录的校验 = u32::from_be_bytes(字节[终点..终点 + 4].try_into().unwrap());
        结果.push(分块 {
            类型,
            数据: &字节[起点..终点],
            记录的校验,
        });
        位置 = 终点 + 4;
    }
    结果
}

/// 标准 CRC-32（多项式 0xEDB88320，PNG 用的就是这个，不是 CRC-32C）。
fn 算crc32(数据: &[u8]) -> u32 {
    let mut 校验 = 0xFFFF_FFFFu32;
    for 字节 in 数据 {
        校验 ^= u32::from(*字节);
        for _ in 0..8 {
            校验 = if 校验 & 1 == 1 {
                (校验 >> 1) ^ 0xEDB8_8320
            } else {
                校验 >> 1
            };
        }
    }
    !校验
}

/// 标准 zlib 的 adler32。
fn 算adler32(数据: &[u8]) -> u32 {
    const 模: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for 字节 in 数据 {
        a = (a + u32::from(*字节)) % 模;
        b = (b + a) % 模;
    }
    (b << 16) | a
}

/// 解开 deflate 流，只认 stored 块（BTYPE=00）。
fn 解deflate(数据: &[u8]) -> Vec<u8> {
    let mut 结果 = Vec::new();
    let mut 位置 = 0;
    loop {
        assert!(位置 < 数据.len(), "deflate 流被截断");
        let 块头 = 数据[位置];
        位置 += 1;
        assert_eq!(块头 & 0b110, 0, "只支持 stored 块，实际块型不对");
        assert!(位置 + 4 <= 数据.len(), "deflate 块头被截断");
        let 长度 = u16::from_le_bytes([数据[位置], 数据[位置 + 1]]);
        let 取反 = u16::from_le_bytes([数据[位置 + 2], 数据[位置 + 3]]);
        assert_eq!(取反, !长度, "NLEN 必须是 LEN 的按位取反");
        位置 += 4;
        let 终点 = 位置 + 长度 as usize;
        assert!(终点 <= 数据.len(), "deflate 块数据被截断");
        结果.extend_from_slice(&数据[位置..终点]);
        位置 = 终点;
        if 块头 & 1 == 1 {
            break; // BFINAL：最后一块
        }
    }
    结果
}

/// 解开 zlib 流：校验头、解 deflate、核 adler32，返回原始数据。
fn 解zlib(流: &[u8]) -> Vec<u8> {
    assert!(流.len() >= 6, "zlib 流太短");
    assert_eq!(流[0] & 0x0F, 8, "zlib 压缩方法必须是 deflate");
    let 头 = (u16::from(流[0]) << 8) | u16::from(流[1]);
    assert_eq!(头 % 31, 0, "zlib 头的校验位不对");
    let 原始 = 解deflate(&流[2..流.len() - 4]);
    let 校验 = u32::from_be_bytes(流[流.len() - 4..].try_into().unwrap());
    assert_eq!(算adler32(&原始), 校验, "adler32 校验不过");
    原始
}

/// 反滤波：只支持滤波类型 0（None），也就是原样取。
fn 反滤波(原始: &[u8], 宽: u32, 高: u32) -> Vec<u8> {
    let 行长 = 1 + 宽 as usize * 3;
    assert_eq!(原始.len(), 行长 * 高 as usize, "原始数据长度与尺寸对不上");
    let mut 像素 = Vec::with_capacity(宽 as usize * 高 as usize * 3);
    for 行 in 0..高 as usize {
        let 段 = &原始[行 * 行长..(行 + 1) * 行长];
        assert_eq!(段[0], 0, "只支持滤波类型 0");
        像素.extend_from_slice(&段[1..]);
    }
    像素
}

/// 造一张有内容的图：纯色打底，再画两块矩形，免得全零图把 bug 盖住。
fn 样例图() -> 位图 {
    let mut 图 = 位图::new(7, 5);
    图.填色([10, 20, 30]);
    图.画矩形(1, 1, 3, 2, [200, 100, 50]);
    图.画矩形(5, 3, 2, 2, [0, 255, 128]);
    图
}

#[test]
fn 文件头是标准PNG签名() {
    let 字节 = 编码png(&样例图()).expect("编码应当成功");
    assert_eq!(&字节[..8], &签名);
}

#[test]
fn chunk顺序是IHDR到IDAT到IEND且长度正确() {
    let 字节 = 编码png(&样例图()).expect("编码应当成功");
    let chunks = 拆分chunk(&字节);

    let 名字: Vec<String> = chunks.iter().map(|c| c.类型名()).collect();
    assert_eq!(名字, vec!["IHDR", "IDAT", "IEND"]);

    assert_eq!(chunks[0].数据.len(), 13, "IHDR 数据必须是 13 字节");
    assert_eq!(chunks[2].数据.len(), 0, "IEND 数据必须为空");
    assert!(
        !chunks[1].数据.is_empty(),
        "IDAT 不能为空：哪怕是纯黑图也得有 zlib 流"
    );
}

#[test]
fn 每个chunk的CRC32校验通过() {
    let 字节 = 编码png(&样例图()).expect("编码应当成功");
    for chunk in 拆分chunk(&字节) {
        let mut 待校验 = Vec::new();
        待校验.extend_from_slice(&chunk.类型);
        待校验.extend_from_slice(chunk.数据);
        assert_eq!(
            算crc32(&待校验),
            chunk.记录的校验,
            "{} 的 CRC32 对不上",
            chunk.类型名()
        );
    }
}

#[test]
fn IDAT里的zlib流解开后像素与原图一致() {
    let 图 = 样例图();
    let 字节 = 编码png(&图).expect("编码应当成功");
    let chunks = 拆分chunk(&字节);

    let 原始 = 解zlib(chunks[1].数据);
    let 像素 = 反滤波(&原始, 图.宽, 图.高);
    assert_eq!(像素, 图.像素, "解出来的像素与原图不一致");
}

#[test]
fn IHDR里的宽高位深颜色类型正确() {
    let 图 = 样例图();
    let 字节 = 编码png(&图).expect("编码应当成功");
    let chunks = 拆分chunk(&字节);
    let ihdr = chunks[0].数据;

    assert_eq!(u32::from_be_bytes(ihdr[0..4].try_into().unwrap()), 图.宽);
    assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), 图.高);
    assert_eq!(ihdr[8], 8, "位深必须是 8");
    assert_eq!(ihdr[9], 2, "颜色类型必须是 2（真彩色 RGB）");
    assert_eq!(ihdr[10], 0, "压缩方法必须是 0");
    assert_eq!(ihdr[11], 0, "滤波方法必须是 0");
    assert_eq!(ihdr[12], 0, "隔行方式必须是 0");
}

#[test]
fn 尺寸与像素数对不上时报尺寸不符() {
    let 图 = 位图 {
        宽: 2,
        高: 2,
        像素: vec![0; 5], // 应为 2×2×3 = 12 字节
    };
    let 结果 = 编码png(&图);
    assert_eq!(
        结果,
        Err(PngError::尺寸不符 {
            宽: 2,
            高: 2,
            应有: 12,
            实有: 5,
        })
    );
}

#[test]
fn 同样输入两次输出逐字节相同() {
    let 图 = 样例图();
    let 第一次 = 编码png(&图).expect("编码应当成功");
    let 第二次 = 编码png(&图).expect("编码应当成功");
    assert_eq!(第一次, 第二次, "同样的位图必须得到同样的字节");
}

#[test]
fn 超过一块的deflate也能解开() {
    // 原始数据要超过 stored 块的 65535 字节上限，才会切出多块。
    let 宽 = 200;
    let 高 = 200;
    let mut 图 = 位图::new(宽, 高);
    图.填色([7, 8, 9]);
    图.画矩形(10, 10, 50, 50, [255, 0, 0]);

    let 字节 = 编码png(&图).expect("编码应当成功");
    let chunks = 拆分chunk(&字节);
    let 原始 = 解zlib(chunks[1].数据);
    assert!(
        原始.len() > 65535,
        "这张图的原始数据应当超过一块，实际 {}",
        原始.len()
    );
    let 像素 = 反滤波(&原始, 图.宽, 图.高);
    assert_eq!(像素, 图.像素, "多块情形下解出来的像素与原图不一致");
}

#[test]
fn 空位图会被拒绝() {
    let 图 = 位图::new(0, 0);
    let 结果 = 编码png(&图);
    assert_eq!(结果, Err(PngError::尺寸非法 { 宽: 0, 高: 0 }));
}
