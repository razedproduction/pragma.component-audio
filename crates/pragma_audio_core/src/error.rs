//! The error type of the audio component.

use pragma_core::base::BaseError;
use pragma_core::jobs::JobError;

/// Every failure of the audio component that a caller has to handle.
///
/// Nothing in the component panics: a failure is a value of this type, returned from the call
/// that observed it (DECISIONS.md #15). A failure that should not stop the game — a missing sound,
/// a lost device, a simulation that panicked — is not an error but a *degradation*: the sound goes
/// on in a reduced form and the event is counted in the tick's `AudioReport`.
///
/// The enum is `#[non_exhaustive]`: it gains variants as the mixer, the simulation, the assets
/// and the devices land (roadmap M1–M6), so match it with a wildcard arm.
///
/// ```
/// use pragma_audio_core::AudioError;
///
/// fn configure(sample_rate: u32) -> Result<(), AudioError> {
///     if !matches!(sample_rate, 44_100 | 48_000) {
///         return Err(AudioError::InvalidConfig { reason: "unsupported mixing rate" });
///     }
///     Ok(())
/// }
/// let error = configure(22_050).unwrap_err();
/// assert!(!error.is_out_of_memory());
/// match error {
///     AudioError::InvalidConfig { reason } => assert_eq!(reason, "unsupported mixing rate"),
///     _ => {}
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AudioError {
    /// A configuration value is outside what the component supports. Returned when the engine
    /// is created or reconfigured, never from a tick.
    #[error("invalid audio configuration: {reason}")]
    InvalidConfig {
        /// What is wrong, in a few words.
        reason: &'static str,
    },
    /// An input-sized allocation was refused (`try_reserve` or a hard capacity limit).
    #[error("out of memory while allocating {what}")]
    OutOfMemory {
        /// What was being allocated.
        what: &'static str,
    },
    /// An input is larger than a hard limit of `AudioLimits` (triangles, probes, voices, clip
    /// length, …), checked before anything is allocated (DECISIONS.md #31).
    #[error("{what} exceeds the limit of {limit}")]
    LimitExceeded {
        /// What was too large.
        what: &'static str,
        /// The limit that applies.
        limit: u64,
    },
    /// A pragma_core primitive failed: a stale handle or an exhausted handle pool.
    #[error(transparent)]
    Base(#[from] BaseError),
    /// A job on the engine's pool panicked or was cancelled. Raised only from calls that wait
    /// for a job by contract (shutdown, a blocking bake); during a tick, a failed simulation job
    /// is a degradation (DECISIONS.md #15).
    #[error(transparent)]
    Job(#[from] JobError),
}

impl AudioError {
    /// Whether the failure is a refused allocation, from this component or from pragma_core.
    #[must_use]
    pub fn is_out_of_memory(&self) -> bool {
        matches!(
            self,
            Self::OutOfMemory { .. } | Self::Base(BaseError::OutOfMemory { .. })
        )
    }
}
