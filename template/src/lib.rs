// SPDX-License-Identifier: MIT
//! BERSAMA — shared treasury that streams pay on Tari Ootle.
//!
//! One component = one team treasury. Members (public keys) propose
//! streams (pay per epoch) and one-time payouts; a proposal only moves
//! money once `threshold` distinct members have approved it. Streams
//! accrue per epoch (~20 min on Ootle) and the recipient can withdraw
//! whatever has accrued at any time. The component is ownerless
//! (`OwnerRule::None`): nobody can rewrite the rules after creation.
//!
//! Money safety, by design:
//! * Funds for a proposal are LOCKED at proposal time, so an approved
//!   stream can never bounce for lack of funds. (The concept draft said
//!   "locked on approval"; locking on proposal is strictly safer — no
//!   race between two proposals — and is documented as a deliberate
//!   deviation in README.md.)
//! * Identity is always the transaction signer
//!   (`CallerContext::transaction_signer_public_key()`). A public key is
//!   never accepted as an argument for "who is calling" — it is only
//!   ever a designation of who may withdraw a stream.
//! * Every payout goes to a fixed recipient address stored in the
//!   proposal; there is no way to redirect funds after approval.
//!
//! Amounts are micro-Tari (µT): 1 TARI = 1,000,000 µT.

use tari_template_lib::prelude::*;

#[template]
mod bersama {
    use super::*;

    /// Treasury / stream labels are short on purpose: they are shown on
    /// every listing and stored on-chain.
    pub const MAX_NAME_BYTES: usize = 140;
    pub const MAX_LABEL_BYTES: usize = 140;
    /// Keeps the member list small enough to read and vote in one call.
    pub const MAX_MEMBERS: usize = 16;
    /// Bounds the proposal list so one component stays readable.
    pub const MAX_PROPOSALS: usize = 256;

    /// Proposal kinds (u8 codes; plain integers avoid any encoding risk).
    pub const KIND_STREAM: u8 = 1;
    pub const KIND_PAYOUT: u8 = 2;

    /// Proposal lifecycle.
    pub const STATUS_PENDING: u8 = 1;
    pub const STATUS_ACTIVE: u8 = 2;
    pub const STATUS_COMPLETED: u8 = 3;
    pub const STATUS_CANCELLED: u8 = 4;
    pub const STATUS_EXPIRED: u8 = 5;

    pub struct Bersama {
        /// Human-readable treasury name, e.g. "Tim Grant Tari".
        name: String,
        /// Members who can propose, approve and cancel.
        members: Vec<RistrettoPublicKeyBytes>,
        /// Approvals needed to activate a proposal or cancel a stream.
        threshold: u64,
        /// All treasury funds sit here (free + locked).
        vault: Vault,
        proposals: Vec<Proposal>,
        next_proposal_id: u64,
        /// Funds reserved by pending/active proposals.
        locked: Amount,
        /// Cumulative funding ever received.
        total_funded: Amount,
        /// Cumulative payouts ever made (streams + payouts).
        total_paid: Amount,
    }

    pub struct Proposal {
        id: u64,
        kind: u8,
        proposer: RistrettoPublicKeyBytes,
        /// Account the money is paid to.
        recipient: ComponentAddress,
        /// Signer key allowed to withdraw this stream. Only a designation:
        /// the check at withdraw time compares the real transaction signer.
        recipient_signer: RistrettoPublicKeyBytes,
        /// Stream only: pay per epoch.
        rate_per_epoch: Amount,
        /// Stream only: number of epochs the stream runs.
        duration_epochs: u64,
        /// Stream: rate * duration (the locked total). Payout: the payout.
        total_amount: Amount,
        label: String,
        approvals: Vec<RistrettoPublicKeyBytes>,
        cancel_approvals: Vec<RistrettoPublicKeyBytes>,
        status: u8,
        /// Stream only: epoch the stream activated at (0 if never active).
        start_epoch: u64,
        /// Stream only: already withdrawn.
        withdrawn: Amount,
        /// Pending proposals must reach threshold by this epoch or expire.
        expiry_epoch: u64,
    }

