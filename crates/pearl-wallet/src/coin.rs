//! 链参数差异化模型。
//!
//! PRL 与 MDL 共享 BIP-86 / Bech32m / Schnorr 算法，仅以下三项参数不同：
//!   HRP、BIP-44 coin type、Blockbook URL。
//! 此 enum 用 `match` 在差异点返回值，避免 trait 抽象（仅 2 币种，YAGNI）。

/// 支持的币种。新增第三币种时在此枚举加变体并补完所有 `match` 分支（编译器强制）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Coin {
    Prl,
    Mdl,
}

impl Coin {
    pub fn hrp(&self) -> &'static str {
        match self {
            Self::Prl => "prl",
            Self::Mdl => "mdl",
        }
    }
    pub fn coin_type(&self) -> u32 {
        match self {
            Self::Prl => 808276,
            Self::Mdl => 778572,
        }
    }
    pub fn symbol(&self) -> &'static str {
        match self {
            Self::Prl => "PRL",
            Self::Mdl => "MDL",
        }
    }
    pub fn atom_unit(&self) -> &'static str {
        match self {
            Self::Prl => "sat",
            Self::Mdl => "grain",
        }
    }
    pub fn decimals(&self) -> u32 {
        8
    }
    /// serde Deserialize 默认值（用于 WalletFile.coin 缺省时回归 Prl）。
    pub fn default_prl() -> Self {
        Self::Prl
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_integrity() {
        assert_eq!(Coin::Prl.hrp(), "prl");
        assert_eq!(Coin::Mdl.hrp(), "mdl");
        assert_eq!(Coin::Prl.coin_type(), 808276);
        assert_eq!(Coin::Mdl.coin_type(), 778572);
        assert_eq!(Coin::Prl.symbol(), "PRL");
        assert_eq!(Coin::Mdl.symbol(), "MDL");
        assert_eq!(Coin::Prl.atom_unit(), "sat");
        assert_eq!(Coin::Mdl.atom_unit(), "grain");
        assert_eq!(Coin::Mdl.decimals(), 8);
    }

    #[test]
    fn serde_lowercase_roundtrip() {
        let json = serde_json::to_string(&Coin::Mdl).unwrap();
        assert_eq!(json, "\"mdl\"");
        let back: Coin = serde_json::from_str("\"mdl\"").unwrap();
        assert_eq!(back, Coin::Mdl);
    }

    #[test]
    fn default_prl_is_prl() {
        assert_eq!(Coin::default_prl(), Coin::Prl);
    }
}
