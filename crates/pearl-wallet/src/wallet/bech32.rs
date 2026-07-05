use anyhow::{anyhow, Result};

use crate::coin::Coin;

// Bech32m charset
const BECH32_CHARSET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32M_CONST: u32 = 0x2bc830a3;

pub fn bech32_polymod(values: &[u8]) -> u32 {
    let generator = [0x3b6a57b2u32, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let mut chk: u32 = 1;
    for &v in values {
        let b = (chk >> 25) as usize;
        chk = (chk & 0x1ffffff) << 5 ^ (v as u32);
        for i in 0..5 {
            if (b >> i) & 1 == 1 {
                chk ^= generator[i];
            }
        }
    }
    chk
}

pub fn bech32_hrp_expand(hrp: &str) -> Vec<u8> {
    let mut result: Vec<u8> = hrp.bytes().map(|b| b >> 5).collect();
    result.push(0);
    result.extend(hrp.bytes().map(|b| b & 31));
    result
}

pub fn convert_bits(data: &[u8], from_bits: u32, to_bits: u32, pad: bool) -> Result<Vec<u8>> {
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    let mut ret = Vec::new();
    let maxv: u32 = (1 << to_bits) - 1;

    for &v in data {
        let v32 = v as u32;
        if (v32 >> from_bits) != 0 {
            return Err(anyhow!("Invalid data for bit conversion"));
        }
        acc = (acc << from_bits) | v32;
        bits += from_bits;
        while bits >= to_bits {
            bits -= to_bits;
            ret.push(((acc >> bits) & maxv) as u8);
        }
    }
    if pad {
        if bits > 0 {
            ret.push(((acc << (to_bits - bits)) & maxv) as u8);
        }
    }
    Ok(ret)
}

pub fn decode_pearl_address(coin: Coin, address: &str) -> Result<([u8; 32], u8)> {
    let hrp = coin.hrp();
    let prefix = format!("{}1", hrp);
    if !address.starts_with(&prefix) {
        return Err(anyhow!("Not a {} address", coin.symbol()));
    }
    let body = &address[prefix.len()..];
    let mut values = Vec::new();
    for c in body.chars() {
        let pos = BECH32_CHARSET.iter().position(|&b| b == c as u8)
            .ok_or_else(|| anyhow!("Invalid character in address"))?;
        values.push(pos as u8);
    }
    let hrp_expanded = bech32_hrp_expand(hrp);
    let mut all = hrp_expanded;
    all.extend(&values);
    if bech32_polymod(&all) != BECH32M_CONST {
        return Err(anyhow!("Invalid checksum"));
    }
    
    // Data is values[:-6] (without checksum)
    let data = &values[..values.len() - 6];
    let witness_version = data[0];
    let witness_program = convert_bits(&data[1..], 5, 8, false)?;
    if witness_program.len() != 32 {
        return Err(anyhow!("Invalid witness program length"));
    }
    let mut program = [0u8; 32];
    program.copy_from_slice(&witness_program);
    Ok((program, witness_version))
}

pub fn encode_pearl_address(coin: Coin, witness_program: &[u8; 32], witness_version: u8) -> Result<String> {
    let hrp = coin.hrp();
    let converted = convert_bits(witness_program, 8, 5, true)?;
    let mut data_with_version = vec![witness_version];
    data_with_version.extend(converted);
    let mut combined = data_with_version.clone();
    combined.extend_from_slice(&[0; 6]);
    let hrp_expanded = bech32_hrp_expand(hrp);
    let mut all = hrp_expanded.clone();
    all.extend(&combined);
    let polymod = bech32_polymod(&all) ^ BECH32M_CONST;
    for i in 0..6 {
        combined[data_with_version.len() + i] = ((polymod >> (5 * (5 - i))) & 31) as u8;
    }
    let mut result = String::from(hrp);
    result.push('1');
    for &v in &combined {
        result.push(BECH32_CHARSET[v as usize] as char);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_valid_address() {
        let address = "prl1pmv6lq8jrd5kn2rv8l9402npllze6gzaj0thtatd6ff0nmqe2pv7sspgwtu";
        let (program, version) = decode_pearl_address(Coin::Prl, address).unwrap();
        assert_eq!(version, 1);
        assert_eq!(program.len(), 32);
    }

    #[test]
    fn test_decode_invalid_address() {
        assert!(decode_pearl_address(Coin::Prl, "prl1badaddress").is_err());
        assert!(decode_pearl_address(Coin::Prl, "bc1qtest").is_err());
        assert!(decode_pearl_address(Coin::Prl, "prl1").is_err());
    }

    #[test]
    fn test_encode_decode_roundtrip() {
        let program = [0x12u8; 32];
        let address = encode_pearl_address(Coin::Prl, &program, 1).unwrap();
        assert!(address.starts_with("prl1"));

        let (decoded_program, decoded_version) = decode_pearl_address(Coin::Prl, &address).unwrap();
        assert_eq!(decoded_program, program);
        assert_eq!(decoded_version, 1);
    }

    #[test]
    fn test_encode_mdl_address() {
        let program = [0x12u8; 32];
        let address = encode_pearl_address(Coin::Mdl, &program, 1).unwrap();
        assert!(address.starts_with("mdl1"));
        let (decoded_program, decoded_version) = decode_pearl_address(Coin::Mdl, &address).unwrap();
        assert_eq!(decoded_program, program);
        assert_eq!(decoded_version, 1);
    }
}
