use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct ChristmasBox {
    pub sender: Pubkey,
    pub recipient: Pubkey,
    pub box_id: u64,
    pub amount: u64,
    pub unlock_time: i64,
    pub bump: u8
}