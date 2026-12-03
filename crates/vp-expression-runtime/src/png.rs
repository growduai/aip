//! PNG 编码：把一张位图写成 PNG 文件。
//!
//! 图片模态也要有真文件，不能落一个占位文本。这里手写 PNG 的
//! 容器结构（IHDR / IDAT / IEND）与 zlib 的 stored 块，
//! 不引入任何外部依赖。
//!
//! 编码结果是**确定性**的：同样的位图永远得到同样的字节。

/// PNG 文件头：固定 8 字节，任何 PNG 文件都以它开头。
const 签名: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// deflate 的 stored 块一次最多装 65535 字节（LEN 是 u16）。
const 每块上限: usize = 65535;

/// zlib 头：CM=8（deflate）、CINFO=7（32K 窗口），FLG 取 1 让 16 位头对 31 取模为 0。
const ZLIB头: [u8; 2] = [0x78, 0x01];

/// PNG 编码错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PngError {
    /// 位图尺寸与像素数对不上。
    #[error("位图尺寸与像素数对不上：{宽}×{高} 需要 {应有} 字节，实际 {实有} 字节")]
    尺寸不符 {
        /// 位图宽。
        宽: u32,
        /// 位图高。
        高: u32,
        /// 按尺寸应有多少字节。
        应有: usize,
        /// 实际有多少字节。
        实有: usize,
    },

    /// 位图尺寸非法。
    ///
    /// PNG 规范要求宽高都大于零：0×0 的文件结构上合法，
    /// 但严格的解码器会拒绝它。与其产出一个没人能打开的文件，
    /// 不如当场说不。
    #[error("位图尺寸非法：{宽}×{高}，宽高都要大于零")]
    尺寸非法 {
        /// 位图宽。
        宽: u32,
        /// 位图高。
        高: u32,
    },
}

/// 一张 8 位 RGB 位图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 位图 {
    /// 宽（像素）。
    pub 宽: u32,
    /// 高（像素）。
    pub 高: u32,
    /// 像素数据：每像素 3 字节，依次是 R、G、B。
    pub 像素: Vec<u8>,
}

impl 位图 {
    /// 建一张全黑的位图。
    ///
    /// 尺寸算不过来时不 panic：宁可给一张空的位图，
    /// 也不要在这里崩掉——真正该报错的是编码那一步。
    pub fn new(宽: u32, 高: u32) -> Self {
        let 字节数 = (宽 as usize)
            .checked_mul(高 as usize)
            .and_then(|像素数| 像素数.checked_mul(3))
            .unwrap_or(0);
        Self {
            宽,
            高,
            像素: vec![0; 字节数],
        }
    }

    /// 整张图填成一种颜色。
    pub fn 填色(&mut self, 色: [u8; 3]) {
        for 像素 in self.像素.as_chunks_mut::<3>().0.iter_mut() {
            像素.copy_from_slice(&色);
        }
    }

    /// 画一个矩形：超出边界的部分会被截掉。
    pub fn 画矩形(&mut self, x: u32, y: u32, 宽: u32, 高: u32, 色: [u8; 3]) {
        for 行 in y..(y + 高) {
            if 行 >= self.高 {
                break;
            }
            for 列 in x..(x + 宽) {
                if 列 >= self.宽 {
                    break;
                }
                let 起点 = ((行 as usize * self.宽 as usize) + 列 as usize) * 3;
                self.像素[起点..起点 + 3].copy_from_slice(&色);
            }
        }
    }
}

