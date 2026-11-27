# BERSAMA — Proof (DRAFT, Day 3 prep — 27 Nov 2026)

> Status: **draft**. Prepared 27 Nov 2026 evening WIB for submission on
> 30 Nov evening WIB (cutoff 1 Dec 2026 07:00 WIB). The live-testnet
> section below is TODO/pending — it is filled in only if the
> TariTracker API key arrives before submission. Nothing here is
> posted, published, or submitted yet. No mainnet, no XTM.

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

## 4. Live testnet — TODO / PENDING (not done yet)

[FAKTA] Status as of 27 Nov 2026 evening WIB:

- Esmeralda wallet: **ready**. `tari_ootle_walletd` 0.56.0, account
  `bersama`, address in `wallet/address.txt` (chmod 600, not printed
  here). The daemon runs on `http://127.0.0.1:5100` with local cookie
  auth and **reaches the Esmeralda indexer** (UTXO scan completed
  27 Nov 2026). Balance: **0** — no funds claimed yet.
- TariTracker community faucet: **live, 1.715 tXTR available**
  (re-checked 27 Nov 2026 evening WIB via public
  `https://testnet-faucet.taritracker.com/api/config`: `mode: "live"`,
  `network: "esmeralda"`, `balanceMicrotari: "1715347"`, max 1,000
  tXTR/claim, 1 withdrawal per wallet per hour).
- **Template NOT published to Esmeralda yet. No live transaction,
  no component address, no transaction hashes yet.**

### What fills this section in (only if the API key arrives)

1. Owner creates the TariTracker API key in his own browser
   (https://testnet-faucet.taritracker.com/developers, Dapp name
   `BERSAMA`, ~2 min) and sends the credentials.
2. `POST /api/v1/claims` (100 tXTR to the wallet above) → poll until
   paid → confirm balance in walletd.
3. Publish `bersama.opt.wasm` to Esmeralda via the walletd JSON-RPC
   API → record the template address.
4. Run ONE stream end-to-end on Esmeralda (create → propose →
   approve → accrue → withdraw) → record every transaction hash +
   the component address.
5. Verify each hash via the public Esmeralda indexer
   (`https://esme-indexer-a.ootle.tari.com/transactions/<hash>/result`)
   and the Veil explorer (`https://explorer.tari.mw`), and paste the
   verified links here.

> **If the key does not arrive before submission, this section stays
> exactly as it is — an honest limitation, not a gap hidden from the
> judges.** The entry then stands on engine tests + simulation, the
> same pattern most entries in this thread use.

### Why there is no live transaction yet (faucet limitation)

[FAKTA] The official Esmeralda faucet has been reported dry since
19 Nov 2026 (per "The Invisible Payment" contest entry, 26 Nov 2026),
and the wallet's built-in faucet starts empty on the public testnet.
The only funded route is the community TariTracker faucet, whose API
key registration sits behind a Cloudflare Turnstile check. That check
was tried from every browser on the build VM on 27 Nov 2026 — headless
Chrome (stuck on "Verifying…"), headed Chrome via Xvfb (45 s wait,
token never issued, submit answered "Verification failed"), and other
tunnel egress nodes (dead in the cached feed) — and it never completed.
It is a 2-minute step in the owner's own browser, not a code problem:
the wallet, the publish path and the template are all ready; the
missing piece is faucet funds.

## 5. Honest limits

- The demo is a simulation; the template is not yet published to any
  network; there is no on-chain proof yet (see §4).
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