    /// Accrued-but-unwithdrawn amount of a stream at epoch `now`.
    /// Zero for non-streams and for streams that are not active.
    fn accrued_amount(p: &Proposal, now: u64) -> Amount {
        if p.kind != KIND_STREAM || p.status != STATUS_ACTIVE {
            return Amount::zero();
        }
        let elapsed = now.saturating_sub(p.start_epoch);
        let epochs = elapsed.min(p.duration_epochs);
        let gross = p.rate_per_epoch.to_u128() * epochs as u128;
        let due = gross.saturating_sub(p.withdrawn.to_u128());
        Amount::new(due)
    }

    /// Funds still reserved by a proposal (released on cancel/expire/end).
    fn remaining_locked(p: &Proposal) -> Amount {
        match p.kind {
            KIND_STREAM => {
                Amount::new(p.total_amount.to_u128().saturating_sub(p.withdrawn.to_u128()))
            }
            _ => p.total_amount,
        }
    }

    impl Bersama {
        fn is_member(&self, who: &RistrettoPublicKeyBytes) -> bool {
            self.members.contains(who)
        }

        fn free_balance(&self) -> Amount {
            let balance = self.vault.balance().to_u128();
            let locked = self.locked.to_u128();
            Amount::new(balance.saturating_sub(locked))
        }

        fn proposal_index(&self, id: u64) -> usize {
            let idx = self.proposals.iter().position(|p| p.id == id);
            assert!(idx.is_some(), "proposal not found");
            idx.unwrap()
        }

        /// Shared activation step: once approvals reach threshold, a stream
        /// starts accruing and a payout becomes executable.
        fn activate_if_ready(&mut self, idx: usize) {
            let reached = {
                let p = &self.proposals[idx];
                p.status == STATUS_PENDING && p.approvals.len() as u64 >= self.threshold
            };
            if !reached {
                return;
            }
            let now = Consensus::current_epoch();
            let p = &mut self.proposals[idx];
            p.status = STATUS_ACTIVE;
            if p.kind == KIND_STREAM {
                p.start_epoch = now;
                let (id, label) = (p.id, p.label.clone());
                emit_event(
                    "StreamActivated",
                    metadata!["id" => id, "label" => label, "start_epoch" => now],
                );
            } else {
                let (id, label) = (p.id, p.label.clone());
                emit_event(
                    "PayoutApproved",
                    metadata!["id" => id, "label" => label],
                );
            }
        }

        /// Creates a treasury. `members` are the signer public keys that may
        /// propose, approve and cancel; `threshold` is how many of them must
        /// agree. `funding` is the initial TARI deposit. Anyone can create a
        /// treasury — the component is ownerless, so creating it grants no
        /// special power: the creator is only powerful if listed as a member.
        pub fn create(
            name: String,
            members: Vec<RistrettoPublicKeyBytes>,
            threshold: u64,
            funding: Bucket,
        ) -> Component<Self> {
            assert!(!name.is_empty() && name.len() <= MAX_NAME_BYTES, "name must be 1 to 140 bytes");
            assert!(
                members.len() >= 2 && members.len() <= MAX_MEMBERS,
                "members must be 2 to 16"
            );
            assert!(
                threshold >= 1 && threshold <= members.len() as u64,
                "threshold must be 1 to member count"
            );
            for (i, m) in members.iter().enumerate() {
                for other in members.iter().skip(i + 1) {
                    assert!(m != other, "duplicate member");
                }
            }
            assert!(funding.resource_address() == TARI_TOKEN, "funding must be in TARI");
            let amount = funding.amount();
            assert!(amount > Amount::zero(), "funding must be more than zero");

            let vault = Vault::new_empty(TARI_TOKEN);
            vault.deposit(funding);

            // Every method is open at the rule level; membership is enforced
            // in code against the transaction signer.
            let access_rules = ComponentAccessRules::new()
                .method("fund", rule![allow_all])
                .method("propose_stream", rule![allow_all])
                .method("propose_payout", rule![allow_all])
                .method("approve", rule![allow_all])
                .method("withdraw", rule![allow_all])
                .method("cancel", rule![allow_all])
                .method("execute", rule![allow_all])
                .method("expire", rule![allow_all])
                .method("info", rule![allow_all])
                .method("proposal_info", rule![allow_all])
                .method("accrued", rule![allow_all]);

            Component::new(Self {
                name,
                members,
                threshold,
                vault,
                proposals: Vec::new(),
                next_proposal_id: 1,
                locked: Amount::zero(),
                total_funded: amount,
                total_paid: Amount::zero(),
            })
            .with_access_rules(access_rules)
            .with_owner_rule(OwnerRule::None)
            .create()
        }

