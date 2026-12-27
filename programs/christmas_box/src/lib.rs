pub mod constants;
pub mod error;
pub mod state;

pub mod instructions;
pub use instructions::*;

use anchor_lang::prelude::*;

pub use constants::*;
pub use error::*;
pub use state::*;

declare_id!("BDXpeUsLi2xRcTeuKS9ZeZVKQVKZWYsVQCh1sPxPGSQ9");

#[program]
pub mod christmas_box {

    use anchor_lang::system_program::{transfer, Transfer};

    use super::*;

    pub fn create_box(
        ctx: Context<CreateBox>,
        box_id: u64,
        amount: u64,
        unlock_time: i64,
    ) -> Result<()> {
        let current_time = Clock::get()?.unix_timestamp;

        require!(unlock_time > current_time, BoxError::InvalidUnlockTime);
        require!(amount > 0, BoxError::NonZeroAmount);

        let christmas_box = &mut ctx.accounts.christmas_box;

        christmas_box.box_id = box_id;
        christmas_box.amount = amount;
        christmas_box.unlock_time = unlock_time;
        christmas_box.sender = ctx.accounts.sender.key();
        christmas_box.recipient = ctx.accounts.recipient.key();
        christmas_box.bump = ctx.bumps.christmas_box;

        let cpi_accounts = Transfer {
            from: ctx.accounts.sender.to_account_info(),
            to: ctx.accounts.christmas_box.to_account_info(),
        };

        let cpi_context = CpiContext::new(ctx.accounts.system_program.key(), cpi_accounts);

        transfer(cpi_context, amount)?;

        Ok(())
    }

    pub fn open_box(ctx: Context<OpenBox>) -> Result<()> {
        let current_time = Clock::get()?.unix_timestamp;

        require!(
            ctx.accounts.christmas_box.unlock_time <= current_time,
            BoxError::StillLocked
        );

        Ok(())
    }

    pub fn cancel_box(ctx: Context<CancelBox>) -> Result<()> {
        let current_time = Clock::get()?.unix_timestamp;

        require!(
            ctx.accounts.christmas_box.unlock_time > current_time,
            BoxError::AlreadyUnlocked
        );
        
        Ok(())
    }
}
