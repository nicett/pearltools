#![allow(unused)]
use pearl_wallet::wallet::signer::{from_atoms, select_utxos, to_atoms, Utxo};

#[test]
fn to_atoms_rounds_correctly() {
    assert_eq!(to_atoms(1.0), 100_000_000);
    assert_eq!(to_atoms(0.5), 50_000_000);
    assert_eq!(to_atoms(0.00000001), 1);
}

#[test]
fn from_atoms_rounds_correctly() {
    assert_eq!(from_atoms(100_000_000), 1.0);
    assert_eq!(from_atoms(50_000_000), 0.5);
}

#[test]
fn select_utxos_picks_largest_first() {
    let utxos = vec![
        Utxo {
            txid: "a".into(),
            vout: 0,
            amount: 1000,
            address: "x".into(),
            confirmations: 1,
            derivation_index: None,
            change: 0,
        },
        Utxo {
            txid: "b".into(),
            vout: 0,
            amount: 5000,
            address: "x".into(),
            confirmations: 1,
            derivation_index: None,
            change: 0,
        },
        Utxo {
            txid: "c".into(),
            vout: 0,
            amount: 3000,
            address: "x".into(),
            confirmations: 1,
            derivation_index: None,
            change: 0,
        },
    ];
    let (selected, change) = select_utxos(&utxos, 4000, 2).unwrap();
    assert!(selected.iter().map(|u| u.amount).sum::<u64>() >= 4000);
    assert!(
        selected[0].amount >= selected[selected.len() - 1].amount,
        "should be sorted desc"
    );
}

#[test]
fn select_utxos_fails_on_insufficient() {
    let utxos = vec![Utxo {
        txid: "a".into(),
        vout: 0,
        amount: 100,
        address: "x".into(),
        confirmations: 1,
        derivation_index: None,
        change: 0,
    }];
    let result = select_utxos(&utxos, 1000, 2);
    assert!(result.is_err(), "should fail when insufficient funds");
}
