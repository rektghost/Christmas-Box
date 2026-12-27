use anchor_lang::prelude::*;

use crate::{BoxError, ChristmasBox};
#[derive(Accounts)]
pub struct CancelBox<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,

    #[account(
        mut,
        seeds = [
            b"christmas",
            christmas_box.box_id.to_le_bytes().as_ref(),
            sender.key().as_ref(),
            christmas_box.recipient.as_ref(),
        ],
        bump = christmas_box.bump,
        has_one = sender,
        close = sender
    )]
    pub christmas_box: Account<'info, ChristmasBox>,
}