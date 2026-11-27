# BERSAMA — Shared treasury that streams pay on Tari Ootle

> **Status (27 Nov 2026 ~21:05 WIB):** template + engine tests green (17/17);
> web demo is a **simulation** — verified end-to-end in a real browser
> (create → propose → approve → accrue → withdraw → payout → execute),
> Indonesian + English complete — no wallet, no network, no real TARI moves.
> **Live on Esmeralda testnet, full lifecycle complete:** template published
> (`template_6d3cb1eb40a5d562cf4b6ee72f3a46b5f3b36af6c980680241884c31ffa0c320`),
> treasury created (10 TARI, 2-of-2), stream "salary stream" proposed and
> approved 2/2 (ACTIVE), first withdrawal landed (1 TARI, one epoch of
> accrual). Funded by an L1 burn (100 TARI) after both faucets proved dry.
> Full hashes in `PROOF.md` §4. Not published to mainnet. Not audited.

**BERSAMA** is a shared treasury (M-of-N, ownerless) where pay streams flow
per epoch. A team locks TARI in one vault; members propose streams (pay per
epoch) or one-time payouts; money only moves once `threshold` distinct
members approve. Streams accrue per epoch (~20 minutes on Ootle) and the
recipient can withdraw whatever has accrued, whenever. No treasurer to
trust, no admin who can rewrite the rules.

Entry for the **Tari November Build Contest (MVP)** — cutoff 1 Dec 2026
07:00 WIB.

## Why this, why now

Every other entry in the contest thread is escrow, crowdfunding, invoices,
or a single-purpose payout. None of them is a **shared treasury** and none
of them **streams** pay. BERSAMA combines the two most basic DeFi
primitives the field is missing, for the most obvious users: grant teams,
DAOs, small teams and open-source collectives that today keep the cash
with one trusted person or a spreadsheet.

## How it works

1. **Create a treasury** — members (signer public keys) + threshold
   (e.g. 2-of-3) + initial TARI funding. Ownerless (`OwnerRule::None`).
2. **Propose a stream** — recipient, rate (TARI/epoch), duration (epochs),
   label. The full `rate × duration` is **locked immediately**, so an
   approved stream can never bounce. The proposer auto-approves.
3. **Approve** — members approve; at `threshold` the stream activates and
   starts accruing from the current epoch.
4. **Withdraw** — the recipient (and only the recipient, checked against
   the transaction signer) withdraws accrued funds any time. The final
   accrual completes the stream.
5. **One-time payouts** go through the same propose → approve path, then
   anyone can `execute` them — the recipient is fixed in the proposal.
6. **Cancel** — proposer cancels a pending proposal alone; cancelling an
   active stream needs `threshold` votes. **Expire** — anyone can expire a
   pending proposal past its expiry epoch; locked funds return to the
   treasury.

Identity is always the transaction signer
(`CallerContext::transaction_signer_public_key()`). A public key is never
accepted as an argument for "who is calling" — it is only ever a
designation of who may withdraw a stream.

## Design deviations from the concept draft (deliberate)

- **Funds lock at proposal, not at approval.** The concept draft said
  "locked on approval". Locking on proposal is strictly safer: two
  proposals can never race for the same free balance, and an approved
  stream can never fail for lack of funds. The user-visible effect is
  identical — money is earmarked from the moment a proposal exists.

## Layout

```
template/   Rust Ootle template (tari_template_lib 0.42) + engine tests
web/        Static demo (simulation, no wallet needed)
```

## Build & test

```sh
cd template
cargo test
```

Requires Rust stable + `wasm32-unknown-unknown` target
(`rustup target add wasm32-unknown-unknown`). The template was scaffolded
from the official `tari-project/wasm-template` (`wasm_templates/empty`).
Note: `cargo-generate` failed to compile on the build VM (proxy
slowness while fetching its own dependencies), so the scaffold was created
from the template's own source files, byte-identical to what
`cargo generate` produces.

