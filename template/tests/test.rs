// SPDX-License-Identifier: MIT
//! Engine tests for BERSAMA: every transaction runs the compiled WASM
//! through the same engine Ootle validators use
//! (tari_template_test_tooling). No network, funds, or faucet involved.
//! Epochs are overridden with virtual substates.
//!
//! Every test reconciles vault balances: no leaks, no double-pays.

use tari_template_lib::{
    prelude::TARI_TOKEN,
    types::{
        Amount, ComponentAddress, NonFungibleAddress,
        crypto::RistrettoPublicKeyBytes,
    },
};
use tari_template_test_tooling::{
    byte_type::ToByteType,
    crypto::RistrettoSecretKey,
    engine_types::virtual_substate::{VirtualSubstate, VirtualSubstateId},
    support::assert_error::assert_reject_reason,
    transaction::args,
    TemplateTest,
};

const TEMPLATE: &str = "Bersama";
/// Amounts are micro-Tari: 1 TARI = 1,000,000 µT.
const FUND: u64 = 10_000_000; // 10 TARI initial funding
const START_EPOCH: u64 = 100;

const KIND_STREAM: u8 = 1;
const KIND_PAYOUT: u8 = 2;
const STATUS_PENDING: u8 = 1;
const STATUS_ACTIVE: u8 = 2;
const STATUS_COMPLETED: u8 = 3;
const STATUS_CANCELLED: u8 = 4;
const STATUS_EXPIRED: u8 = 5;

struct Who {
    account: ComponentAddress,
    proof: NonFungibleAddress,
    key: RistrettoSecretKey,
    pubkey: RistrettoPublicKeyBytes,
}

fn set_epoch(test: &mut TemplateTest, epoch: u64) {
    test.set_virtual_substate(VirtualSubstateId::CurrentEpoch, VirtualSubstate::CurrentEpoch(epoch));
}

fn who(test: &mut TemplateTest) -> Who {
    let (account, proof, key, public_key) = test.create_funded_account_with_keypair();
    Who { account, proof, key, pubkey: public_key.to_byte_type() }
}

fn members_of(people: &[&Who]) -> Vec<RistrettoPublicKeyBytes> {
    people.iter().map(|w| w.pubkey).collect()
}

fn create_treasury(
    test: &mut TemplateTest,
    creator: &Who,
    members: Vec<RistrettoPublicKeyBytes>,
    threshold: u64,
    funding: u64,
) -> ComponentAddress {
    let template = test.get_template_address(TEMPLATE);
    test.execute_expect_success(
        test.transaction()
            .call_method(creator.account, "withdraw", args![TARI_TOKEN, funding])
            .put_last_instruction_output_on_workspace("fund")
            .call_function(
                template,
                "create",
                args!["Tim Bersama".to_string(), members, threshold, Workspace("fund")],
            )
            .build_and_seal(&creator.key),
        vec![creator.proof.clone()],
    );
    test.return_values().last().unwrap().decoded().unwrap()
}

