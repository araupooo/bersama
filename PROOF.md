# BERSAMA — Proof (DRAFT, Day 3 prep — 27 Nov 2026)

> Status: **live-testnet complete** (27 Nov 2026 ~21:05 WIB).
> Template published, treasury created, stream proposed and
> approved 2/2 (ACTIVE) on Esmeralda, and the first withdrawal
> (1 TARI, one epoch of accrual) landed — all hashes in §4,
> verified on the public indexer. Nothing here is posted,
> published, or submitted yet. No mainnet, no XTM.

## What BERSAMA is

[FAKTA] BERSAMA is a shared treasury (M-of-N, ownerless) where pay
streams flow per epoch, built as a Rust Ootle template. A team locks
TARI in one vault; members propose streams (pay per epoch) or one-time
payouts; money only moves once `threshold` distinct members approve.
Streams accrue per epoch and the recipient withdraws whatever has
accrued, whenever. Full description in `README.md`.

## 1. Template source + build

[FAKTA] Source: `template/src/lib.rs` (component `Bersama`,
ownerless `OwnerRule::None`; methods `create` / `fund` /
`propose_stream` / `propose_payout` / `approve` / `withdraw` /
`execute` / `cancel` / `expire` / `info` / `proposal_info` /
`accrued`; events on every transition). Scaffolded from the official
`tari-project/wasm-template` (`wasm_templates/empty`). License: MIT.

[FAKTA] Pinned versions: `tari_template_lib` **0.42.1**,
`tari_template_test_tooling` **0.55.0**, `tari_engine` 0.55.0,
rustc **1.100.0**. See `template/Cargo.lock`. Do not upgrade
mid-review — the pinned set is what the tests ran against.

[FAKTA] Release WASM: `template/target/wasm32-unknown-unknown/release/bersama.opt.wasm`
— **132,750 bytes**, sha256
`527bb4c4d7533084058230dd1de8432f6e3531ce9f7c58d3219c383ae1e04b79`
(unoptimized `bersama.wasm`: 155,106 bytes; `wasm-opt -Oz` with
bulk-memory/sign-ext/mutable-globals flags, −14.4%). [ESTIMASI]
Publish charge ≈ **0.9 TARI** by the docs' fee table (128 KiB ≈ 0.87
TARI); the wallet runs wasm-opt at publish anyway.

## 2. Engine tests — how a judge verifies them

[FAKTA] **`cargo test`: 17 passed, 0 failed** (re-verified 27 Nov
2026, 19.47 s warm; first cold build takes ~15 min).

```sh
cd template
cargo test            # requires Rust stable + wasm32-unknown-unknown target
```

[FAKTA] The 17 tests in `template/tests/test.rs` cover: creation
validation; the stream full lifecycle with exact accrual math
(`rate × epochs`, never above accrual); the payout full lifecycle;
threshold-1 activation; proposer auto-approval; and every rejection —
non-member propose/approve/cancel, double-approve, wrong-recipient
withdraw, withdraw before activation, withdraw above accrual, execute
before threshold, double execute, expiry, cancel rules,
over-budget proposals — with balance reconciliation at every step.

## 3. Simulation demo (what the video and the page show)

[FAKTA] `web/index.html` is a static, single-file demo (no server, no
wallet, no network) that mirrors the template rules one-to-one,
including the rejection messages (they match the Rust asserts
verbatim). It is labelled as a simulation everywhere on the page: a
banner states "SIMULATION — not on-chain", simulated epochs run at
20 seconds instead of the real Ootle epoch of ~20 minutes, and wallet
balances are explicitly pretend (1,000 TARI each to start). UI in
Indonesian + English.

[FAKTA] Demo video: `demo.mp4` — **55.1 s, 1280×800, 15 fps, H.264,
651,281 bytes, md5 `419ab3294fa8bfdf6fac9573ad0f02d7`**. It is a real
screen recording of the sim (Xvfb + Chrome, driven via CDP), not a
render: create a 2-of-3 treasury with 10 TARI → propose a 0.1
TARI/epoch × 10 stream to Dewi (1 TARI locks, free balance 10 → 9) →
approve as Budi (2/2, ACTIVE) → advance 3 epochs (accrued 0.4 TARI)
→ withdraw as Budi, rejected ("only the stream recipient can
withdraw") → withdraw as Dewi (0.4 TARI lands in Dewi's wallet,
vault 10 → 9.6) → propose a 0.5 TARI payout "buy domain", approve as
Budi, execute (Completed, total paid 0.9 TARI). **Zero console
errors/exceptions during the recording.** Two honest notes about the
video: it runs the English UI from the start (the page's own step 8,
"click English", is therefore already done), and accrued shows 0.4
rather than the script's 0.3 because the sim's auto-epoch ticker
advanced one extra epoch during recording — the numbers stay
internally consistent (0.1 TARI/epoch).

[FAKTA] The same flow was verified end-to-end in a real browser on
Day 2 with identical state transitions and zero console errors.

## 4. Live testnet — DONE on Esmeralda (27 Nov 2026)

