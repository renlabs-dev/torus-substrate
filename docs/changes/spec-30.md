# Spec 30 Changelog

This release hardens transaction validation and the native-to-EVM origin check against signer encodings that no secret controls.

## 1. Extrinsics

No extrinsics were added, changed, or removed.

## 2. Events

No events were added, changed, or removed.

## 3. Storage Items

No storage items were added, changed, or removed.

## 4. Transaction Validation

- Runtime `spec_version` is bumped from `29` to `30`. `transaction_version` is unchanged.
- `frame_system::CheckNonZeroSender` is replaced in `SignedExtra` by `signer_checks::CheckNonZeroSender`. It keeps the same identifier and empty payload, so the extrinsic wire format is identical and clients need no update.
- Signed extrinsics whose sender is one of the 14 small-order Ed25519 public-key encodings are rejected with `InvalidTransaction::BadSigner`, in both pool validation and block execution. ZIP-215 signature verification accepts those encodings, and under `MultiSignature` the account id is the raw public key; the stock extension only banned the all-zero encoding.
- The blocked set is the seven table rows in `runtime/src/signer_checks.rs`, each with either sign bit. A test derives the same set from the torsion points of `curve25519-dalek`.

## 5. EVM Origins

- `pallet_evm`'s `CallOrigin` and `WithdrawOrigin` are now `signer_checks::EnsureAddressTruncatedNonZero`.
- Native `evm.call`, `evm.create`, `evm.create2` and `evm.withdraw` are refused when the requested EVM address is `address(0)`. Every other address keeps the existing rule: the signer's first 20 bytes must equal the address.
- `eth_call` and gas estimation are unaffected, because the RPC simulation path does not use these origin checks. Ethereum-signed transactions are unaffected.

## 6. Runtime Migration

No migration runs. Pallet storage versions are unchanged.

## 7. Deployment

- Enacted on mainnet in block `7576576` on 2026-12-06 at 13:19:20 UTC.
- Enacted artifact: `torus_runtime.compact.compressed.wasm`, 727,828 bytes, sha256 `f145eb7150adf9fb50065bd0dbe26482a597ed507319fa33aa4020d1cf71f23c`, on-chain code hash `0xbc48cc3705b4179a66e54f774f0fdf84392182d4214209c24ca331752e3b77c9`.
- The sha256 quoted in [#164](https://github.com/renlabs-dev/torus-substrate/pull/164) (`7820d766…`) is a build of the same commit with the toolchain installed at a different path. The two files differ only in embedded source paths.
