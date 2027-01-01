/// One permitted move between scene locations. The caller resolves the route,
/// price and resource from the scene and rules before applying the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveStep<Place> {
    pub from: Place,
    pub to: Place,
    pub cost: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    WrongOrigin,
    SamePlace,
    InsufficientResource,
}

impl<Place: Eq> MoveStep<Place> {
    /// Commit the new location and balance together, leaving both intact on error.
    ///
    /// # Errors
    /// Rejects a stale origin, a move to the same place or insufficient resources.
    pub fn apply(self, place: &mut Place, balance: &mut u64) -> Result<(), MoveError> {
        if *place != self.from {
            return Err(MoveError::WrongOrigin);
        }
        if self.from == self.to {
            return Err(MoveError::SamePlace);
        }
        let remaining = balance
            .checked_sub(self.cost)
            .ok_or(MoveError::InsufficientResource)?;
        *place = self.to;
        *balance = remaining;
        Ok(())
    }
}