[FAKTA] Status as of 27 Nov 2026 ~20:20 WIB (13:20 UTC): the full
flow ran on the Esmeralda testnet — burn → claim → publish →
treasury → stream proposed → approved 2/2 → **stream ACTIVE**.
Withdraw is pending only on the epoch clock (see below). All
transactions below are confirmed on the public Esmeralda indexer
(`final_decision: Commit` / walletd `Accepted`).

### Funding: the faucet was dry, so the burn route funded it

[FAKTA] The TariTracker community faucet (1,715 tXTR, mode live)
rejected all four claims (HTTP 202, then `status=failed`, no
transaction) — independent of amount (100 / 10 tXTR) and mode
(private / public). The official Esmeralda faucet is empty
(walletd: "The testnet faucet does not hold enough funds for a
claim. Claim tTARI by burning on L1 instead"). So the run was
funded by burning Minotari on L1, the documented route
(ootle.tari.com/guides/burn-minotari/):

- L1 burn: **100 TARI** (100,000,000 µT), L1 tx
  `9171825103999923114`, mined in L1 block **1,075,835**,
  block hash
  `c0cd9d293bbdc8e6f40757c0e0cefc95b9f3641bc18674bf9ae34f8813a255ae`,
  mined in epoch **13447**. Funded from a 10,000 tXTM testnet
  faucet claim (testnet-faucet.supportxtm.com, tx
  `9461393496984517990`).
- Ootle claim: tx
  `870c5393feda39de0c6366f1741f127f861622cc206133064a700712f15d2666`,
  `final_decision: Commit`, walletd result `Accept`, fee **13,900 µT**,
  **99.9861 tTARI** credited (stealth UTXO). Submitted by the
  walletd auto-claim the moment the consensus epoch reached
  **13448**. [FAKTA] A burn is only claimable in an epoch *after*
  the epoch it was mined in — 12 manual claim attempts were
  rejected `NotYetValid` while consensus was still 13447, all
  free (final fee 0).
- Verify: indexer
  <https://esme-indexer-a.ootle.tari.com/transactions/870c5393feda39de0c6366f1741f127f861622cc206133064a700712f15d2666/result>
  · Veil
  <https://explorer.tari.mw/tx/870c5393feda39de0c6366f1741f127f861622cc206133064a700712f15d2666>
  (Veil is a SPA — set its network to Esmeralda).

[FAKTA] The `bersama` account component did not exist on-chain
(only locally in the wallet), and the claimed funds were a stealth
UTXO, so no template call could pay fees yet. Fixed by revealing
funds to the account itself (a stealth transfer with a revealed
output creates the account component on-chain and deposits into
its vault):

- Reveal to `bersama`: tx
  `df6dc6ed7d583cc5257e33d53b2282bba1c3cd13c8582a78322e75fbd45b6fd8`,
  `Accepted`, fee 1,000,000 µT; **20 TARI revealed** into the
  account vault; component
  `component_b3557f071a59ef61157116ce6fdadc79efbdc1b2ef1a71931dd9e664a119c795`
  now exists on-chain. Balance after: 20 TARI revealed +
  ~78.99 TARI stealth. Verify:
  <https://esme-indexer-a.ootle.tari.com/transactions/df6dc6ed7d583cc5257e33d53b2282bba1c3cd13c8582a78322e75fbd45b6fd8/result>
- Reveal to second member (`bersama-member2`): tx
  `c48b7197ef26ca39ae33a7366900769f574099065c6d2b1056524cc435baefe8`,
  `Accepted`, fee 100,000 µT; **5 TARI revealed**; component
  `component_6fecf0d72bf21443e6a5d1f27e0c80ca1b8bebd1bde55e3cbb1b912820f180d1`
  now exists on-chain. Verify:
  <https://esme-indexer-a.ootle.tari.com/transactions/c48b7197ef26ca39ae33a7366900769f574099065c6d2b1056524cc435baefe8/result>

### Publish

[FAKTA] Template **Bersama** published to Esmeralda:

- Template address:
  `template_6d3cb1eb40a5d562cf4b6ee72f3a46b5f3b36af6c980680241884c31ffa0c320`
  (WASM 132,750 bytes; publish event `std.template.publish`,
  byte size 132,712; at epoch 13448).
- Publish tx:
  `deadfcf9f77bbafe25dab6ea029e54921e05ed875d7445130839d7029f02deab`,
  `Accepted`, fee **1,013,023 µT** (~1.013 TARI — the §1
  estimate of ≈0.9 TARI was close; the real fee is the one that
  counts).
- Verify: indexer
  <https://esme-indexer-a.ootle.tari.com/transactions/deadfcf9f77bbafe25dab6ea029e54921e05ed875d7445130839d7029f02deab/result>
  (`final_decision: Commit`) ·
  <https://esme-indexer-a.ootle.tari.com/templates/6d3cb1eb40a5d562cf4b6ee72f3a46b5f3b36af6c980680241884c31ffa0c320>
  (name `Bersama`, functions listed) · Veil
  <https://explorer.tari.mw/template/6d3cb1eb40a5d562cf4b6ee72f3a46b5f3b36af6c980680241884c31ffa0c320>

### Treasury + stream, end to end

[FAKTA] Treasury created — component
`component_b06ce020dcb93fdc0f0a2a493116e95aa10141b3d894fc01217aa2395bcbcb2c`,
name **"BERSAMA live-test"**, members 2 (the two accounts above),
threshold **2**, funded **10 TARI**. Create tx
`47c681a8052b0c16cdb4d366463049bc1376e1119f300ea40f8bef1f047aeaa3`,
`Accepted`, fee 3,776 µT, indexer `Commit`. Verify:
<https://esme-indexer-a.ootle.tari.com/transactions/47c681a8052b0c16cdb4d366463049bc1376e1119f300ea40f8bef1f047aeaa3/result>

[FAKTA] Stream proposed — proposal **id 1**, label "salary stream",
**1 TARI/epoch × 5 epochs** (5 TARI locked), recipient the
`bersama` account, recipient signer the `bersama` member key,
expiry 10 epochs. Propose tx
`13807a144bd413c2f095c62301799424c117823e859963c90c5cd08ecb39437d`,
`Accepted`, fee 2,860 µT, event `Bersama.StreamProposed`
(id 1, total 5,000,000 µT). The proposer auto-approved (1/2).
Verify:
<https://esme-indexer-a.ootle.tari.com/transactions/13807a144bd413c2f095c62301799424c117823e859963c90c5cd08ecb39437d/result>

[FAKTA] Second approval — member 2 approved in its own
transaction (sealed with member 2's key, fee paid from member 2's
account). Approve tx
`d2fc3c48b0c1d94f5d1cf9c98da244e86332feb81c4783ccacd3a32c7e85b342`,
`Accepted`, fee 3,064 µT, indexer `Commit`. Approvals **2/2** →
stream **ACTIVE**, start epoch **13448**, expiry epoch 13458
(read back from the on-chain component state). Verify:
<https://esme-indexer-a.ootle.tari.com/transactions/d2fc3c48b0c1d94f5d1cf9c98da244e86332feb81c4783ccacd3a32c7e85b342/result>

[FAKTA] Withdraw — **DONE.** The stream accrued `rate × whole
epochs elapsed` from start epoch 13448, so the first withdrawal
needed epoch **13449** (1 TARI). The epoch rolled to 13449 at
~13:58 UTC (epoch 13448 lasted ~55 min, longer than the ~48 min
of the previous one). One race to note honestly: the watcher
fired the withdraw the moment the indexer showed 13449, but the
validator's consensus epoch was still 13448 at execution time —
that attempt (tx
`4527c46ca7e51ea1a4a17a73a9cc537a43e3e97a4769a86e4013a1663975b0e7`)
came back `OnlyFeeAccepted` ("nothing accrued yet"), fee 1,920 µT.
Retried once consensus also read 13449, the dry run accepted,
and the real withdraw landed:

- Withdraw tx:
  `abaadb95499075f7ee9bc3ba72577c985dc2eaafa04812ec143268067f64b35b`,
  `Accepted`, fee **3,719 µT**, indexer `final_decision: Commit`.
  **1,000,000 µT (1 TARI) — exactly one epoch of accrual at
  1 TARI/epoch — deposited into the `bersama` account**
  (revealed balance 8,978,421 → 9,974,702 µT). The full
  lifecycle — create → propose → approve 2/2 → accrue →
  withdraw — is now complete on-chain.
- Verify:
  <https://esme-indexer-a.ootle.tari.com/transactions/abaadb95499075f7ee9bc3ba72577c985dc2eaafa04812ec143268067f64b35b/result>
  · Veil
  <https://explorer.tari.mw/tx/abaadb95499075f7ee9bc3ba72577c985dc2eaafa04812ec143268067f64b35b>

## 5. Honest limits

- The demo is a simulation; the template **is** published to the
  Esmeralda testnet and the treasury + stream are live on-chain
  (see §4) — the demo exists so a judge can click the flow
  without a wallet, not as a substitute for the chain.
- Not audited. Vault balances are public on-chain, as with any
  vault-based template.
- Not published to mainnet. Ootle mainnet went live 11 Nov 2026 and
  TARI only exists by burning XTM 1:1, one way, with real money —
  that step needs the owner's explicit approval and is not attempted
  for this entry.
- One deliberate design deviation from the original concept draft:
  proposal funds lock **at proposal time**, not at approval (strictly
  safer — two proposals can never race for the same free balance).
  Documented in `README.md`.

## 6. Submission checklist (Day 3)

- [ ] GitHub repo public, MIT license (parent creates the repo)
- [ ] Live demo link (host `web/index.html`)
- [ ] Forum reply in the thread `November Build Contest Thread: MVP!`
      (https://community.tari.com/t/november-build-contest-thread-mvp/520)
      — draft in `forum-post-draft.md`
- [ ] Public announcement post (Reddit r/tari) — draft in
      `announcement-draft.md`
- [ ] XTM payment address (owner: L1 XTM address, format `12...`)
- [ ] This file: fill §4 if the API key arrives; otherwise submit
      with the honest limitation as written
- [ ] Submit 30 Nov evening WIB (cutoff 1 Dec 2026 07:00 WIB)