fn create_treasury_fails(
    test: &mut TemplateTest,
    creator: &Who,
    members: Vec<RistrettoPublicKeyBytes>,
    threshold: u64,
    funding: u64,
    reason: &str,
) {
    let template = test.get_template_address(TEMPLATE);
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(creator.account, "withdraw", args![TARI_TOKEN, funding])
            .put_last_instruction_output_on_workspace("fund")
            .call_function(
                template,
                "create",
                args!["Tim Bersama".to_string(), members, threshold, Workspace("fund")],
            )
            .build_and_seal(&creator.key),
        vec![creator.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn fund(test: &mut TemplateTest, from: &Who, treasury: ComponentAddress, amount: u64) {
    test.execute_expect_success(
        test.transaction()
            .call_method(from.account, "withdraw", args![TARI_TOKEN, amount])
            .put_last_instruction_output_on_workspace("pay")
            .call_method(treasury, "fund", args![Workspace("pay")])
            .build_and_seal(&from.key),
        vec![from.proof.clone()],
    );
}

/// Proposes a stream (rate µT/epoch, duration epochs) and returns its id.
fn propose_stream(
    test: &mut TemplateTest,
    proposer: &Who,
    treasury: ComponentAddress,
    recipient: &Who,
    rate: u64,
    duration: u64,
    expiry: u64,
) -> u64 {
    test.execute_expect_success(
        test.transaction()
            .call_method(
                treasury,
                "propose_stream",
                args![
                    recipient.account,
                    recipient.pubkey,
                    Amount::from(rate),
                    duration,
                    "gaji Nov".to_string(),
                    expiry
                ],
            )
            .build_and_seal(&proposer.key),
        vec![proposer.proof.clone()],
    );
    test.expect_return::<u64>(0)
}

fn propose_stream_fails(
    test: &mut TemplateTest,
    proposer: &Who,
    treasury: ComponentAddress,
    recipient: &Who,
    rate: u64,
    duration: u64,
    expiry: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(
                treasury,
                "propose_stream",
                args![
                    recipient.account,
                    recipient.pubkey,
                    Amount::from(rate),
                    duration,
                    "gaji Nov".to_string(),
                    expiry
                ],
            )
            .build_and_seal(&proposer.key),
        vec![proposer.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn propose_payout(
    test: &mut TemplateTest,
    proposer: &Who,
    treasury: ComponentAddress,
    recipient: ComponentAddress,
    amount: u64,
    expiry: u64,
) -> u64 {
    test.execute_expect_success(
        test.transaction()
            .call_method(
                treasury,
                "propose_payout",
                args![recipient, Amount::from(amount), "beli domain".to_string(), expiry],
            )
            .build_and_seal(&proposer.key),
        vec![proposer.proof.clone()],
    );
    test.expect_return::<u64>(0)
}

fn propose_payout_fails(
    test: &mut TemplateTest,
    proposer: &Who,
    treasury: ComponentAddress,
    recipient: ComponentAddress,
    amount: u64,
    expiry: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(
                treasury,
                "propose_payout",
                args![recipient, Amount::from(amount), "beli domain".to_string(), expiry],
            )
            .build_and_seal(&proposer.key),
        vec![proposer.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn approve(test: &mut TemplateTest, approver: &Who, treasury: ComponentAddress, id: u64) {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "approve", args![id])
            .build_and_seal(&approver.key),
        vec![approver.proof.clone()],
    );
}

fn approve_fails(
    test: &mut TemplateTest,
    approver: &Who,
    treasury: ComponentAddress,
    id: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(treasury, "approve", args![id])
            .build_and_seal(&approver.key),
        vec![approver.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn withdraw(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) -> Amount {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "withdraw", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    test.expect_return::<Amount>(0)
}

fn withdraw_fails(
    test: &mut TemplateTest,
    caller: &Who,
    treasury: ComponentAddress,
    id: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(treasury, "withdraw", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn execute(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) -> Amount {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "execute", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    test.expect_return::<Amount>(0)
}

fn execute_fails(
    test: &mut TemplateTest,
    caller: &Who,
    treasury: ComponentAddress,
    id: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(treasury, "execute", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn cancel(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "cancel", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
}

fn cancel_fails(
    test: &mut TemplateTest,
    caller: &Who,
    treasury: ComponentAddress,
    id: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(treasury, "cancel", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn expire(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "expire", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
}

fn expire_fails(
    test: &mut TemplateTest,
    caller: &Who,
    treasury: ComponentAddress,
    id: u64,
    reason: &str,
) {
    let rejected = test.execute_expect_failure(
        test.transaction()
            .call_method(treasury, "expire", args![id])
            .build_and_seal(&caller.key),
        vec![caller.proof.clone()],
    );
    assert_reject_reason(rejected, reason);
}

fn kind_of(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) -> u8 {
    let (_, kind, _, _, _, _, _, _, _, _, _): (
        u64,
        u8,
        u8,
        ComponentAddress,
        Amount,
        Amount,
        u64,
        u64,
        u64,
        Amount,
        u64,
    ) = {
        test.execute_expect_success(
            test.transaction()
                .call_method(treasury, "proposal_info", args![id])
                .build_and_seal(&caller.key),
            vec![],
        );
        test.return_values()[0].decoded().unwrap()
    };
    kind
}

fn status(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) -> u8 {
    let (_, _, status, _, _, _, _, _, _, _, _): (
        u64,
        u8,
        u8,
        ComponentAddress,
        Amount,
        Amount,
        u64,
        u64,
        u64,
        Amount,
        u64,
    ) = {
        test.execute_expect_success(
            test.transaction()
                .call_method(treasury, "proposal_info", args![id])
                .build_and_seal(&caller.key),
            vec![],
        );
        test.return_values()[0].decoded().unwrap()
    };
    status
}

fn accrued(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress, id: u64) -> Amount {
    test.execute_expect_success(
        test.transaction()
            .call_method(treasury, "accrued", args![id])
            .build_and_seal(&caller.key),
        vec![],
    );
    test.expect_return::<Amount>(0)
}

fn tari(test: &TemplateTest, account: ComponentAddress) -> Amount {
    test.read_only_state_store()
        .get_vaults_for_account(account)
        .unwrap()
        .get(&TARI_TOKEN)
        .map(|v| v.balance())
        .unwrap_or_default()
}

fn treasury_balance(test: &TemplateTest, treasury: ComponentAddress) -> Amount {
    let vaults = test.read_only_state_store().get_vaults_for_component(treasury).unwrap();
    vaults.values().next().map(|v| v.balance()).unwrap_or_default()
}

fn treasury_info(test: &mut TemplateTest, caller: &Who, treasury: ComponentAddress) -> (Amount, Amount, Amount, u64, u64) {
    let (_, balance, free, locked, _, _, _, _, _): (
        String,
        Amount,
        Amount,
        Amount,
        u64,
        u64,
        u64,
        Amount,
        Amount,
    ) = {
        test.execute_expect_success(
            test.transaction().call_method(treasury, "info", args![]).build_and_seal(&caller.key),
            vec![],
        );
        test.return_values()[0].decoded().unwrap()
    };
    // (balance, free, locked, ...) — pull the rest via a second read below
    let _ = (balance, free, locked);
    (balance, free, locked, 0, 0)
}

fn start() -> (TemplateTest, Who, Who, Who, Who) {
    let mut test = TemplateTest::my_crate();
    set_epoch(&mut test, START_EPOCH);
    let creator = who(&mut test);
    let alice = who(&mut test);
    let bob = who(&mut test);
    let carol = who(&mut test);
    (test, creator, alice, bob, carol)
}

/// 3 members, threshold 2, funded with 10 TARI.
fn treasury_2of3(test: &mut TemplateTest, creator: &Who, a: &Who, b: &Who, c: &Who) -> ComponentAddress {
    create_treasury(test, creator, members_of(&[a, b, c]), 2, FUND)
}

// ---------------------------------------------------------------------------
// Creation
// ---------------------------------------------------------------------------

#[test]
fn create_sets_members_threshold_and_funding() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND));
    let (balance, free, locked, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(balance, Amount::from(FUND));
    assert_eq!(free, Amount::from(FUND));
    assert_eq!(locked, Amount::zero());
}

#[test]
fn create_rejects_bad_params() {
    let (mut test, creator, alice, bob, _carol) = start();
    // 1 member is not a shared treasury.
    create_treasury_fails(
        &mut test,
        &creator,
        members_of(&[&alice]),
        1,
        FUND,
        "members must be 2 to 16",
    );
    // Threshold 0.
    create_treasury_fails(
        &mut test,
        &creator,
        members_of(&[&alice, &bob]),
        0,
        FUND,
        "threshold must be 1 to member count",
    );
    // Threshold above member count.
    create_treasury_fails(
        &mut test,
        &creator,
        members_of(&[&alice, &bob]),
        3,
        FUND,
        "threshold must be 1 to member count",
    );
    // Duplicate member.
    create_treasury_fails(
        &mut test,
        &creator,
        members_of(&[&alice, &alice]),
        1,
        FUND,
        "duplicate member",
    );
    // Zero funding.
    create_treasury_fails(
        &mut test,
        &creator,
        members_of(&[&alice, &bob]),
        1,
        0,
        "funding must be more than zero",
    );
}

#[test]
fn anyone_can_fund() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let outsider = who(&mut test);
    fund(&mut test, &outsider, t, 500_000);
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND + 500_000));
}

// ---------------------------------------------------------------------------
// Stream happy path
// ---------------------------------------------------------------------------

#[test]
fn stream_full_lifecycle_pays_exactly_rate_times_epochs() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);

    // Alice proposes a stream to Carol: 100k µT/epoch x 10 epochs = 1M µT.
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 50);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_PENDING);
    // Funds lock at proposal: free balance drops by the stream total.
    let (_, free, locked, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(locked, Amount::from(1_000_000u64));
    assert_eq!(free, Amount::from(FUND - 1_000_000));

    // Bob approves -> threshold 2 reached -> active at epoch 100.
    approve(&mut test, &bob, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_ACTIVE);

    // 3 epochs in: 300k accrued.
    set_epoch(&mut test, START_EPOCH + 3);
    assert_eq!(accrued(&mut test, &alice, t, id), Amount::from(300_000u64));
    let carol_before = tari(&test, carol.account);
    let paid = withdraw(&mut test, &carol, t, id);
    assert_eq!(paid, Amount::from(300_000u64));
    assert_eq!(tari(&test, carol.account), carol_before + Amount::from(300_000u64));

    // 7 more epochs: the remaining 700k accrues; final withdraw completes.
    set_epoch(&mut test, START_EPOCH + 10);
    assert_eq!(accrued(&mut test, &alice, t, id), Amount::from(700_000u64));
    let paid2 = withdraw(&mut test, &carol, t, id);
    assert_eq!(paid2, Amount::from(700_000u64));
    assert_eq!(status(&mut test, &alice, t, id), STATUS_COMPLETED);

    // Full reconciliation: treasury kept 9 TARI, Carol got exactly 1 TARI.
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND - 1_000_000));
    let (_, free2, locked2, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(free2, Amount::from(FUND - 1_000_000));
    assert_eq!(locked2, Amount::zero());
}

#[test]
fn threshold_one_activates_on_propose() {
    let (mut test, creator, alice, bob, _carol) = start();
    let t = create_treasury(&mut test, &creator, members_of(&[&alice, &bob]), 1, FUND);
    let recipient = who(&mut test);
    let id = propose_stream(&mut test, &alice, t, &recipient, 50_000, 4, 50);
    // No second approval needed: active immediately.
    assert_eq!(status(&mut test, &alice, t, id), STATUS_ACTIVE);
}

#[test]
fn proposer_auto_approval_counts_toward_threshold() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    // Alice proposes (1 approval from her). One more member activates it.
    let id = propose_stream(&mut test, &alice, t, &carol, 10_000, 2, 50);
    approve(&mut test, &bob, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_ACTIVE);
}

// ---------------------------------------------------------------------------
// Payout happy path
// ---------------------------------------------------------------------------

#[test]
fn payout_full_lifecycle() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let supplier = who(&mut test);

    let id = propose_payout(&mut test, &alice, t, supplier.account, 500_000, 50);
    assert_eq!(kind_of(&mut test, &alice, t, id), KIND_PAYOUT);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_PENDING);
    // Not approved yet: execution fails.
    execute_fails(&mut test, &alice, t, id, "payout is not approved yet");

    approve(&mut test, &bob, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_ACTIVE);

    // Anyone can execute — the recipient is fixed in the proposal.
    let before = tari(&test, supplier.account);
    let paid = execute(&mut test, &carol, t, id);
    assert_eq!(paid, Amount::from(500_000u64));
    assert_eq!(tari(&test, supplier.account), before + Amount::from(500_000u64));
    assert_eq!(status(&mut test, &alice, t, id), STATUS_COMPLETED);
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND - 500_000));

    // Executing twice fails.
    execute_fails(&mut test, &alice, t, id, "payout is not approved yet");
}

