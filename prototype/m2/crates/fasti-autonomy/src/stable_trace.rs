//! M47（A3）：版本化稳定审计链哈希。
//!
//! 现有 `trace_hash` 用 `std::collections::hash_map::DefaultHasher` 计算，
//! 它的字节序与内部实现细节不在标准稳定性承诺之内，跨机器或跨工具链版本
//! 比对审计链时不能当作契约。本模块提供一条**并行**的、显式小端的
//! FNV-1a 64 链，报告里以 `trace_hash_v2` + `trace_hash_version` 暴露；
//! `trace_hash` 保持原样，既有 ci-smoke / soak / 关系对照基线不漂移。
//!
//! 口径：
//! * 每次写入都按**显式小端字节序**展开，不依赖 `Hasher` 的默认行为；
//! * 链式结构与 v1 相同：把上一轮摘要、restarts 与本条审计事件的字段依次喂进去；
//! * `write_usize` 一律零扩展为 `u64`，避免 32/64 位平台产生不同摘要。

/// `trace_hash_v2` 的算法版本号。算法或字段顺序一旦变化必须递增。
pub const TRACE_HASH_VERSION: u32 = 1;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// 显式小端的 FNV-1a 64 累加器。
#[derive(Clone, Copy, Debug)]
pub struct StableTraceHasher {
    state: u64,
}

impl Default for StableTraceHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl StableTraceHasher {
    pub const fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_byte(*byte);
        }
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// `usize` 一律按 `u64` 零扩展写入，保证 32/64 位平台摘要一致。
    pub fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    pub const fn finish(self) -> u64 {
        self.state
    }
}

/// M48.4.0：`trace_hash_semantic` 的算法版本号。语义链只链（上一轮语义摘要、
/// `restarts`、`source`、`target`、`kind`、4×`payload`），刻意不链 `id` /
/// `time_ns` / `parents` / `parent_len`，因此对「出站派生事件消耗主 id 空间」
/// 与「响应到达时刻不同」不敏感。算法或字段顺序一旦变化必须递增。
pub const TRACE_HASH_SEMANTIC_VERSION: u32 = 1;

/// M48.3：`trace_hash_outbound` 的算法版本号。它与 `trace_hash_v2` 共用同一
/// 累加器与字段顺序，但**只**链出站派生审计事件（封闭集合 {54, 55}），与两条
/// 主链互不干扰。算法或字段顺序一旦变化必须递增。
pub const TRACE_HASH_OUTBOUND_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_one() {
        assert_eq!(TRACE_HASH_VERSION, 1);
    }

    #[test]
    fn fnv_known_vectors_match() {
        let mut empty = StableTraceHasher::new();
        empty.write_bytes(b"");
        assert_eq!(empty.finish(), 0xcbf2_9ce4_8422_2325);

        let mut single = StableTraceHasher::new();
        single.write_bytes(b"a");
        assert_eq!(single.finish(), 0xaf63_dc4c_8601_ec8c);

        let mut foobar = StableTraceHasher::new();
        foobar.write_bytes(b"foobar");
        assert_eq!(foobar.finish(), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn integer_writes_are_little_endian() {
        let mut wide = StableTraceHasher::new();
        wide.write_u32(1);
        let mut bytes = StableTraceHasher::new();
        bytes.write_bytes(&[1, 0, 0, 0]);
        assert_eq!(wide.finish(), bytes.finish());

        let mut wide = StableTraceHasher::new();
        wide.write_u64(0x0102_0304_0506_0708);
        let mut bytes = StableTraceHasher::new();
        bytes.write_bytes(&[8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(wide.finish(), bytes.finish());

        let mut narrow = StableTraceHasher::new();
        narrow.write_u16(0x0102);
        let mut bytes = StableTraceHasher::new();
        bytes.write_bytes(&[2, 1]);
        assert_eq!(narrow.finish(), bytes.finish());

        let mut sized = StableTraceHasher::new();
        sized.write_usize(7);
        let mut wide = StableTraceHasher::new();
        wide.write_u64(7);
        assert_eq!(sized.finish(), wide.finish());
    }

    #[test]
    fn chained_order_is_significant() {
        let mut forward = StableTraceHasher::new();
        forward.write_u64(1);
        forward.write_u64(2);
        let mut backward = StableTraceHasher::new();
        backward.write_u64(2);
        backward.write_u64(1);
        assert_ne!(forward.finish(), backward.finish());
    }

    #[test]
    fn empty_chain_is_the_offset_basis() {
        assert_eq!(StableTraceHasher::new().finish(), 0xcbf2_9ce4_8422_2325);
    }
}
