use anchor_lang::prelude::*;

use crate::ChristmasBox;

#[derive(Accounts)]
#[instruction(box_id: u64)]
pub struct CreateBox<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,
    pub recipient: SystemAccount<'info>,
    #[account(
        init,
        payer = sender,
        space = 8 + ChristmasBox::INIT_SPACE,
        seeds = [b"christmas", box_id.to_le_bytes().as_ref(), sender.key().as_ref(), recipient.key().as_ref()],
        bump
    )]
    pub christmas_box: Account<'info, ChristmasBox>,
    pub system_program: Program<'info, System>
}