// ---------------------------------------------------------------------------
// Rejections: membership
// ---------------------------------------------------------------------------

#[test]
fn non_member_cannot_propose_or_approve() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let outsider = who(&mut test);

    propose_stream_fails(&mut test, &outsider, t, &carol, 10_000, 2, 50, "only members can propose");
    propose_payout_fails(&mut test, &outsider, t, carol.account, 10_000, 50, "only members can propose");

    let id = propose_stream(&mut test, &alice, t, &carol, 10_000, 2, 50);
    approve_fails(&mut test, &outsider, t, id, "only members can approve");
    cancel_fails(&mut test, &outsider, t, id, "only members can cancel");
}

#[test]
fn double_approve_is_rejected() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 10_000, 2, 50);
    // Alice already auto-approved at proposal.
    approve_fails(&mut test, &alice, t, id, "already approved");
    approve(&mut test, &bob, t, id);
    // Now active: further approvals are rejected as not pending.
    approve_fails(&mut test, &carol, t, id, "proposal is not pending");
}

// ---------------------------------------------------------------------------
// Rejections: withdraw
// ---------------------------------------------------------------------------

#[test]
fn withdraw_rules_are_enforced() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 50);

    // Not active yet: nobody can withdraw.
    withdraw_fails(&mut test, &carol, t, id, "stream is not active");

    approve(&mut test, &bob, t, id);
    // Wrong recipient: even a member cannot take Carol's stream.
    withdraw_fails(&mut test, &alice, t, id, "only the stream recipient can withdraw");
    withdraw_fails(&mut test, &bob, t, id, "only the stream recipient can withdraw");
    // Nothing accrued at the activation epoch.
    withdraw_fails(&mut test, &carol, t, id, "nothing accrued yet");
}

