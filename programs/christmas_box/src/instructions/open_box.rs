use anchor_lang::prelude::*;

use crate::{BoxError, ChristmasBox};

#[derive(Accounts)]
pub struct OpenBox<'info>{
    #[account(mut)]
    pub recipient: Signer<'info>,
    #[account(
        mut,
        seeds = [
            b"christmas",
            christmas_box.box_id.to_le_bytes().as_ref(),
            christmas_box.sender.as_ref(),
            recipient.key().as_ref()
        ],
        bump = christmas_box.bump,
        has_one = recipient @ BoxError::WrongRecipient,
        close = recipient
    )]
    pub christmas_box: Account<'info, ChristmasBox>
}