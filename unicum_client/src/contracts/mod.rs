use async_trait::async_trait;

mod error;
pub use error::ContractError;

use super::entities::*;

#[async_trait]
pub trait Contracts {
    async fn get_machines(&mut self, cache: bool) -> Result<Vec<Machine>, ContractError>;
    async fn get_state(
        &mut self,
        machine_id: MachineId,
        cache: bool,
    ) -> Result<MachineState, ContractError>;
    async fn set_state(
        &mut self,
        machine_id: MachineId,
        state: MachineState,
    ) -> Result<(), ContractError>;
    async fn get_sales(
        &mut self,
        machine_id: MachineId,
        since: Date,
        before: Date,
    ) -> Result<MachineSales, ContractError>;
}