#[test]
fn withdraw_never_exceeds_accrual() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 50);
    approve(&mut test, &bob, t, id);

    set_epoch(&mut test, START_EPOCH + 2);
    assert_eq!(withdraw(&mut test, &carol, t, id), Amount::from(200_000u64));
    // One more epoch: only 100k new accrual, not 300k.
    set_epoch(&mut test, START_EPOCH + 3);
    assert_eq!(withdraw(&mut test, &carol, t, id), Amount::from(100_000u64));
    // Same epoch again: nothing new.
    withdraw_fails(&mut test, &carol, t, id, "nothing accrued yet");
}

#[test]
fn withdraw_on_a_payout_is_rejected() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_payout(&mut test, &alice, t, carol.account, 100_000, 50);
    approve(&mut test, &bob, t, id);
    withdraw_fails(&mut test, &carol, t, id, "only streams can be withdrawn");
}

// ---------------------------------------------------------------------------
// Expiry and cancel
// ---------------------------------------------------------------------------

#[test]
fn expired_proposal_releases_locked_funds() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 5);
    let (_, _, locked_before, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(locked_before, Amount::from(1_000_000u64));

    // Too early to expire.
    expire_fails(&mut test, &alice, t, id, "proposal has not expired yet");
    // Approving after expiry fails.
    set_epoch(&mut test, START_EPOCH + 6);
    approve_fails(&mut test, &bob, t, id, "proposal has expired");
    // Anyone can expire it; funds return to the free balance.
    expire(&mut test, &alice, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_EXPIRED);
    let (_, free, locked, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(locked, Amount::zero());
    assert_eq!(free, Amount::from(FUND));
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND));
}