        /// Tops up the treasury. Open to anyone; there is no privileged
        /// funder.
        pub fn fund(&mut self, payment: Bucket) {
            assert!(payment.resource_address() == TARI_TOKEN, "funding must be in TARI");
            let amount = payment.amount();
            assert!(amount > Amount::zero(), "funding must be more than zero");
            self.vault.deposit(payment);
            self.total_funded = self.total_funded.saturating_add(amount);
            emit_event(
                "Funded",
                metadata!["amount" => amount, "balance" => self.vault.balance()],
            );
        }

        /// Proposes a pay stream: `rate_per_epoch` to `recipient` for
        /// `duration_epochs` epochs. The proposer auto-approves (their
        /// signature is on the proposal). The full `rate * duration` is
        /// locked immediately so an approved stream can never bounce.
        /// Returns the proposal id. A 1-of-N treasury activates at once.
        pub fn propose_stream(
            &mut self,
            recipient: ComponentAddress,
            recipient_signer: RistrettoPublicKeyBytes,
            rate_per_epoch: Amount,
            duration_epochs: u64,
            label: String,
            expiry_epochs: u64,
        ) -> u64 {
            let signer = CallerContext::transaction_signer_public_key();
            assert!(self.is_member(&signer), "only members can propose");
            assert!(rate_per_epoch > Amount::zero(), "rate must be more than zero");
            assert!(duration_epochs >= 1, "duration must be at least 1 epoch");
            assert!(!label.is_empty() && label.len() <= MAX_LABEL_BYTES, "label must be 1 to 140 bytes");
            assert!(expiry_epochs >= 1, "expiry must be at least 1 epoch");
            assert!(self.proposals.len() < MAX_PROPOSALS, "too many proposals");

            let total = Amount::new(rate_per_epoch.to_u128() * duration_epochs as u128);
            assert!(total > Amount::zero(), "stream total must be more than zero");
            assert!(total <= self.free_balance(), "treasury cannot cover this stream");

            let now = Consensus::current_epoch();
            let id = self.next_proposal_id;
            self.next_proposal_id += 1;
            self.locked = self.locked.saturating_add(total);
            self.proposals.push(Proposal {
                id,
                kind: KIND_STREAM,
                proposer: signer,
                recipient,
                recipient_signer,
                rate_per_epoch,
                duration_epochs,
                total_amount: total,
                label: label.clone(),
                approvals: vec![signer],
                cancel_approvals: Vec::new(),
                status: STATUS_PENDING,
                start_epoch: 0,
                withdrawn: Amount::zero(),
                expiry_epoch: now + expiry_epochs,
            });
            emit_event(
                "StreamProposed",
                metadata!["id" => id, "label" => label, "total" => total],
            );
            let idx = self.proposals.len() - 1;
            self.activate_if_ready(idx);
            id
        }

        /// Proposes a one-time payout of `amount` to `recipient`. Same
        /// rules as `propose_stream`: proposer auto-approves, funds locked
        /// immediately, activation on threshold.
        pub fn propose_payout(
            &mut self,
            recipient: ComponentAddress,
            amount: Amount,
            label: String,
            expiry_epochs: u64,
        ) -> u64 {
            let signer = CallerContext::transaction_signer_public_key();
            assert!(self.is_member(&signer), "only members can propose");
            assert!(amount > Amount::zero(), "amount must be more than zero");
            assert!(!label.is_empty() && label.len() <= MAX_LABEL_BYTES, "label must be 1 to 140 bytes");
            assert!(expiry_epochs >= 1, "expiry must be at least 1 epoch");
            assert!(self.proposals.len() < MAX_PROPOSALS, "too many proposals");
            assert!(amount <= self.free_balance(), "treasury cannot cover this payout");

            let now = Consensus::current_epoch();
            let id = self.next_proposal_id;
            self.next_proposal_id += 1;
            self.locked = self.locked.saturating_add(amount);
            self.proposals.push(Proposal {
                id,
                kind: KIND_PAYOUT,
                proposer: signer,
                recipient,
                // Payouts are executed, not withdrawn, so the recipient
                // signer is unused — store the proposer as a placeholder.
                recipient_signer: signer,
                rate_per_epoch: Amount::zero(),
                duration_epochs: 0,
                total_amount: amount,
                label: label.clone(),
                approvals: vec![signer],
                cancel_approvals: Vec::new(),
                status: STATUS_PENDING,
                start_epoch: 0,
                withdrawn: Amount::zero(),
                expiry_epoch: now + expiry_epochs,
            });
            emit_event(
                "PayoutProposed",
                metadata!["id" => id, "label" => label, "amount" => amount],
            );
            let idx = self.proposals.len() - 1;
            self.activate_if_ready(idx);
            id
        }

