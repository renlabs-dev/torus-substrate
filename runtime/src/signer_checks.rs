//! Sender hardening adapted from https://github.com/RaoFoundation/subtensor/pull/3177.
//! Preserves the existing signed-extension identifier and empty SCALE payload.

use codec::{Decode, Encode};
use pallet_evm::{EnsureAddressOrigin, EnsureAddressTruncated};
use polkadot_sdk::{
    frame_system,
    sp_core::H160,
    sp_runtime::{
        traits::{DispatchInfoOf, SignedExtension},
        transaction_validity::{InvalidTransaction, TransactionValidity, TransactionValidityError},
    },
};
use scale_info::TypeInfo;

use crate::{Runtime, RuntimeCall, RuntimeOrigin, interface::AccountId};

// Small-order encodings with the sign bit cleared, including noncanonical
// encodings. Each row represents two byte encodings accepted by ZIP-215.
const SMALL_ORDER_ENCODINGS: [[u8; 32]; 7] = [
    [0x00; 32],
    [
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ],
    [
        0x26, 0xe8, 0x95, 0x8f, 0xc2, 0xb2, 0x27, 0xb0, 0x45, 0xc3, 0xf4, 0x89, 0xf2, 0xef, 0x98,
        0xf0, 0xd5, 0xdf, 0xac, 0x05, 0xd3, 0xc6, 0x33, 0x39, 0xb1, 0x38, 0x02, 0x88, 0x6d, 0x53,
        0xfc, 0x05,
    ],
    [
        0xc7, 0x17, 0x6a, 0x70, 0x3d, 0x4d, 0xd8, 0x4f, 0xba, 0x3c, 0x0b, 0x76, 0x0d, 0x10, 0x67,
        0x0f, 0x2a, 0x20, 0x53, 0xfa, 0x2c, 0x39, 0xcc, 0xc6, 0x4e, 0xc7, 0xfd, 0x77, 0x92, 0xac,
        0x03, 0x7a,
    ],
    [
        0xec, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x7f,
    ],
    [
        0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x7f,
    ],
    [
        0xee, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0x7f,
    ],
];

fn is_small_order_ed25519_encoding(bytes: &[u8]) -> bool {
    let Ok(mut encoding) = <[u8; 32]>::try_from(bytes) else {
        return false;
    };
    let Some(last) = encoding.last_mut() else {
        return false;
    };
    *last &= 0x7f;
    SMALL_ORDER_ENCODINGS.contains(&encoding)
}

/// Rejects weak signer encodings while retaining the upstream zero-sender check.
#[derive(Clone, Debug, Default, Decode, Encode, Eq, PartialEq, TypeInfo)]
pub struct CheckNonZeroSender;

impl SignedExtension for CheckNonZeroSender {
    const IDENTIFIER: &'static str = "CheckNonZeroSender";
    type AccountId = AccountId;
    type Call = RuntimeCall;
    type AdditionalSigned = ();
    type Pre = ();

    fn additional_signed(&self) -> Result<(), TransactionValidityError> {
        Ok(())
    }

    fn validate(
        &self,
        who: &AccountId,
        call: &RuntimeCall,
        info: &DispatchInfoOf<RuntimeCall>,
        len: usize,
    ) -> TransactionValidity {
        if who.using_encoded(is_small_order_ed25519_encoding) {
            return Err(InvalidTransaction::BadSigner.into());
        }
        frame_system::CheckNonZeroSender::<Runtime>::new().validate(who, call, info, len)
    }

    fn pre_dispatch(
        self,
        who: &AccountId,
        call: &RuntimeCall,
        info: &DispatchInfoOf<RuntimeCall>,
        len: usize,
    ) -> Result<(), TransactionValidityError> {
        self.validate(who, call, info, len)?;
        Ok(())
    }
}

/// Retains native-to-EVM prefix matching but refuses to act as address zero.
pub struct EnsureAddressTruncatedNonZero;

impl EnsureAddressOrigin<RuntimeOrigin> for EnsureAddressTruncatedNonZero {
    type Success = AccountId;

    fn try_address_origin(
        address: &H160,
        origin: RuntimeOrigin,
    ) -> Result<AccountId, RuntimeOrigin> {
        if address.is_zero() {
            return Err(origin);
        }
        EnsureAddressTruncated::try_address_origin(address, origin)
    }
}

#[cfg(test)]
#[path = "../tests/signer_checks/mod.rs"]
mod tests;
