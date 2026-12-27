use anchor_lang::prelude::*;

#[error_code]
pub enum BoxError {
    #[msg("Amount must be greater than zero")]
    NonZeroAmount,
    #[msg("Unlock time must exceed current time")]
    InvalidUnlockTime,
    #[msg("Wrong Recipient")]
    WrongRecipient,
    #[msg("Christmas box still locked")]
    StillLocked,
    #[msg("Wrong Sender Address")]
    WrongSender,
    #[msg("Christmas box already unlocked")]
    AlreadyUnlocked
}
