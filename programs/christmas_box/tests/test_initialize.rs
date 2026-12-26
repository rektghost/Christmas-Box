use {
    anchor_lang::{
        prelude::{Pubkey, SolanaSysvar},
        solana_program::{clock::Clock, instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

fn send_create_box(mut svm: LiteSVM, amount: u64, seconds_from_now: i64) -> TransactionResult {
    let program_id = christmas_box::id();
    let bytes = include_bytes!("../../../target/deploy/christmas_box.so");

    svm.add_program(program_id, bytes).unwrap();

    let sender = Keypair::new();
    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();

    let recipient = Keypair::new().pubkey();
    let box_id: u64 = 1;

    let (box_pda, _bump) = Pubkey::find_program_address(
        &[
            b"christmas",
            box_id.to_le_bytes().as_ref(),
            sender.pubkey().as_ref(),
            recipient.as_ref(),
        ],
        &program_id,
    );

    let ix = Instruction {
        program_id,
        data: christmas_box::instruction::CreateBox {
            box_id,
            amount,
            unlock_time: seconds_from_now,
        }
        .data(),
        accounts: christmas_box::accounts::CreateBox {
            sender: sender.pubkey(),
            recipient: recipient,
            christmas_box: box_pda,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    };

    let block_hash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&sender.pubkey()), &block_hash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&sender]).unwrap();

    svm.send_transaction(tx)
}

#[test]
fn create_box() {
    let svm = LiteSVM::new();
    let clock = svm.get_sysvar::<Clock>();
    let unlock_time = clock.unix_timestamp + 60;

    let result = send_create_box(svm, 5_000_000, unlock_time);

    assert!(result.is_ok(), "{:?}", result)
}

#[test]
fn fail_on_zero_amount() {
    let svm = LiteSVM::new();
    let clock = svm.get_sysvar::<Clock>();
    let unlock_time = clock.unix_timestamp + 60;

    let err = send_create_box(svm, 0, unlock_time).unwrap_err();

    assert!(
        err.meta
            .logs
            .iter()
            .any(|log| log.contains("Amount must be greater than zero")),
        "{:?}",
        err.meta.logs
    );
}

#[test]
fn fail_on_invalid_unlock_time() {
    let svm = LiteSVM::new();
    let clock = svm.get_sysvar::<Clock>();
    let unlock_time = clock.unix_timestamp - 86_400;

    let err = send_create_box(svm, 0, unlock_time).unwrap_err();

     assert!(
        err.meta
            .logs
            .iter()
            .any(|log| log.contains("Unlock time must exceed current time")),
        "{:?}",
        err.meta.logs
    );
}