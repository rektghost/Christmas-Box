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

fn setup() -> (LiteSVM, Keypair, Keypair) {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!("../../../target/deploy/christmas_box.so");
    svm.add_program(christmas_box::id(), bytes).unwrap();

    let (sender, recipient) = (Keypair::new(), Keypair::new());
    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();
    svm.airdrop(&recipient.pubkey(), 1_000_000_000).unwrap();
    (svm, sender, recipient)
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

fn assert_error(result: TransactionResult, name: &str) {
    let err = result.unwrap_err();
    let expected = format!("Error Code: {name}");
    assert!(
        err.meta.logs.iter().any(|log| log.contains(&expected)),
        "{:?}",
        err.meta.logs
    );
}

#[test]
fn creates_box() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (box_pda, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    result.unwrap();

    let account = svm.get_account(&box_pda).unwrap();
    let rent = svm.minimum_balance_for_rent_exemption(account.data.len());
    assert_eq!(account.lamports, rent + AMOUNT);

    let data = christmas_box::ChristmasBox::try_deserialize(&mut account.data.as_slice()).unwrap();
    assert_eq!(data.sender, sender.pubkey());
    assert_eq!(data.recipient, recipient.pubkey());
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
fn cannot_open_early() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (box_pda, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    result.unwrap();

    assert_error(open(&mut svm, box_pda, &recipient), "StillLocked");
}

#[test]
fn recipient_opens_at_unlock_time() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (box_pda, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    result.unwrap();
    let before = svm.get_balance(&recipient.pubkey()).unwrap();

    warp_to(&mut svm, unlock_time);
    open(&mut svm, box_pda, &recipient).unwrap();

    assert!(svm.get_balance(&recipient.pubkey()).unwrap() > before + AMOUNT);
    assert_eq!(svm.get_account(&box_pda).map_or(0, |a| a.lamports), 0);
}

#[test]
fn stranger_cannot_open() {
    let (mut svm, sender, recipient) = setup();
    let unlock_time = now(&svm) + 60;
    let (box_pda, result) = create(&mut svm, &sender, recipient.pubkey(), AMOUNT, unlock_time);
    result.unwrap();
    warp_to(&mut svm, unlock_time);

    let stranger = Keypair::new();
    svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
    assert_error(open(&mut svm, box_pda, &stranger), "ConstraintSeeds");
}