        /// Approves a pending proposal. A member's approval counts once;
        /// reaching `threshold` activates the proposal.
        pub fn approve(&mut self, proposal_id: u64) {
            let signer = CallerContext::transaction_signer_public_key();
            assert!(self.is_member(&signer), "only members can approve");
            let idx = self.proposal_index(proposal_id);
            {
                let p = &mut self.proposals[idx];
                assert!(p.status == STATUS_PENDING, "proposal is not pending");
                assert!(
                    Consensus::current_epoch() <= p.expiry_epoch,
                    "proposal has expired"
                );
                assert!(!p.approvals.contains(&signer), "already approved");
                p.approvals.push(signer);
            }
            let (id, approvals) = {
                let p = &self.proposals[idx];
                (p.id, p.approvals.len() as u64)
            };
            emit_event("Approved", metadata!["id" => id, "approvals" => approvals]);
            self.activate_if_ready(idx);
        }

        /// Withdraws whatever has accrued on an active stream. Only the
        /// stream's recipient signer can call it; funds go to the fixed
        /// recipient account. Withdrawing the final accrual completes the
        /// stream. Returns the amount withdrawn.
        pub fn withdraw(&mut self, proposal_id: u64) -> Amount {
            let signer = CallerContext::transaction_signer_public_key();
            let idx = self.proposal_index(proposal_id);
            let (kind, status, recipient_signer, recipient) = {
                let p = &self.proposals[idx];
                (p.kind, p.status, p.recipient_signer, p.recipient)
            };
            assert!(kind == KIND_STREAM, "only streams can be withdrawn");
            assert!(status == STATUS_ACTIVE, "stream is not active");
            assert!(signer == recipient_signer, "only the stream recipient can withdraw");

            let now = Consensus::current_epoch();
            let due = {
                let p = &self.proposals[idx];
                accrued_amount(p, now)
            };
            assert!(due > Amount::zero(), "nothing accrued yet");

            let bucket = self.vault.withdraw(due);
            ComponentManager::get(recipient).invoke("deposit", args![bucket]);
            let completed = {
                let p = &mut self.proposals[idx];
                p.withdrawn = p.withdrawn.saturating_add(due);
                now >= p.start_epoch + p.duration_epochs
            };
            self.locked =
                Amount::new(self.locked.to_u128().saturating_sub(due.to_u128()));
            self.total_paid = self.total_paid.saturating_add(due);
            if completed {
                self.proposals[idx].status = STATUS_COMPLETED;
                emit_event("StreamCompleted", metadata!["id" => proposal_id]);
            }
            emit_event(
                "Withdrawn",
                metadata!["id" => proposal_id, "amount" => due],
            );
            due
        }

        /// Executes an approved payout. Anyone can call it — the recipient
        /// is fixed in the proposal, so there is nothing to steal. Returns
        /// the amount paid.
        pub fn execute(&mut self, proposal_id: u64) -> Amount {
            let idx = self.proposal_index(proposal_id);
            let (kind, status, recipient, total) = {
                let p = &self.proposals[idx];
                (p.kind, p.status, p.recipient, p.total_amount)
            };
            assert!(kind == KIND_PAYOUT, "only payouts can be executed");
            assert!(status == STATUS_ACTIVE, "payout is not approved yet");

            let bucket = self.vault.withdraw(total);
            ComponentManager::get(recipient).invoke("deposit", args![bucket]);
            self.proposals[idx].status = STATUS_COMPLETED;
            self.locked =
                Amount::new(self.locked.to_u128().saturating_sub(total.to_u128()));
            self.total_paid = self.total_paid.saturating_add(total);
            emit_event(
                "PayoutExecuted",
                metadata!["id" => proposal_id, "amount" => total],
            );
            total
        }

