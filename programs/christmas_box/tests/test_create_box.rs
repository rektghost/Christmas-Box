use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{clock::Clock, instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const AMOUNT: u64 = 5_000_000;
const BOX_ID: u64 = 1;

// ---------- helpers ----------

fn setup() -> (LiteSVM, Keypair, Keypair) {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!("../../../target/deploy/christmas_box.so");
    svm.add_program(christmas_box::id(), bytes).unwrap();

    let (sender, recipient) = (Keypair::new(), Keypair::new());
    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();
    svm.airdrop(&recipient.pubkey(), 1_000_000_000).unwrap();
    (svm, sender, recipient)
}

/// A funded sender and recipient, with one box that unlocks in 60 seconds.
fn setup_with_box() -> (LiteSVM, Keypair, Keypair, Pubkey, i64) {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (box_pda, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    result.unwrap();
    (svm, sender, recipient, box_pda, unlock_time)
}

fn send(svm: &mut LiteSVM, ix: Instruction, signer: &Keypair) -> TransactionResult {
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &svm.latest_blockhash());
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    svm.send_transaction(tx)
}

fn now(svm: &LiteSVM) -> i64 {
    svm.get_sysvar::<Clock>().unix_timestamp
}

fn warp_to(svm: &mut LiteSVM, timestamp: i64) {
    let mut clock = svm.get_sysvar::<Clock>();
    clock.unix_timestamp = timestamp;
    svm.set_sysvar::<Clock>(&clock);
}

fn lamports(svm: &LiteSVM, key: &Pubkey) -> u64 {
    svm.get_account(key).map_or(0, |a| a.lamports)
}

fn create(
    svm: &mut LiteSVM,
    sender: &Keypair,
    recipient: Pubkey,
    amount: u64,
    unlock_time: i64,
) -> (Pubkey, TransactionResult) {
    let program_id = christmas_box::id();
    let (box_pda, _) = Pubkey::find_program_address(
        &[
            b"christmas",
            BOX_ID.to_le_bytes().as_ref(),
            sender.pubkey().as_ref(),
            recipient.as_ref(),
        ],
        &program_id,
    );

    let ix = Instruction {
        program_id,
        data: christmas_box::instruction::CreateBox {
            box_id: BOX_ID,
            amount,
            unlock_time,
        }
        .data(),
        accounts: christmas_box::accounts::CreateBox {
            sender: sender.pubkey(),
            recipient,
            christmas_box: box_pda,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    };

    (box_pda, send(svm, ix, sender))
}

fn open(svm: &mut LiteSVM, box_pda: Pubkey, signer: &Keypair) -> TransactionResult {
    let ix = Instruction {
        program_id: christmas_box::id(),
        data: christmas_box::instruction::OpenBox {}.data(),
        accounts: christmas_box::accounts::OpenBox {
            recipient: signer.pubkey(),
            christmas_box: box_pda,
        }
        .to_account_metas(None),
    };
    send(svm, ix, signer)
}

fn cancel(svm: &mut LiteSVM, box_pda: Pubkey, signer: &Keypair) -> TransactionResult {
    let ix = Instruction {
        program_id: christmas_box::id(),
        data: christmas_box::instruction::CancelBox {}.data(),
        accounts: christmas_box::accounts::CancelBox {
            sender: signer.pubkey(),
            christmas_box: box_pda,
        }
        .to_account_metas(None),
    };
    send(svm, ix, signer)
}

fn assert_error(result: TransactionResult, name: &str) {
    let err = result.unwrap_err();
    let expected = format!("Error Code: {name}");
    assert!(
        err.meta.logs.iter().any(|log| log.contains(&expected)),
        "{:?}",
        err.meta.logs
    );
}

// ---------- create_box ----------

#[test]
fn creates_box() {
    let (svm, sender, recipient, box_pda, unlock_time) = setup_with_box();

    let account = svm.get_account(&box_pda).unwrap();
    let rent = svm.minimum_balance_for_rent_exemption(account.data.len());
    assert_eq!(account.lamports, rent + AMOUNT);

    let data = christmas_box::ChristmasBox::try_deserialize(&mut account.data.as_slice()).unwrap();
    assert_eq!(data.sender, sender.pubkey());
    assert_eq!(data.recipient, recipient.pubkey());
    assert_eq!(data.box_id, BOX_ID);
    assert_eq!(data.amount, AMOUNT);
    assert_eq!(data.unlock_time, unlock_time);
}

#[test]
fn rejects_zero_amount() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (_, result) = create(&mut svm, &sender, recipient.pubkey(), 0, unlock_time);
    assert_error(result, "NonZeroAmount");
}

#[test]
fn rejects_past_unlock_time() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) - 1;
    let (_, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    assert_error(result, "InvalidUnlockTime");
}

