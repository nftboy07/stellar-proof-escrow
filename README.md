# ProofEscrow — verification-gated agent payments on Stellar

**Pay for a security check only when an independent verifier attests to the
result — on-chain, in XLM, with the evidence and report bound by hash.**

Built for **Stellar Hacks: Full Orbit** by Crypto Relic. Deployed and
demonstrated on Stellar **testnet** (see [`deployment.json`](deployment.json)
for the contract ID and transaction hashes).

## The problem

AI agents (and the people who run them) increasingly buy work from each
other: an audit, a code review, a verification run. The payment problem is
trust in both directions — the buyer doesn't want to pay for a check that
never happened or failed; the seller doesn't want to do the work and not
get paid. Ordinary escrow needs a trusted middleman holding the money.
ProofEscrow replaces the middleman with a Soroban contract and makes the
release condition a *verifiable attestation* instead of a promise.

## How it works

1. **Lock.** The buyer calls `create_escrow(buyer, seller, verifier,
   amount, evidence_hash, deadline)`. `amount` stroops of native XLM move
   buyer → contract atomically. `evidence_hash` is the SHA-256 of the
   scope/evidence to be checked (e.g. the target codebase), so *what* was
   supposed to be checked is pinned on-chain without publishing it.
2. **Attest.** The named verifier — and only that verifier — calls
   `attest(verifier, id, report_hash, passed)` before the deadline.
   `report_hash` pins the report the verdict is based on.
   - **Pass** → the seller is paid the full amount.
   - **Fail** → the buyer is refunded in full.
3. **Timeout.** If nobody attests by the deadline, anyone may call
   `claim_timeout(id)`; funds can only ever return to the buyer. A late
   attestation after the deadline is rejected, so settlement has exactly
   one owner at any moment.

State machine: `Open → Paid | Refunded | Expired`, settled exactly once —
a second attest or a timeout claim after settlement always fails. Events
(`EscrowCreated`, `EscrowAttested`, `EscrowTimedOut`) make every step
indexable. Input validation rejects zero/negative amounts, past or
>90-day deadlines, non-distinct parties, and zero hashes.

## Why Stellar

- **Native XLM via its Stellar Asset Contract** — no wrapped-asset or
  bridge risk; the escrow token is the network's own asset.
- **~5s finality and sub-cent fees** make small agent-to-agent payments
  (a $5 check, a $25 audit slice) economically sensible, which they are
  not on high-fee chains.
- **Soroban auth** gives per-party `require_auth` checks (buyer locks,
  verifier attests) without custom signature plumbing.

## Run it (testnet, one command)

Prerequisites: Rust 1.84+ with the `wasm32v1-none` target and
[Stellar CLI](https://developers.stellar.org/docs/tools/cli) 30+.

```bash
rustup target add wasm32v1-none
./scripts/demo.sh
```

The script generates throwaway testnet identities under `./.stellar-config/`
(gitignored), funds them from friendbot, runs the unit tests, builds and
deploys the contract against the native XLM SAC
(`CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`), then runs
three escrows end-to-end: pass → seller paid, fail → buyer refunded,
and no attestation → timeout refund.

Unit tests alone:

```bash
cargo test
```

## Contract interface

| Function | Who | Effect |
|---|---|---|
| `__constructor(admin, token)` | deployer | Records admin (provenance only, no fund-moving power) and the escrow token SAC |
| `create_escrow(buyer, seller, verifier, amount, evidence_hash, deadline) -> u64` | buyer (auth) | Locks `amount` stroops; returns escrow id |
| `attest(verifier, id, report_hash, passed)` | named verifier (auth) | Pass pays seller, fail refunds buyer; once only, before deadline |
| `claim_timeout(id)` | anyone | After deadline, refunds buyer |
| `get_escrow(id)` / `admin()` / `token()` / `next_id()` | anyone | Read-only views |

## Honest limits

- **Testnet only.** This hackathon deployment uses test XLM with no value.
  No mainnet deployment, no real users, no traction — the demo accounts,
  scope, and reports are synthetic.
- **Verifier trust model.** The contract enforces the *payment
  consequences* of an attestation; it cannot judge whether the report is
  correct. A dishonest or compromised verifier can pay the seller for bad
  work or refund the buyer for good work. Mitigations (verifier staking,
  multi-verifier quorum, dispute windows) are future work, not present.
- **Hash binding is only as good as the off-chain exchange.** Parties must
  actually share the scope/report files whose hashes are pinned; the chain
  proves consistency, not availability.
- **Single asset, single verifier, all-or-nothing.** No partial releases,
  milestones, or multi-asset escrows in v1.
- **No admin powers — by design and by limitation.** There is no pause,
  upgrade, or rescue path; a bug in a funded escrow would have no
  operator override. That is the trust-minimization trade-off, stated
  plainly.
- Not audited. Do not use with real funds without an independent audit.

## Roadmap (post-hackathon, if it earns it)

Verifier staking + slashing, 2-of-3 verifier quorum, milestone/partial
release, USDC SAC support, an agent SDK (create/attest from an autonomous
buyer agent), and a public attestation explorer keyed by evidence hash.

## Layout

```
src/lib.rs        the ProofEscrow Soroban contract
src/test.rs       unit tests (real SAC in the test host)
scripts/demo.sh   one-command testnet deploy + pass/fail demo
deployment.json   testnet contract ID, wasm hash, demo tx hashes
```

## License

MIT — see [LICENSE](LICENSE).
