use std::{collections::HashMap, sync::RwLock, time::Duration};

use time::OffsetDateTime;
use tokio::sync::RwLock as TokioRwLock;

use crate::entities::{Machine, MachineId, MachineState};

#[derive(Debug, Clone)]
pub struct Cache<T> {
    value: T,
    valid_until: OffsetDateTime,
    /// Used by [`Cache::set`] to reset [`Cache::valid_until`]
    valid_duration: Duration,
}
impl<T> Cache<T> {
    pub fn new(value: T, valid_duration: Duration) -> Self {
        Self {
            value,
            valid_duration,
            valid_until: OffsetDateTime::now_utc() + valid_duration,
        }
    }
    pub fn new_invalid(value: T, valid_duration: Duration) -> Self {
        Self {
            value,
            valid_duration,

            valid_until: OffsetDateTime::UNIX_EPOCH,
        }
    }
    pub fn get(&self) -> Option<&T> {
        if OffsetDateTime::now_utc() > self.valid_until {
            None
        } else {
            Some(&self.value)
        }
    }
    pub fn set(&mut self, value: T) {
        self.value = value;
        self.valid_until = OffsetDateTime::now_utc() + self.valid_duration;
    }
    pub fn invalidate(&mut self) {
        self.valid_until = OffsetDateTime::UNIX_EPOCH;
    }
}

#[derive(Debug)]
pub struct UnicumApiCache {
    pub token: TokioRwLock<Cache<String>>,
    pub machines_list_cache: RwLock<Cache<Vec<Machine>>>,
    pub state_caches: RwLock<HashMap<MachineId, Cache<MachineState>>>,
    pub state_mappings_caches: RwLock<HashMap<MachineId, Cache<StateMapping>>>,
}
impl UnicumApiCache {
    pub fn get_machines_list(&self) -> Option<Vec<Machine>> {
        self.machines_list_cache
            .read()
            .expect("machines list cache lock poisoned")
            .get()
            .cloned()
    }
    pub fn set_machines_list(&self, machines: Vec<Machine>) {
        self.machines_list_cache
            .write()
            .expect("machines list cache lock poisoned")
            .set(machines);
    }

    pub fn set_state_cache(&self, id: MachineId, state: MachineState) {
        self.state_caches
            .write()
            .expect("state cache lock poisoned")
            .insert(id, Cache::new(state, Duration::from_mins(5)));
    }
    pub fn get_state_cache(&self, id: MachineId) -> Option<MachineState> {
        self.state_caches
            .read()
            .expect("state cache lock poisoned")
            .get(&id)
            .and_then(Cache::get)
            .cloned()
    }
    pub fn invalidate_state_cache(&self, id: &MachineId) {
        self.state_caches
            .write()
            .expect("state cache lock poisoned")
            .remove(id);
    }

    pub fn set_state_mapping_cache(&self, id: MachineId, mapping: StateMapping) {
        self.state_mappings_caches
            .write()
            .expect("state mapping cache lock poisoned")
            .insert(id, Cache::new(mapping, Duration::from_hours(12)));
    }
    pub fn get_state_mapping_cache(&self, id: MachineId) -> Option<StateMapping> {
        self.state_mappings_caches
            .read()
            .expect("state mapping cache lock poisoned")
            .get(&id)
            .and_then(Cache::get)
            .cloned()
    }
    pub fn invalidate_state_mapping_cache(&self, id: &MachineId) {
        self.state_mappings_caches
            .write()
            .expect("state mapping cache lock poisoned")
            .remove(id);
    }
}
impl Default for UnicumApiCache {
    fn default() -> Self {
        Self {
            token: TokioRwLock::new(Cache::new_invalid("".into(), Duration::from_mins(35))),
            machines_list_cache: RwLock::new(Cache::new_invalid(vec![], Duration::from_mins(5))),
            state_caches: RwLock::new(HashMap::new()),
            state_mappings_caches: RwLock::new(HashMap::new()),
        }
    }
}

pub type StateMapping = HashMap<(u8, u8), String>;
