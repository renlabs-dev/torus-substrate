use codec::Encode;
use pallet_evm::EnsureAddressOrigin;
use polkadot_sdk::{
    frame_support::dispatch::DispatchInfo,
    frame_system,
    sp_core::H160,
    sp_runtime::{traits::SignedExtension, transaction_validity::InvalidTransaction},
};

use super::{CheckNonZeroSender, SMALL_ORDER_ENCODINGS};
use crate::{Runtime, RuntimeCall, RuntimeOrigin, interface::AccountId};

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