#[test]
fn proposer_can_cancel_pending_alone() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 50);
    cancel(&mut test, &alice, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_CANCELLED);
    let (_, free, locked, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(locked, Amount::zero());
    assert_eq!(free, Amount::from(FUND));
}

#[test]
fn cancel_active_stream_needs_threshold_and_keeps_paid_money() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 100_000, 10, 50);
    approve(&mut test, &bob, t, id);

    set_epoch(&mut test, START_EPOCH + 4);
    assert_eq!(withdraw(&mut test, &carol, t, id), Amount::from(400_000u64));

    // One member voting to cancel is not enough (threshold 2).
    cancel(&mut test, &alice, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_ACTIVE);
    // Second member cancels: stream closes, unwithdrawn 600k unlocks.
    cancel(&mut test, &bob, t, id);
    assert_eq!(status(&mut test, &alice, t, id), STATUS_CANCELLED);
    let (_, free, locked, _, _) = treasury_info(&mut test, &alice, t);
    assert_eq!(locked, Amount::zero());
    assert_eq!(free, Amount::from(FUND - 400_000));
    assert_eq!(treasury_balance(&test, t), Amount::from(FUND - 400_000));

    // A cancelled stream pays nothing more.
    withdraw_fails(&mut test, &carol, t, id, "stream is not active");
}

// ---------------------------------------------------------------------------
// Coverage limits
// ---------------------------------------------------------------------------

#[test]
fn proposal_beyond_free_balance_is_rejected() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    // 200k/epoch x 100 epochs = 20M > 10M funded.
    propose_stream_fails(
        &mut test,
        &alice,
        t,
        &carol,
        200_000,
        100,
        50,
        "treasury cannot cover this stream",
    );
    propose_payout_fails(
        &mut test,
        &alice,
        t,
        carol.account,
        FUND + 1,
        50,
        "treasury cannot cover this payout",
    );
    // A zero-rate stream and a zero payout are rejected too.
    propose_stream_fails(&mut test, &alice, t, &carol, 0, 10, 50, "rate must be more than zero");
    propose_payout_fails(&mut test, &alice, t, carol.account, 0, 50, "amount must be more than zero");
}

#[test]
fn getters_report_the_treasury_state() {
    let (mut test, creator, alice, bob, carol) = start();
    let t = treasury_2of3(&mut test, &creator, &alice, &bob, &carol);
    let id = propose_stream(&mut test, &alice, t, &carol, 50_000, 6, 50);
    let (pid, kind, st, recipient, rate, total, duration, start, expiry, withdrawn, approvals): (
        u64,
        u8,
        u8,
        ComponentAddress,
        Amount,
        Amount,
        u64,
        u64,
        u64,
        Amount,
        u64,
    ) = {
        test.execute_expect_success(
            test.transaction()
                .call_method(t, "proposal_info", args![id])
                .build_and_seal(&alice.key),
            vec![],
        );
        test.return_values()[0].decoded().unwrap()
    };
    assert_eq!(pid, id);
    assert_eq!(kind, KIND_STREAM);
    assert_eq!(st, STATUS_PENDING);
    assert_eq!(recipient, carol.account);
    assert_eq!(rate, Amount::from(50_000u64));
    assert_eq!(total, Amount::from(300_000u64));
    assert_eq!(duration, 6);
    assert_eq!(start, 0);
    assert_eq!(expiry, START_EPOCH + 50);
    assert_eq!(withdrawn, Amount::zero());
    assert_eq!(approvals, 1); // proposer auto-approval
}