        /// Cancels a proposal and releases its locked funds. The proposer
        /// can cancel their own pending proposal alone; otherwise `threshold`
        /// distinct members must cancel (same bar as approval). Cancelling
        /// an active stream releases only what has not been withdrawn yet —
        /// money already paid stays paid.
        pub fn cancel(&mut self, proposal_id: u64) {
            let signer = CallerContext::transaction_signer_public_key();
            assert!(self.is_member(&signer), "only members can cancel");
            let idx = self.proposal_index(proposal_id);
            let effective = {
                let p = &mut self.proposals[idx];
                assert!(
                    p.status == STATUS_PENDING || p.status == STATUS_ACTIVE,
                    "proposal is closed"
                );
                if p.status == STATUS_PENDING && p.proposer == signer {
                    true
                } else {
                    assert!(!p.cancel_approvals.contains(&signer), "already voted to cancel");
                    p.cancel_approvals.push(signer);
                    p.cancel_approvals.len() as u64 >= self.threshold
                }
            };
            if effective {
                let release = {
                    let p = &self.proposals[idx];
                    remaining_locked(p)
                };
                self.locked =
                    Amount::new(self.locked.to_u128().saturating_sub(release.to_u128()));
                self.proposals[idx].status = STATUS_CANCELLED;
                emit_event("Cancelled", metadata!["id" => proposal_id]);
            } else {
                let votes = self.proposals[idx].cancel_approvals.len() as u64;
                emit_event(
                    "CancelVoted",
                    metadata!["id" => proposal_id, "votes" => votes],
                );
            }
        }

        /// Expires a pending proposal past its expiry epoch and releases its
        /// locked funds. Anyone can call it; it only ever frees money back
        /// to the treasury.
        pub fn expire(&mut self, proposal_id: u64) {
            let idx = self.proposal_index(proposal_id);
            let now = Consensus::current_epoch();
            {
                let p = &self.proposals[idx];
                assert!(p.status == STATUS_PENDING, "proposal is not pending");
                assert!(now > p.expiry_epoch, "proposal has not expired yet");
            }
            let release = remaining_locked(&self.proposals[idx]);
            self.locked =
                Amount::new(self.locked.to_u128().saturating_sub(release.to_u128()));
            self.proposals[idx].status = STATUS_EXPIRED;
            emit_event("Expired", metadata!["id" => proposal_id]);
        }

        /// (name, vault balance, free balance, locked, members, threshold,
        /// proposals, total funded, total paid)
        pub fn info(&self) -> (String, Amount, Amount, Amount, u64, u64, u64, Amount, Amount) {
            (
                self.name.clone(),
                self.vault.balance(),
                self.free_balance(),
                self.locked,
                self.members.len() as u64,
                self.threshold,
                self.proposals.len() as u64,
                self.total_funded,
                self.total_paid,
            )
        }

        /// (id, kind, status, recipient, rate per epoch, total amount,
        /// duration epochs, start epoch, expiry epoch, withdrawn,
        /// approvals)
        pub fn proposal_info(
            &self,
            proposal_id: u64,
        ) -> (u64, u8, u8, ComponentAddress, Amount, Amount, u64, u64, u64, Amount, u64) {
            let idx = self.proposal_index(proposal_id);
            let p = &self.proposals[idx];
            (
                p.id,
                p.kind,
                p.status,
                p.recipient,
                p.rate_per_epoch,
                p.total_amount,
                p.duration_epochs,
                p.start_epoch,
                p.expiry_epoch,
                p.withdrawn,
                p.approvals.len() as u64,
            )
        }

        /// Accrued-but-unwithdrawn amount of a stream right now.
        pub fn accrued(&self, proposal_id: u64) -> Amount {
            let idx = self.proposal_index(proposal_id);
            accrued_amount(&self.proposals[idx], Consensus::current_epoch())
        }
    }
}