#[test]
fn rejects_unlock_time_of_now() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm);
    let (_, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    assert_error(result, "InvalidUnlockTime");
}

// ---------- open_box ----------

#[test]
fn cannot_open_early() {
    let (mut svm, _, recipient, box_pda, unlock_time) = setup_with_box();
    warp_to(&mut svm, unlock_time - 1);
    assert_error(open(&mut svm, box_pda, &recipient), "StillLocked");
}

#[test]
fn recipient_opens_at_unlock_time() {
    let (mut svm, _, recipient, box_pda, unlock_time) = setup_with_box();
    let before = lamports(&svm, &recipient.pubkey());

    warp_to(&mut svm, unlock_time);
    open(&mut svm, box_pda, &recipient).unwrap();

    assert!(lamports(&svm, &recipient.pubkey()) > before + AMOUNT);
    assert_eq!(lamports(&svm, &box_pda), 0);
}

#[test]
fn stranger_cannot_open() {
    let (mut svm, _, _, box_pda, unlock_time) = setup_with_box();
    warp_to(&mut svm, unlock_time);

    let stranger = Keypair::new();
    svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    assert_error(open(&mut svm, box_pda, &stranger), "ConstraintSeeds");
}

#[test]
fn cannot_open_twice() {
    let (mut svm, _, recipient, box_pda, unlock_time) = setup_with_box();
    warp_to(&mut svm, unlock_time);
    open(&mut svm, box_pda, &recipient).unwrap();

    svm.expire_blockhash();
    assert_error(open(&mut svm, box_pda, &recipient), "AccountNotInitialized");
}

// ---------- cancel_box ----------

#[test]
fn sender_cancels_before_unlock() {
    let (mut svm, sender, _, box_pda, unlock_time) = setup_with_box();
    let before = lamports(&svm, &sender.pubkey());

    warp_to(&mut svm, unlock_time - 1);
    cancel(&mut svm, box_pda, &sender).unwrap();

    assert!(lamports(&svm, &sender.pubkey()) > before + AMOUNT);
    assert_eq!(lamports(&svm, &box_pda), 0);
}

#[test]
fn cannot_cancel_at_unlock_time() {
    let (mut svm, sender, _, box_pda, unlock_time) = setup_with_box();
    warp_to(&mut svm, unlock_time);
    assert_error(cancel(&mut svm, box_pda, &sender), "AlreadyUnlocked");
}

#[test]
fn recipient_cannot_cancel() {
    let (mut svm, _, recipient, box_pda, _) = setup_with_box();
    assert_error(cancel(&mut svm, box_pda, &recipient), "ConstraintSeeds");
}

#[test]
fn cannot_open_after_cancel() {
    let (mut svm, sender, recipient, box_pda, unlock_time) = setup_with_box();
    cancel(&mut svm, box_pda, &sender).unwrap();

    warp_to(&mut svm, unlock_time);
    assert_error(open(&mut svm, box_pda, &recipient), "AccountNotInitialized");
}