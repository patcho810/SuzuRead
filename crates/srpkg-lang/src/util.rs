//! byte→UTF-16 offset 映射 + 假名归一等纯字符串工具。

/// 把一段文本预处理成"UTF-8 byte index → UTF-16 code unit index"的映射。
///
/// lindera 给出的 token 边界是 byte offset（相对输入 UTF-8 字符串），但 spec 2.1 的
/// `Token.s` / `Token.e` 要求是 UTF-16 code unit 下标（与 JS String 原生一致）。
/// 直接对每个 token 做 `text[..bytes].encode_utf16().count()` 是 O(n·m)，句子稍长就慢；
/// 一次 O(n) 扫描建映射，之后 O(1) 查表。
///
/// 返回向量长度 = `text.len() + 1`。字符边界位置保存 `text[..i]` 的 UTF-16 code unit
/// 数，非字符边界保存 `None`，调用方可据此拒绝无效 token 边界。
pub fn utf8_to_utf16_offsets(text: &str) -> Vec<Option<usize>> {
    let mut map = vec![None; text.len() + 1];
    let mut utf16_count = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        // char_indices 只在字符起始处给出 (byte_idx, ch)；起始位置的映射值 = 之前累计。
        map[byte_idx] = Some(utf16_count);
        utf16_count += ch.len_utf16();
    }
    // 末尾哨兵：整串结束时的累计值。
    map[text.len()] = Some(utf16_count);
    map
}

/// 片假名 → 平假名归一（Unicode 0x30A1..=0x30F6 → 0x3041..=0x3096）。
///
/// lindera IPAdic 的 feature[7]（读音）是全片假名（如 `ケフ`）；spec 里 `Token.phonetic`
/// 约定用平假名（对齐 `samples/demo` 与阅读页 ruby 渲染）。其他字符原样透传：
/// 已经是平假名的、拉丁字母、数字、片假名扩展区（コ/ヲ 以外的假名扩展）都不动。
pub fn katakana_to_hiragana(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        // 覆盖 ァ(30A1) - ヶ(30F6)。ー(30FC 长音)与浊/半浊点在此范围外，保持原样。
        if (0x30A1..=0x30F6).contains(&code) {
            // 0x30A1 - 0x3041 = 0x60；直接减 96 即得对应平假名码位。
            if let Some(hira) = char::from_u32(code - 0x60) {
                out.push(hira);
                continue;
            }
        }
        out.push(ch);
    }
    out
}
