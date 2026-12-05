use std::collections::BTreeSet;

use codec::Encode;
use curve25519_dalek::{
    constants::{ED25519_BASEPOINT_COMPRESSED, EIGHT_TORSION},
    edwards::CompressedEdwardsY,
};
use pallet_evm::EnsureAddressOrigin;
use polkadot_sdk::{
    frame_support::dispatch::DispatchInfo,
    frame_system,
    sp_core::H160,
    sp_runtime::{traits::SignedExtension, transaction_validity::InvalidTransaction},
};

use super::{CheckNonZeroSender, SMALL_ORDER_ENCODINGS, is_small_order_ed25519_encoding};
use crate::{Runtime, RuntimeCall, RuntimeOrigin, interface::AccountId};

/// Little-endian bytes of the field prime `p = 2^255 - 19`.
const FIELD_PRIME: [u8; 32] = {
    let mut bytes = [0xff; 32];
    bytes[0] = 0xed;
    bytes[31] = 0x7f;
    bytes
};

/// `y + p`, when that still fits in the 255 bits an encoding has for `y`.
fn plus_field_prime(y: [u8; 32]) -> Option<[u8; 32]> {
    let mut sum = [0; 32];
    let mut carry = 0;
    for ((out, y_byte), p_byte) in sum.iter_mut().zip(y).zip(FIELD_PRIME) {
        let [low, high] = u16::from(y_byte)
            .saturating_add(u16::from(p_byte))
            .saturating_add(carry)
            .to_le_bytes();
        *out = low;
        carry = u16::from(high);
    }
    let fits = carry == 0 && sum.last().is_some_and(|last| last & 0x80 == 0);
    fits.then_some(sum)
}

fn with_sign_bit(mut encoding: [u8; 32], sign_bit: u8) -> Result<[u8; 32], &'static str> {
    let last = encoding.last_mut().ok_or("invalid test fixture")?;
    *last = (*last & 0x7f) | sign_bit;
    Ok(encoding)
}

/// Checks the hardcoded table against the curve library the node decodes keys
/// with, so a wrong or missing row fails here instead of going unnoticed.
#[test]
fn table_is_exactly_the_small_order_points_of_the_curve() -> Result<(), &'static str> {
    // What the table blocks: every row, with either sign bit.
    let mut blocked = BTreeSet::new();
    for row in SMALL_ORDER_ENCODINGS {
        for sign_bit in [0, 0x80] {
            blocked.insert(with_sign_bit(row, sign_bit)?);
        }
    }
    assert_eq!(blocked.len(), 14);

    // The curve group has order `8 * l` with `l` prime, so exactly 8 points
    // satisfy `8P = 0`. Eight distinct points passing that check are all of them.
    let torsion: BTreeSet<_> = EIGHT_TORSION
        .iter()
        .map(|point| point.compress().to_bytes())
        .collect();
    assert_eq!(torsion.len(), 8);
    assert!(EIGHT_TORSION.iter().all(|point| point.is_small_order()));

    // Every byte string the decoder maps to one of them. It reduces `y` modulo
    // `p` and applies the sign bit to `x`, so the candidates are `y` and
    // `y + p`, each with either sign bit.
    let mut derived = BTreeSet::new();
    for point in EIGHT_TORSION {
        let y = with_sign_bit(point.compress().to_bytes(), 0)?;
        for y_encoding in [Some(y), plus_field_prime(y)].into_iter().flatten() {
            for sign_bit in [0, 0x80] {
                let encoding = with_sign_bit(y_encoding, sign_bit)?;
                let decoded = CompressedEdwardsY(encoding)
                    .decompress()
                    .ok_or("a small-order encoding failed to decode")?;
                assert!(decoded.is_small_order());
                derived.insert(encoding);
            }
        }
    }

    assert_eq!(derived, blocked);
    assert!(
        derived
            .iter()
            .all(|encoding| is_small_order_ed25519_encoding(encoding))
    );
    assert!(!is_small_order_ed25519_encoding(
        ED25519_BASEPOINT_COMPRESSED.as_bytes()
    ));
    Ok(())
}

#[test]
fn rejects_all_weak_encodings_in_validation_and_pre_dispatch() -> Result<(), &'static str> {
    let call = RuntimeCall::System(frame_system::Call::remark { remark: Vec::new() });
    let info = DispatchInfo::default();
    for mut encoding in SMALL_ORDER_ENCODINGS {
        for sign_bit in [0, 0x80] {
            let Some(last) = encoding.last_mut() else {
                return Err("invalid test fixture");
            };
            *last |= sign_bit;
            let account = AccountId::from(encoding);
            assert_eq!(
                CheckNonZeroSender.validate(&account, &call, &info, 0),
                Err(InvalidTransaction::BadSigner.into())
            );
            assert_eq!(
                CheckNonZeroSender.pre_dispatch(&account, &call, &info, 0),
                Err(InvalidTransaction::BadSigner.into())
            );
        }
    }
    Ok(())
}

#[test]
fn preserves_ordinary_signers_and_extension_encoding() {
    let call = RuntimeCall::System(frame_system::Call::remark { remark: Vec::new() });
    let info = DispatchInfo::default();
    let account = AccountId::from([42; 32]);
    assert!(
        CheckNonZeroSender
            .validate(&account, &call, &info, 0)
            .is_ok()
    );
    assert!(
        CheckNonZeroSender
            .pre_dispatch(&account, &call, &info, 0)
            .is_ok()
    );
    let upstream = frame_system::CheckNonZeroSender::<Runtime>::new();
    assert_eq!(CheckNonZeroSender.encode(), upstream.encode());
    assert_eq!(
        CheckNonZeroSender.additional_signed(),
        upstream.additional_signed()
    );
    assert_eq!(
        CheckNonZeroSender::IDENTIFIER,
        <frame_system::CheckNonZeroSender<Runtime> as SignedExtension>::IDENTIFIER
    );
}

#[test]
fn evm_origins_reject_zero_and_preserve_nonzero_matching() -> Result<(), &'static str> {
    type CallOrigin = <Runtime as pallet_evm::Config>::CallOrigin;
    type WithdrawOrigin = <Runtime as pallet_evm::Config>::WithdrawOrigin;
    let weak: AccountId =
        "0000000000000000000000000000000000000000000000000000000000000080".parse()?;
    let signed = RuntimeOrigin::signed(AccountId::from([42; 32]));
    let address = H160::repeat_byte(42);
    for (source, origin, accepted) in [
        (H160::zero(), RuntimeOrigin::signed(weak), false),
        (address, signed.clone(), true),
        (H160::repeat_byte(43), signed, false),
        (address, RuntimeOrigin::root(), false),
        (address, RuntimeOrigin::none(), false),
    ] {
        assert_eq!(
            CallOrigin::try_address_origin(&source, origin.clone()).is_ok(),
            accepted
        );
        assert_eq!(
            WithdrawOrigin::try_address_origin(&source, origin).is_ok(),
            accepted
        );
    }
    Ok(())
}