/// 把位图编码成 PNG 字节。
///
/// 容器结构是标准 PNG（IHDR / IDAT / IEND），IDAT 里放 zlib 流，
/// zlib 里放 deflate 的 stored 块——不压缩，但任何解码器都认。
/// 这里不追求压缩率：产物是要落盘留痕的，确定性与可解码更重要。
pub fn 编码png(图: &位图) -> Result<Vec<u8>, PngError> {
    // PNG 规范要求宽高都大于零。
    if 图.宽 == 0 || 图.高 == 0 {
        return Err(PngError::尺寸非法 {
            宽: 图.宽,
            高: 图.高,
        });
    }

    // 尺寸与像素数必须对得上，否则编码出来的图会被解码器当成坏文件。
    // 用 checked_mul 算「应有」：超大尺寸不该在这里溢出 panic，
    // 而该老老实实报一个「尺寸不符」。
    let 应有 = (图.宽 as usize)
        .checked_mul(图.高 as usize)
        .and_then(|像素数| 像素数.checked_mul(3))
        .unwrap_or(usize::MAX);
    if 图.像素.len() != 应有 {
        return Err(PngError::尺寸不符 {
            宽: 图.宽,
            高: 图.高,
            应有,
            实有: 图.像素.len(),
        });
    }

    let mut 输出 = Vec::new();
    输出.extend_from_slice(&签名);

    // IHDR：宽高、位深、颜色类型一次写对，解码器全靠它开图。
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&图.宽.to_be_bytes());
    ihdr.extend_from_slice(&图.高.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 位深 8、真彩色 RGB、压缩/滤波/隔行都是 0
    写chunk(&mut 输出, b"IHDR", &ihdr);

    写chunk(&mut 输出, b"IDAT", &压缩(&原始像素流(图)));

    写chunk(&mut 输出, b"IEND", &[]);

    Ok(输出)
}

/// 写出原始像素流：每行前置一个滤波字节 0，再跟该行的 RGB 像素。
fn 原始像素流(图: &位图) -> Vec<u8> {
    let 行长 = 图.宽 as usize * 3;
    let mut 原始 = Vec::with_capacity((行长 + 1) * 图.高 as usize);
    for 行 in 0..图.高 as usize {
        原始.push(0); // 滤波类型 0（None）：不做预测，原样存
        let 起点 = 行 * 行长;
        原始.extend_from_slice(&图.像素[起点..起点 + 行长]);
    }
    原始
}

/// 把原始数据包成 zlib 流：2 字节头 + deflate stored 块 + adler32。
fn 压缩(原始: &[u8]) -> Vec<u8> {
    let mut 流 = Vec::with_capacity(原始.len() + 16);
    流.extend_from_slice(&ZLIB头);

    // stored 块：一块最多 65535 字节，最后一块置 BFINAL=1。
    // 空数据也要有一个块（长度为 0），否则 deflate 流是空的，解不开。
    let mut 剩余 = 原始;
    loop {
        let 块长 = 剩余.len().min(每块上限);
        let 最后 = 块长 == 剩余.len();
        流.push(u8::from(最后)); // 低 1 位是 BFINAL，高 2 位 BTYPE=00（stored）
        流.extend_from_slice(&(块长 as u16).to_le_bytes());
        流.extend_from_slice(&(!(块长 as u16)).to_le_bytes()); // NLEN 是 LEN 的按位取反
        流.extend_from_slice(&剩余[..块长]);
        剩余 = &剩余[块长..];
        if 最后 {
            break;
        }
    }

    流.extend_from_slice(&adler32(原始).to_be_bytes());
    流
}

/// 写一个 chunk：长度（大端 u32）+ 类型 + 数据 + CRC32（大端 u32）。
fn 写chunk(输出: &mut Vec<u8>, 类型: &[u8; 4], 数据: &[u8]) {
    输出.extend_from_slice(&(数据.len() as u32).to_be_bytes());
    输出.extend_from_slice(类型);
    输出.extend_from_slice(数据);

    // CRC 只覆盖「类型 + 数据」，不含长度字段——这是 PNG 规范的要求。
    let mut 待校验 = Vec::with_capacity(4 + 数据.len());
    待校验.extend_from_slice(类型);
    待校验.extend_from_slice(数据);
    输出.extend_from_slice(&crc32(&待校验).to_be_bytes());
}

/// 标准 CRC-32：多项式 0xEDB88320，初值 0xFFFFFFFF，末尾取反。
fn crc32(数据: &[u8]) -> u32 {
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

/// 标准 zlib 的 adler32：a 从 1 起、b 从 0 起，对 65521 取模。
fn adler32(数据: &[u8]) -> u32 {
    const 模: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for 字节 in 数据 {
        a = (a + u32::from(*字节)) % 模;
        b = (b + a) % 模;
    }
    (b << 16) | a
}
