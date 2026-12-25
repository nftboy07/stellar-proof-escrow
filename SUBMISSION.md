# Stellar Hacks: Full Orbit — submission pack (DoraHacks BUIDL)

Deadline: 29 Dec 2026 20:00 UTC / 30 Dec 2026 01:30 IST. Venue: https://dorahacks.io/hackathon/stellar-hacks-full-orbit/detail
Entrant: Crypto Relic (solo, India), jacku705@gmail.com. Eligibility verified: 18+, India not excluded, solo allowed, no fee/KYC at entry; winner-only Didit ID+selfie + W-8BEN within 14 days of notice.

## Fields
- **Project name:** ProofEscrow — verification-gated agent payments on Stellar
- **Tagline:** Buyer agents lock XLM in a Soroban escrow; funds release only when a named verifier attests a passing report hash on-chain — fail or timeout refunds automatically.
- **Description:** AI agents increasingly buy security checks, audits and data from other agents, but payment today is either blind prepay or slow human escrow. ProofEscrow makes settlement conditional on a verification result anchored on Stellar: the buyer creates an escrow naming seller, verifier, amount, evidence hash and deadline (native XLM moves into the contract via the SAC); the verifier attests pass/fail with a report hash; pass pays the seller, fail refunds the buyer, and after the deadline anyone can trigger a timeout refund. Admin has no fund-moving power, double-settle is impossible, and every step emits events judges can verify. Built fresh in-window (25 Dec 2026), deployed and demoed on Stellar testnet with all three settlement paths executed. Honest limits: testnet only, synthetic demo hashes/amounts, verifier is a named trusted party (reputation/staking is future work), unaudited, no users/traction claimed.
- **Repo:** https://github.com/nftboy07/stellar-proof-escrow (public, MIT) — CREATE + PUSH BEFORE SUBMITTING (see parent steps)
- **Contract ID (testnet):** CDIMMGSJNVQKLWV7QR6F5A6OJHODZPN6YBO5KRUXS6LHAQUOD733YF7V
  - https://stellar.expert/explorer/testnet/contract/CDIMMGSJNVQKLWV7QR6F5A6OJHODZPN6YBO5KRUXS6LHAQUOD733YF7V
- **Tx hashes:** deploy 3540209c6d215e2512cf3259a5b1ec800f74a18674e7a0ca3f49653e6c30ee95; escrow1 create a0b252f26a747186fbef72df5b89c2b923099f5ae8911b380654559d9b974232, attest-pass 3bfda269ef4437651c434ba7e12a5bb24eb7fe0858c40882d816fcf59816bd3f; escrow2 create 416d16808488ca1e219fbab02cb65d0fd803162fec82fb30494dc3ae3aad1461, attest-fail d05d848786f4c620ba11cc834820c2ec12d442e4570fac198864093a8e12b7f0; escrow3 create 97e50bc51b2124bfadf3f360e86dcb8bebe9f1b5468f8220e914f118560255ad, timeout 4267ea18cbfc311c42ff67df4d2a9539063fd7221d26fca4b5ec80007c29e59a
- **How to run:** README/AGENTS.md in repo; `scripts/demo.sh` one-command (identities→friendbot→cargo test 8/8→build→deploy→3 escrows). Note: unset proxy env vars for cargo/stellar CLI on this VM.
- **Demo video:** optional — none; explorer links + demo.sh are evidence. Do not claim a video.

## Parent browser steps (subagent cannot operate live browser)
1. Create empty public repo nftboy07/stellar-proof-escrow via github.com/new signed in nftboy07 (verified 404 at 16:40 IST; GitHub app cannot create repos).
2. Push all files in ~/workspace/hackathons/stellar-full-orbit/ except target/ and .stellar-config/ (gitignored keys) in ONE batched push_files to main; owner awake for approval; read-back verify commit.
3. DoraHacks: register/sign in jacku705@gmail.com, open Full Orbit, submit BUIDL once with fields above before 29 Dec 20:00 UTC; check not already submitted; stop at ID/KYC/card/representation beyond submission; capture confirmation link.