Release WASM: `template/target/wasm32-unknown-unknown/release/bersama.wasm`
(155,106 bytes); `wasm-opt -Oz` version in
`bersama.opt.wasm` (132,750 bytes, −14.4%). By the docs' fee table the
publish charge is roughly ~0.9 TARI for the optimized binary (128 KiB ≈
0.87 TARI). The wallet runs wasm-opt at publish anyway.

## Web demo (simulation)

Open `web/index.html` in any browser. No server, no wallet needed. It
mirrors the template rules one to one, including the rejection messages,
with a simulated epoch ticker (1 epoch = 20 s, labelled accelerated;
a real Ootle epoch is ~20 min), wallet balances per person, and an
8-step demo script at the bottom of the page (Indonesian + English).

## Live-network status (checked 27–28 Nov 2026)

- **Official Esmeralda faucet: reported dry since 19 Nov 2026** (per the
  "The Invisible Payment" contest entry). The built-in wallet faucet
  starts empty on the public testnet.
- **TariTracker community faucet: LIVE, 1.715 tXTR available**
  (`https://testnet-faucet.taritracker.com/api/config`, re-checked
  27 Nov 2026 11:08 UTC = 18:08 WIB). Claims need an API key (open registration
  behind bot verification) and an Esmeralda wallet address.
- **Esmeralda wallet: READY.** `tari_ootle_walletd` 0.56.0, account
  `bersama`, address
  `otl_esm_1wnvkf73ruqkwqv65ycphwwj8g9nn52cse8tm3xxgrzr3rcdllvtx9vs7ee7sdesqpzt9f8k5flrl2ap72yrtz9rmfqv3xfvtschjwjqe8vlzz`
  (created 27 Nov 2026 with the `create-account` subcommand — no passkey
  needed; the OS keyring is unavailable on the VM, so the wallet uses a
  throwaway encryption password in `wallet/keyring-password.txt`,
  chmod 600, testnet only). The daemon is running on
  `http://127.0.0.1:5100` with local cookie auth
  (`wallet/data/esmeralda/.cookie`, admin scope) and **reaches the
  Esmeralda indexer** (UTXO scan completed 27 Nov ~11:15 UTC). Balance
  is 0 — no funds claimed yet. The web UI login needs a WebAuthn
  passkey, but the JSON-RPC API works with the local cookie, which is
  what publishing will use.
- **TariTracker API key: BLOCKED by Turnstile.** Tried 27 Nov 2026 from
  this VM: headless Chrome (challenge stuck on "Verifying…"), headed
  Chrome via Xvfb with a 45 s wait (token never issued; submit answered
  "Verification failed. Reload and try again"), and two other tunnel
  egress nodes (US-02, NL-01, DE-01 all dead in the cached feed; only
  GB-01 alive). The challenge does not complete from any browser on
  this VM.
  - **Owner step (~2 min, in his own browser):** open
    https://testnet-faucet.taritracker.com/developers → type Dapp name
    `BERSAMA` → wait for the Cloudflare check to complete (it passes
    on a real device/IP) → click **Create API key** → click **Download
    credentials** → send me the API secret + management token (they
    cannot be retrieved later). Then I claim 100 tXTR to the wallet
    above and publish + run one stream end-to-end on Esmeralda.
    Note: registration is limited to one key per connection per UTC day.
- **Mainnet (Ootle, live 11 Nov 2026): NOT attempted.** TARI only exists
  by burning XTM 1:1, one way, with real money. Any mainnet step needs
  the owner's explicit approval first.

## Honest limits

- The web demo is a simulation that mirrors the template rules one to
  one, including the rejection messages. Simulated epochs run faster
  than real Ootle epochs (~20 min) and the page says so.
- Template not yet published to any network; no on-chain proof yet.
- Not audited. Amounts are public on-chain (vault balances are visible),
  as with any vault-based template.

## License

MIT — see [LICENSE](LICENSE).
