# AGENTS.md — ProofEscrow run instructions

For AI agents (and humans) working in this repo.

## What this is

A Soroban (Stellar) smart contract, `ProofEscrow`, that escrows native
XLM for a security/verification task and releases it only on a named
verifier's on-chain attestation. See README.md for the full story and
honest limits.

## Hard rules

- **Testnet only.** Never deploy to, or invoke on, Stellar mainnet from
  this repo. Network is always `testnet`
  (RPC `https://soroban-testnet.stellar.org`,
  Horizon `https://horizon-testnet.stellar.org`).
- **Never commit keys.** Identities live in `./.stellar-config/` (gitignored).
  `deployment.json` contains public keys, contract IDs and tx hashes
  only — no secret keys, no seed phrases, ever.
- Public identity is **Crypto Relic** only.
- Keep the trust model honest in any docs you touch: the verifier is
  trusted to attest honestly; the admin has no fund-moving power; the
  demo is synthetic testnet activity, not traction.

## Build / test / demo

```bash
export PATH="$HOME/.cargo/bin:$PATH"   # if cargo is not on PATH
rustup target add wasm32v1-none        # one-time
cargo test                             # unit tests (offline test host)
stellar contract build                 # wasm -> target/wasm32v1-none/release/
./scripts/demo.sh                      # full testnet deploy + pass/fail demo
```

Environment notes: `CARGO_BUILD_JOBS=2` on low-RAM machines. Requires
soroban-sdk 30 + Stellar CLI 30+ (plain `cargo build` for wasm is
rejected by the SDK; always build via `stellar contract build`).

## Key facts

- Native XLM SAC (testnet): `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`
- Amounts are stroops: 1 XLM = 10,000,000.
- Escrow ids start at 1; `next_id()` is the id the next escrow gets.
- Deadlines are unix seconds; max escrow duration 90 days.
- `attest` after the deadline fails (`DeadlinePassed`); settlement then
  belongs to the permissionless `claim_timeout` refund path.
- After any redeploy/demo, update `deployment.json` with the new
  contract ID, wasm hash, and tx hashes, and verify each on Horizon
  (`/transactions/<hash>`) before claiming it landed.
