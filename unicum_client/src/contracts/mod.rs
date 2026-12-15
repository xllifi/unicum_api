use async_trait::async_trait;

mod error;
pub use error::ContractError;

use super::entities::*;

#[async_trait]
pub trait Contracts: Send + Sync {
    async fn get_machines(&self, cache: bool) -> Result<Vec<Machine>, ContractError>;
    async fn get_state(
        &self,
        machine_id: MachineId,
        cache: bool,
    ) -> Result<MachineState, ContractError>;
    async fn set_state(
        &self,
        machine_id: MachineId,
        state: MachineStateUpdate,
    ) -> Result<EncashmentTarget, ContractError>;
    async fn get_sales(
        &self,
        machine_id: MachineId,
        since: Date,
        before: Date,
    ) -> Result<MachineSales, ContractError>;
}
